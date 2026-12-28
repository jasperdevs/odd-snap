//! `--test 30 folder` runs whole captures with the real windows, on a desktop that nobody sees, and prints how long
//! each part took. With a folder it also writes what the capture screen looked like.

use crate::graphics_card::GraphicsCard;
use crate::overlay::{Overlay, Start};
use crate::tray;
use crate::screen::{self, Monitor};
use oddsnap_core::image::{Format, Image};
use oddsnap_core::settings::Settings;
use oddsnap_core::capture::Outcome;
use oddsnap_core::geometry::Rect;
use std::cell::RefCell;
use std::process::ExitCode;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::GENERIC_ALL;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::StationsAndDesktops::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn run(times: usize, folder: Option<&str>) -> ExitCode {
    // This thread stays on the real desktop and takes the pictures. It opens no window.
    let (ask, asked) = channel::<Monitor>();
    let (answer, answered) = channel();
    let folder = folder.map(str::to_owned);
    let windows = std::thread::spawn(move || {
        hide();
        captures(times, folder.as_deref(), |monitor| {
            ask.send(*monitor).unwrap();
            answered.recv().unwrap()
        })
    });
    let mut card = GraphicsCard::new();
    let (mut by_card, mut copied) = (0, 0);
    for monitor in asked {
        let t = Instant::now();
        let (picture, from_card) = screen::grab(&mut card, &monitor).expect("the screen can be read");
        if from_card { by_card += 1 } else { copied += 1 }
        answer.send((picture, t.elapsed())).unwrap();
    }
    compare(&mut card);
    let Ok(times) = windows.join() else { return ExitCode::FAILURE };
    println!("pictures from the graphics card: {by_card}, copied from the screen: {copied}");
    for (name, mut list) in times {
        let first = list[0];
        list.sort_by(f64::total_cmp);
        let part = |p: usize| list[(list.len() * p / 100).min(list.len() - 1)];
        println!("{name:34} first {first:6.1}  fastest {:6.1}  middle {:6.1}  slow {:6.1} ms", list[0], part(50), part(90));
    }
    ExitCode::SUCCESS
}

/// Both ways to read the screen have to give the same picture, apart from what moved in between.
fn compare(card: &mut Option<GraphicsCard>) {
    let monitor = Monitor::under_pointer().expect("there is a monitor");
    let (first, from_card) = screen::grab(card, &monitor).expect("the screen can be read");
    let t = Instant::now();
    let second = screen::copy_from_screen(monitor.area).expect("the screen can be copied");
    let took = t.elapsed();
    let same = first.iter().zip(&second).filter(|(a, b)| a == b).count() * 100 / first.len();
    println!("copying the screen took {took:.1?}; {same}% of it is the same as the other picture (from the card: {from_card})");
    // The same monitor as light instead of colors, which is how one with HDR is read.
    let Some(card) = card else { return };
    card.treat_as_hdr = true;
    let (w, h) = (monitor.area.w as u32, monitor.area.h as u32);
    let _ = card.read(monitor.handle, w, h);
    card.treat_as_hdr = false;
    let before = card.read(monitor.handle, w, h);
    card.treat_as_hdr = true;
    let t = Instant::now();
    let light = card.read(monitor.handle, w, h);
    let took = t.elapsed();
    card.treat_as_hdr = false;
    let after = card.read(monitor.handle, w, h);
    let (Some(light), Some(before), Some(after)) = (light, before, after) else {
        return println!("this monitor cannot be read as light");
    };
    // Only what did not move in between can be compared.
    let near = |a: u32, b: u32| [0, 8, 16].iter().all(|s| (a >> s & 255).abs_diff(b >> s & 255) <= 1);
    let still: Vec<usize> = (0..before.len()).filter(|i| before[*i] == after[*i]).collect();
    let same = still.iter().filter(|i| near(before[**i], light[**i])).count() as f64 * 100.0 / still.len().max(1) as f64;
    println!("reading it as HDR took {took:.1?}; {same:.2}% of the {} pixels that did not move have the same color", still.len());
    let mut colors: Vec<u32> = still.iter().map(|i| before[*i]).collect();
    colors.sort_unstable();
    colors.dedup();
    let right = still.iter().filter(|i| near(before[**i], light[**i])).map(|i| before[*i]).collect::<std::collections::HashSet<_>>();
    println!("those have {} different colors, {} of them came out right", colors.len(), right.len());
    let t = Instant::now();
    let windows = crate::window_list::all(monitor.area, null_mut());
    println!("finding {} windows took {:.1?}; {} can be taken", windows.len(), t.elapsed(), windows.iter().filter(|w| w.can_be_taken).count());
}

