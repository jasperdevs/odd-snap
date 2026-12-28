//! `--test 30 folder` runs whole captures with the real windows, on a desktop that nobody sees, and prints how long
//! each part took. With a folder it also writes what the capture screen looked like.

use crate::graphics_card::GraphicsCard;
use crate::overlay::Overlay;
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
        assert!(crate::clipboard::copy(tray::make_window(Some(DefWindowProcW)), &image));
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
    let overlay = Overlay::new(move |outcome, pixels, width| {
        let t = Instant::now();
        let size = match &outcome {
            Outcome::Cancelled => 0,
            _ => {
                let image = Image::cut(pixels, width, &outcome).unwrap();
                std::hint::black_box(image.png().unwrap());
                image.dib().len()
            }
        };
        *saved.borrow_mut() = Some((outcome, size, t.elapsed()));
    })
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
        assert!(overlay.open(&monitor, picture, &usual));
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
            overlay.open(&monitor, made_up, &usual);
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