/// `--test-clipboard` copies a picture and reads it back. It does so on a window station of its own, which has its own
/// clipboard, so what the user copied stays there.
pub fn clipboard() -> ExitCode {
    // SAFETY: this program has no windows yet, and the memory of the clipboard is only read while it is open.
    unsafe {
        let station = CreateWindowStationW(null(), 0, GENERIC_ALL, null());
        assert!(!station.is_null() && SetProcessWindowStation(station) != 0, "no other clipboard, so nothing was tested");
        let desktop = CreateDesktopW(crate::wide("Clipboard").as_ptr(), null(), null(), 0, GENERIC_ALL, null());
        assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0, "no hidden desktop, so nothing was tested");
        let image = Image { pixels: (0..12).map(|n| if n == 5 { 0 } else { 0xFF00_0000 | (n * 99) }).collect(), width: 4, height: 3 };
        assert!(crate::clipboard::copy(tray::make_window(Some(DefWindowProcW)), &image, None));
        let read = |format: u32| {
            assert!(OpenClipboard(null_mut()) != 0);
            let memory = GetClipboardData(format);
            assert!(!memory.is_null());
            let bytes = std::slice::from_raw_parts(GlobalLock(memory) as *const u8, GlobalSize(memory)).to_vec();
            GlobalUnlock(memory);
            CloseClipboard();
            bytes
        };
        // Windows may round the size up.
        assert!(read(8).starts_with(&image.dib()));
        assert!(read(RegisterClipboardFormatW(crate::wide("PNG").as_ptr())).starts_with(&image.png().unwrap()));
    }
    println!("the clipboard had the right picture and PNG");
    ExitCode::SUCCESS
}

/// `--test-preview folder` shows previews of a made-up picture on a desktop that nobody sees.
pub fn preview(folder: Option<&str>) -> ExitCode {
    use crate::preview::{saved, show, windows};
    hide();
    let mut settings = Settings::read(std::path::Path::new(""), std::path::Path::new(""));
    settings.preview_seconds = 1.0;
    let (w, h) = (1920, 1080);
    let pixels = (0..w * h).map(|p| 0xFF00_0000 | ((p % w * 160 / w + 60) as u32) << 16 | ((p / w * 160 / h + 60) as u32) << 8 | 150).collect();
    let image = Rc::new(Image { pixels, width: w, height: h });
    let pump = |ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            // SAFETY: an ordinary message loop.
            unsafe {
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    // SAFETY: a message with only numbers in it, to a window of this thread.
    let send = |window, message, x: i32, y: i32| unsafe { SendMessageW(window, message, 0, (y << 16 | x & 0xFFFF) as isize) };
    let keep = |name: &str, (_, area, pixels): &Shown| {
        if let Some(folder) = folder {
            let image = Image { pixels: pixels.clone(), width: area.w, height: area.h };
            std::fs::write(format!("{folder}/{name}.png"), image.png().unwrap()).unwrap();
        }
    };
    let mut times = Vec::new();
    for _ in 0..10 {
        let t = Instant::now();
        show(image.clone(), &settings, false).expect("the preview can be shown");
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        pump(20);
        assert_eq!(windows().len(), 1, "a new one takes the place of the last");
    }
    println!("showing a preview: first {:.1} ms, then {:.1} ms", times[0], times[5]);
    // SAFETY: only asks.
    assert_ne!(unsafe { GetForegroundWindow() }, windows()[0].0, "it must not take the keyboard");
    pump(900);
    assert_eq!(windows().len(), 1);
    pump(500);
    assert_eq!(windows().len(), 0, "it goes by itself");

    let window = show(image.clone(), &settings, false).unwrap();
    saved(window, Some("made up.png".into()));
    pump(200);
    keep("plain", &windows()[0]);
    let area = windows()[0].1;
    // Without looking at other messages: the real pointer is not here, so Windows says at once that it left.
    let corner = area.h * 24 / 187;
    send(window, WM_MOUSEMOVE, corner, corner);
    std::thread::sleep(Duration::from_millis(170));
    send(window, WM_TIMER, 0, 0);
    keep("pointed at", &windows()[0]);
    send(window, WM_LBUTTONDOWN, corner, corner);
    send(window, WM_LBUTTONUP, corner, corner);
    pump(1500);
    assert_eq!(windows().len(), 1, "a pinned one stays");
    keep("pinned", &windows()[0]);

    let second = show(image.clone(), &settings, false).unwrap();
    saved(second, None);
    pump(1500);
    let both = windows();
    assert_eq!(both.len(), 2, "one that was not saved stays");
    assert!(both[1].1.bottom() < both[0].1.y, "they are above each other");
    send(window, WM_MOUSEMOVE, area.w - corner, corner);
    send(window, WM_LBUTTONDOWN, area.w - corner, corner);
    send(window, WM_LBUTTONUP, area.w - corner, corner);
    pump(50);
    assert_eq!(windows().len(), 1, "the button closes it");
    assert_eq!(windows()[0].1, area, "the other one takes its place");
    message_cards(&settings, &keep);
    println!("previews come, stay, stack, close and go as they should");
    ExitCode::SUCCESS
}

/// A window, where it is, and what it shows.
type Shown = (windows_sys::Win32::Foundation::HWND, Rect, Vec<u32>);

fn message_cards(settings: &Settings, keep: &dyn Fn(&str, &Shown)) {
    use crate::preview::{tell, windows};
    use oddsnap_core::look::Color;
    use oddsnap_core::message::{Kind, Message};
    let code = oddsnap_reading::Code { text: "https://example.com".into(), format: "QR_CODE" };
    let text = |title: &str, body: &str| Message { title: title.into(), body: body.into(), ..Default::default() };
    let all = [
        ("color", Message { color: Some(Color::rgb(230, 60, 120)), ..text("Color copied", "E63C78") }),
        ("error", Message { kind: Kind::Error, ..text("Save failed", "OddSnap could not save the preview. Choose another folder or check write permissions.\nD:\\Shots: access denied") }),
        ("warning", Message { kind: Kind::Warning, action: Some("Start Region Capture".into()), ..text("Nothing to pin yet", "Take a screenshot first, then use this shortcut again.") }),
        ("code", Message { picture: oddsnap_reading::draw(&code), ..text("QR Code copied", &code.text) }),
        ("arabic", Message { kind: Kind::Error, ..text("فشل الحفظ", "تعذر حفظ المعاينة في OddSnap. اختر مجلدًا آخر.") }),
    ];
    for (name, message) in all {
        let clicked = Rc::new(std::cell::Cell::new(false));
        let told = clicked.clone();
        let act = message.action.is_some().then(|| Box::new(move || told.set(true)) as Box<dyn FnOnce()>);
        let has_action = act.is_some();
        let window = tell(&message, settings, act).expect("the message can be shown");
        std::thread::sleep(Duration::from_millis(150));
        // SAFETY: messages with only numbers in them, to a window of this thread.
        let send = |message, x: i32, y: i32| unsafe { SendMessageW(window, message, 0, (y << 16 | x) as isize) };
        send(WM_TIMER, 0, 0);
        let shown = windows().into_iter().find(|w| w.0 == window).unwrap();
        keep(name, &shown);
        if has_action {
            // The button is in the last row.
            let (x, y) = (shown.1.w / 3, shown.1.h - shown.1.h / 5);
            send(WM_LBUTTONDOWN, x, y);
            send(WM_LBUTTONUP, x, y);
            assert!(clicked.get() && windows().iter().all(|w| w.0 != window), "the button of a message does what it says");
        }
    }
}

fn hide() {
    let name = crate::wide(&format!("OddSnapRustTest{}", std::process::id()));
    // SAFETY: this thread has no windows yet. The desktop goes away with the program.
    unsafe {
        let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
        assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0, "no hidden desktop, so nothing was tested");
    }
}

type Times = Vec<(&'static str, Vec<f64>)>;

fn captures(times: usize, folder: Option<&str>, mut take: impl FnMut(&Monitor) -> (Vec<u32>, Duration)) -> Times {
    let last = Rc::new(RefCell::new(None));
    let saved = last.clone();
    let overlay = Overlay::new(move |outcome, capture| {
        let t = Instant::now();
        let size = match &outcome {
            Outcome::Cancelled => 0,
            _ => {
                let image = Image::cut(&capture.picture().pixels, capture.picture().width, &outcome).unwrap();
                std::hint::black_box(image.png().unwrap());
                image.dib().len()
            }
        };
        *saved.borrow_mut() = Some((outcome, size, t.elapsed()));
    }, |_, _, _, _| None)
    .expect("the window can be made");
    let send = |message, w, x: i32, y: i32| unsafe {
        SendMessageW(overlay.window, message, w, (y << 16 | x & 0xFFFF) as isize);
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&m);
        }
    };
    let ms = |t: Duration| t.as_secs_f64() * 1000.0;
    let mut result: Times = ["take the picture", "show it with the bar", "both, from shortcut to bar", "move while dragging", "cut it out, for pasting and as PNG"]
        .map(|name| (name, Vec::new()))
        .into();
    let usual = Settings::read(std::path::Path::new(""), std::path::Path::new(""));
    for i in 0..times.max(1) {
        let t = Instant::now();
        let monitor = Monitor::under_pointer().expect("there is a monitor");
        let (picture, took) = take(&monitor);
        let show = Instant::now();
        assert!(overlay.open(&monitor, monitor.area, picture, &usual, Start { tool: "rect", tip: &|_| "A tip".into(), adjust: None, prompt: None, settings: Rc::new(|| serde_json::Value::Null), words: Rc::new(str::to_owned) }));
        let (shown, total) = (show.elapsed(), t.elapsed());
        for (list, time) in result.iter_mut().zip([took, shown, total]) {
            list.1.push(ms(time));
        }
        Overlay::wait_until_shown();
        let button = overlay.bar().unwrap().buttons[2].1;
        send(WM_MOUSEMOVE, 0, button.x + 5, button.y + 5);
        send(WM_LBUTTONDOWN, 1, 300, 200);
        for step in 1..=20 {
            let t = Instant::now();
            send(WM_MOUSEMOVE, 1, 300 + step * 40, 200 + step * 30);
            if step > 1 {
                result[3].1.push(ms(t.elapsed()));
            }
        }
        send(WM_LBUTTONUP, 0, 1100, 800);
        let (outcome, size, took) = last.borrow_mut().take().expect("the capture is over");
        assert_eq!((outcome, size), (Outcome::Area(Rect::new(300, 200, 800, 600)), 40 + 800 * 600 * 4));
        result[4].1.push(ms(took));
        assert!(!overlay.is_open());
        // The next one is cancelled, and must leave nothing behind. It is of a made-up picture, never of the real
        // screen, because this one is written to the folder.
        if i == 0 {
            let save = |name: &str| {
                if let Some(folder) = folder {
                    let (pixels, width) = overlay.picture().unwrap();
                    let height = pixels.len() as i32 / width;
                    let file = Image { pixels, width, height }.file(Format::Bmp, 0).unwrap();
                    std::fs::write(format!("{folder}/{name}.bmp"), file).unwrap();
                }
            };
            let (w, h) = (monitor.area.w as u32, monitor.area.h as u32);
            let made_up = (0..w * h).map(|p| 0xFF00_0000 | (p % w * 160 / w + 60) << 16 | (p / w * 160 / h + 60) << 8 | 150).collect();
            overlay.open(&monitor, monitor.area, made_up, &usual, Start { tool: "rect", tip: &|_| "A tip".into(), adjust: None, prompt: None, settings: Rc::new(|| serde_json::Value::Null), words: Rc::new(str::to_owned) });
            send(WM_MOUSEMOVE, 0, button.x + 5, button.y + 5);
            save("bar");
            send(WM_LBUTTONDOWN, 1, 300, 200);
            send(WM_MOUSEMOVE, 1, 900, 700);
            save("dragging");
            send(WM_KEYDOWN, usize::from(VK_ESCAPE), 0, 0);
            assert_eq!(last.borrow_mut().take().unwrap().0, Outcome::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    result
}
