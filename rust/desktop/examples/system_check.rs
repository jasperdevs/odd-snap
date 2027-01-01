//! Tries everything that is different on every system, for real, and says what does not work. It opens windows, moves the
//! pointer, presses keys and changes the clipboard, so it only runs on GitHub's machines.
//!
//! `cargo run -p oddsnap-desktop --example system_check -- <folder for pictures> [flash|devices]`
//! `devices` is for a machine that scripts/devices.ps1 or the workflow gave a second monitor, a microphone and a camera.

// The fonts are an empty type only on some systems, and some things have nothing to do when they go.
#![allow(clippy::default_constructed_unit_structs, clippy::drop_non_drop)]

use oddsnap_core::look::Color;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::text::{Fonts, Style};
use oddsnap_desktop::speaker::{Plays, Speaker, PIECE};
use oddsnap_desktop::events::{self, Event};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{clipboard, files, input, reading, recorded, screen, shortcuts, this_pc, tray, window_list, Handle, SystemFonts, NO_WINDOW};
use oddsnap_recording::camera::{CameraOptions, CameraSize, Corner};
use oddsnap_recording::clock::SystemClock;
use oddsnap_recording::ffmpeg::{describe, Finder};
use oddsnap_recording::overlay::{InputOverlay, Keys};
use oddsnap_recording::session::{Session, What};
use oddsnap_recording::settings::RecordingSettings;
use oddsnap_recording::source::Sources;
use oddsnap_recording::{Format, Size};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const RED: Color = Color::rgb(200, 30, 40);
const RED_PIXEL: u32 = 0xFFC8_1E28;
const ALT: u32 = 1;
const SHIFT: u32 = 4;
const TEXT: &str = "Hello OddSnap 2468";

enum Problem {
    /// This system does not have it, or does not allow it here.
    NotHere(String),
    Wrong(String),
}

type Checked = Result<(), Problem>;

impl From<String> for Problem {
    fn from(why: String) -> Self {
        Self::Wrong(why)
    }
}

impl From<&str> for Problem {
    fn from(why: &str) -> Self {
        Self::Wrong(why.into())
    }
}

fn not_here(why: &str) -> Problem {
    Problem::NotHere(why.into())
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn require(is_true: bool, otherwise: impl Into<String>) -> Checked {
    if is_true { Ok(()) } else { Err(Problem::Wrong(otherwise.into())) }
}

thread_local! {
    static PRESSED: Cell<usize> = const { Cell::new(0) };
}

fn happened(event: Event) {
    if let Event::Shortcut { .. } = event {
        PRESSED.set(PRESSED.get() + 1);
    }
}

/// Lets the windows work for a while.
fn pump(milliseconds: u64) {
    let start = Instant::now();
    // Windows only looks at the time after a message.
    const TICKS: usize = 99;
    events::timer(TICKS, 10);
    events::wait_until(&|| start.elapsed() >= Duration::from_millis(milliseconds));
    events::stop_timer(TICKS);
}

/// What a recording is made from, besides the screen.
#[derive(Clone, Copy, PartialEq)]
enum With {
    Nothing,
    Sound,
    Microphone,
    Camera,
}

struct Checks {
    folder: PathBuf,
    problems: Vec<&'static str>,
    /// Whatever is not here is a problem as well.
    needs_all: bool,
}

impl Checks {
    fn check(&mut self, what: &'static str, check: impl FnOnce(&Path) -> Checked) {
        match check(&self.folder) {
            Ok(()) => println!("ok   {what}"),
            Err(Problem::NotHere(why)) if !self.needs_all => println!("-    {what}: {why}"),
            Err(Problem::Wrong(why) | Problem::NotHere(why)) => {
                println!("FAIL {what}: {why}");
                self.problems.push(what);
            }
        }
    }
}

fn color(image: &Image, x: i32, y: i32) -> (u8, u8, u8) {
    let [b, g, r, _] = image.pixels[(y * image.width + x) as usize].to_le_bytes();
    (r, g, b)
}

/// Not exactly: a Mac turns colors into those of its screen.
fn is_red((r, g, b): (u8, u8, u8)) -> bool {
    r > 150 && g < 90 && b < 100
}

fn require_red(image: &Image, x: i32, y: i32) -> Checked {
    let found = color(image, x, y);
    require(is_red(found), format!("the color is {found:?}"))
}

fn save(folder: &Path, image: &Image, name: &str) -> Checked {
    let png = image.png().ok_or("no PNG")?;
    std::fs::write(folder.join(format!("{name}.png")), png).map_err(|why| why.to_string().into())
}

fn output(program: &str, arguments: &[&str]) -> Result<String, Problem> {
    let done = Command::new(program).args(arguments).output().map_err(|why| format!("{program}: {why}"))?;
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

/// Red, with white text in the middle.
fn page(width: i32, height: i32, scale: f32) -> Vec<u32> {
    let mut pixels = vec![RED_PIXEL; (width * height) as usize];
    let mask = SystemFonts::default().draw(TEXT, &Style::bold(26.0 * scale));
    let (left, top) = ((width - mask.width) / 2, (height - mask.height) / 2);
    for y in 0..mask.height {
        for x in 0..mask.width {
            let cover = u32::from(mask.cover[(y * mask.width + x) as usize]);
            let (x, y) = (left + x, top + y);
            if cover > 0 && (0..width).contains(&x) && (0..height).contains(&y) {
                let mix = |from: u8| (u32::from(from) * (255 - cover) + 255 * cover) / 255;
                pixels[(y * width + x) as usize] = 0xFF00_0000 | mix(RED.r) << 16 | mix(RED.g) << 8 | mix(RED.b);
            }
        }
    }
    pixels
}

/// What a window heard.
type Heard = Rc<RefCell<Vec<Input>>>;

fn red_window(kind: Kind, area: Rect, scale: f32) -> Option<(Handle, Heard)> {
    let heard = Heard::default();
    let start = Start { kind, area, blends: false, is_click_through: false, in_captures: InCaptures::Always, right_to_left: false };
    let (pixels, hears, size) = (page(area.w, area.h, scale), heard.clone(), (area.w, area.h));
    let window = surface::open(start, Rc::new(move |window, input| {
        if matches!(input, Input::Draw) {
            surface::draw(window, &pixels, size, Rect::new(0, 0, size.0, size.1));
        }
        hears.borrow_mut().push(input);
        false
    }))?;
    surface::show(window, true);
    surface::want_draw(window);
    Some((window, heard))
}

/// Presses a key as if somebody did.
#[cfg(target_os = "linux")]
fn press(key: char, modifiers: u32) -> Checked {
    let mut keys = String::new();
    for (bit, name) in [(ALT, "alt+"), (SHIFT, "shift+")] {
        if modifiers & bit != 0 {
            keys.push_str(name);
        }
    }
    keys.push(key.to_ascii_lowercase());
    output("xdotool", &["key", &keys]).map(drop)
}

/// It has to be allowed under Accessibility, from macOS 27.4 on "System & App Protection Override".
#[cfg(target_os = "macos")]
fn press(key: char, modifiers: u32) -> Checked {
    use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation};
    let code = match key {
        'K' => 40,
        'B' => 11,
        _ => return Err("the number of this key is not known here".into()),
    };
    let mut flags = CGEventFlags(0);
    if modifiers & ALT != 0 {
        flags |= CGEventFlags::MaskAlternate;
    }
    if modifiers & SHIFT != 0 {
        flags |= CGEventFlags::MaskShift;
    }
    for down in [true, false] {
        let press = CGEvent::new_keyboard_event(None, code, down).ok_or("no key")?;
        CGEvent::set_flags(Some(&press), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&press));
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}

#[cfg(windows)]
fn press(key: char, modifiers: u32) -> Checked {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_MENU, VK_SHIFT};
    let held = [(ALT, VK_MENU), (SHIFT, VK_SHIFT)].into_iter().filter(|(bit, _)| modifiers & bit != 0).map(|(_, code)| code as u8);
    let keys: Vec<u8> = held.chain([key as u8]).collect();
    // SAFETY: only numbers.
    unsafe {
        keys.iter().for_each(|key| keybd_event(*key, 0, 0, 0));
        std::thread::sleep(Duration::from_millis(40));
        keys.iter().rev().for_each(|key| keybd_event(*key, 0, KEYEVENTF_KEYUP, 0));
    }
    Ok(())
}

/// A Mac only lets programs press keys that the user allowed to.
#[cfg(target_os = "macos")]
fn may_press() -> bool {
    // SAFETY: only a question.
    unsafe { objc2_application_services::AXIsProcessTrusted() }
}

#[cfg(not(target_os = "macos"))]
fn may_press() -> bool {
    true
}

fn try_shortcut() -> Checked {
    if !may_press() {
        return Err(not_here("not allowed under Accessibility"));
    }
    if is_wayland() {
        return Err(not_here("only the desktop itself can press keys for its shortcuts. scripts/wayland.sh lets it do that"));
    }
    PRESSED.set(0);
    require(shortcuts::take(1, "check", ALT | SHIFT, u32::from(b'K'), "OddSnap check"), "it was not given")?;
    require(shortcuts::update(), "it was not given in the end")?;
    pump(300);
    press('K', ALT | SHIFT)?;
    pump(1000);
    let first = PRESSED.get();
    shortcuts::release(1..=1);
    shortcuts::update();
    pump(300);
    press('K', ALT | SHIFT)?;
    pump(500);
    require(first == 1, format!("called {first} times"))?;
    require(PRESSED.get() == first, "still there after it was given back")
}

fn try_keys(area: Rect) -> Checked {
    // A Mac only tells about keys that go to other programs.
    if cfg!(target_os = "macos") {
        output("open", &["-a", "Finder"])?;
        pump(1000);
    }
    let overlay = Arc::new(InputOverlay::new(true, Some(Keys::All), SystemClock::shared()));
    let watcher = input::watch(overlay.clone()).map_err(|why| not_here(&why.to_string()))?;
    pump(300);
    press('B', 0)?;
    pump(300);
    let seen = overlay.observe(area, None).map(|moment| moment.keys).unwrap_or_default();
    drop(watcher);
    if !may_press() {
        return Err(not_here("not allowed under Accessibility"));
    }
    require(seen.eq_ignore_ascii_case("b"), format!("seen: '{seen}'"))
}

fn try_wheel(area: Rect, heard: &Heard) -> Checked {
    if !input::can_scroll() || !may_press() {
        return Err(not_here("not allowed"));
    }
    input::move_pointer(Point { x: area.x + area.w / 2, y: area.y + area.h / 2 });
    pump(300);
    heard.borrow_mut().clear();
    // Five notches, in the small steps of a scrolling capture.
    for _ in 0..40 {
        input::scroll(-15);
        pump(16);
    }
    pump(500);
    let steps: i32 = heard.borrow().iter().map(|input| if let Input::Wheel { steps, .. } = input { *steps } else { 0 }).sum();
    println!("     {steps} steps");
    // A Mac scrolls in pixels, so its steps are not notches.
    require(if cfg!(target_os = "macos") { steps < 0 } else { (-6..=-4).contains(&steps) }, format!("{steps} steps instead of -5"))
}

/// Always as strong, so that it can be looked at.
fn level(_: f64) -> f64 {
    0.18
}

/// What somebody sees. On Linux a picture of ours ends the flash first, so another program takes it.
fn seen(area: Rect) -> Result<Image, Problem> {
    if !cfg!(target_os = "linux") {
        return Ok(screen::grab(area, false)?);
    }
    let crop = format!("{}x{}+{}+{}", area.w, area.h, area.x, area.y);
    let done = Command::new("import").args(["-window", "root", "-crop", &crop, "-depth", "8", "rgb:-"]).output().map_err(|why| why.to_string())?;
    let pixels: Vec<u32> = done.stdout.chunks_exact(3).map(|part| 0xFF00_0000 | u32::from(part[0]) << 16 | u32::from(part[1]) << 8 | u32::from(part[2])).collect();
    require(pixels.len() == area.w as usize * area.h as usize, format!("import gave {} pixels", pixels.len()))?;
    Ok(Image { pixels, width: area.w, height: area.h })
}

fn try_flash(folder: &Path, area: Rect) -> Checked {
    const LONG: f64 = 900.0;
    let part = Rect::new(area.x + 30, area.y + 20, area.w - 60, area.h - 40);
    if !surface::can_blend() {
        return Err(not_here("nothing puts windows together here, so there is none"));
    }
    if is_wayland() {
        return Err(not_here("no other program of X sees the whole screen"));
    }
    let plain = screen::grab(area, false)?;
    let windows = window_list::all(screen::monitors()[0].area, NO_WINDOW).len();
    let start = Instant::now();
    surface::flash(part, Some(vec![Point { x: 0, y: 0 }, Point { x: part.w, y: 0 }, Point { x: 0, y: part.h }]), false, LONG, level);
    let took = start.elapsed();
    println!("     showing it took {:.1} ms", took.as_secs_f64() * 1000.0);
    pump(300);
    let with = seen(area)?;
    save(folder, &with, "flash")?;
    let (inside, outside) = (color(&with, 60, 50), color(&with, area.w - 60, area.h - 50));
    println!("     {outside:?} below, {inside:?} in the flash");
    // Elsewhere the system leaves it out of pictures.
    if cfg!(target_os = "linux") {
        let more = |a: u8, b: u8| (20..60).contains(&(i32::from(a) - i32::from(b)));
        require(more(inside.1, outside.1) && more(inside.2, outside.2), format!("{outside:?} becomes {inside:?}"))?;
    } else {
        require(inside == color(&plain, 60, 50), "it is in the picture")?;
    }
    pump(1200);
    let after = screen::grab(area, false)?;
    require(color(&after, 60, 50) == color(&plain, 60, 50), "it did not go away")?;
    // The next capture has none of it.
    let start = Instant::now();
    surface::flash(part, None, false, LONG, level);
    // The first one also gets everything ready, which a slow machine takes its time for.
    let took = took.min(start.elapsed());
    println!("     the next one took {:.1} ms", took.as_secs_f64() * 1000.0);
    pump(20);
    let hidden = surface::hide_from_picture();
    let next = screen::grab(area, false)?;
    drop(hidden);
    save(folder, &next, "flash-next")?;
    require(color(&next, 60, 50) == color(&plain, 60, 50), "it is in the next picture")?;
    pump(1200);
    for _ in 0..20 {
        surface::flash(part, None, false, 110.0, level);
        pump(30);
    }
    pump(800);
    let left = window_list::all(screen::monitors()[0].area, NO_WINDOW).len();
    require(left <= windows, format!("{} are left of many", left.saturating_sub(windows)))?;
    require(took < Duration::from_millis(100), "it takes too long")
}

fn record(folder: &Path, area: Rect, format: Format, time: u64, with: With) -> Result<PathBuf, Problem> {
    let ffmpeg = Finder::new(ffmpeg_folder()).find();
    if ffmpeg.is_none() && format != Format::Gif {
        return Err(not_here("there is no FFmpeg"));
    }
    let settings = RecordingSettings::from(&serde_json::json!({ "RecordingFps": 30, "GifFps": 15 }));
    let name = ["recording", "recording with sound", "recording with microphone", "recording with camera"][with as usize];
    let path = folder.join(format!("{name}.{}", format.ending()));
    let report: oddsnap_recording::Report = Arc::new(|event| match event {
        oddsnap_recording::Event::Lost(what) => println!("     lost: {what}"),
        oddsnap_recording::Event::Log(place, what) => println!("     {place}: {what}"),
    });
    recorded::prepare(true)?;
    let (frames, _) = recorded::screen(area, true, false, report.clone());
    let what = What { path, format, size: Size::new(area.w, area.h) };
    let mut sources = Sources::silent(frames);
    sources.desktop = (with == With::Sound).then(|| recorded::desktop_sound(None));
    sources.microphone = (with == With::Microphone).then(|| recorded::microphone(None));
    sources.camera = (with == With::Camera).then(|| (recorded::camera(None), CameraOptions { corner: Corner::BottomRight, size: CameraSize::Large, mirror: false }));
    let session = Session::start(ffmpeg, what, &settings, sources, SystemClock::shared(), report).map_err(|why| why.to_string())?;
    pump(time);
    let done = session.finish().map_err(|why| why.to_string())?;
    require(!done.ended_early, "it ended early")?;
    let length = std::fs::metadata(&done.path).map_err(|why| why.to_string())?.len();
    require(length > 500, format!("the file has {length} bytes"))?;
    require(done.picture.is_some(), "there is no picture of it")?;
    Ok(done.path)
}

/// A tone of so many seconds, as a file that every system can play.
fn tone(seconds: u32) -> Vec<u8> {
    const RATE: u32 = 44_100;
    let length = RATE * seconds * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + length).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(length.to_le_bytes());
    let turn = f64::from(RATE) / 440.0 / std::f64::consts::TAU;
    file.extend((0..RATE * seconds).flat_map(|n| (((f64::from(n) / turn).sin() * 8000.0) as i16).to_le_bytes()));
    file
}

/// Another program plays a tone, which has to be in the recording. The microphones of these machines hear the same tone,
/// or one of their own.
fn try_recorded_sound(folder: &Path, area: Rect, with: With) -> Checked {
    if recorded::speakers().is_empty() {
        return Err(not_here("no speakers"));
    }
    if with == With::Microphone && recorded::microphones().is_empty() {
        return Err(not_here("no microphone"));
    }
    let file = folder.join("tone.wav");
    std::fs::write(&file, tone(8)).map_err(|why| why.to_string())?;
    let mut player = if cfg!(windows) {
        let mut player = Command::new("powershell");
        player.args(["-NoProfile", "-Command", "(New-Object Media.SoundPlayer $env:TONE).PlaySync()"]).env("TONE", &file);
        player
    } else {
        let mut player = Command::new(if cfg!(target_os = "macos") { "afplay" } else { "paplay" });
        player.arg(&file);
        player
    };
    let mut player = player.spawn().map_err(|why| format!("nothing plays the tone: {why}"))?;
    let video = record(folder, area, Format::Mp4, 4000, with);
    let _ = player.kill();
    let _ = player.wait();
    let ffmpeg = Finder::new(ffmpeg_folder()).find().ok_or("there is no FFmpeg")?;
    let done = Command::new(ffmpeg).args(["-hide_banner", "-i"]).arg(video?).args(["-map", "0:a", "-af", "volumedetect", "-f", "null", "-"]).output();
    let about = String::from_utf8_lossy(&done.map_err(|why| why.to_string())?.stderr).into_owned();
    let loudest = about.split("max_volume: ").nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|db| db.parse::<f64>().ok());
    println!("     the loudest is {loudest:?} dB");
    // The made-up microphone of Windows gives nothing but silence. That it is in the file is all that can be seen.
    let least = if cfg!(windows) && with == With::Microphone { -95.0 } else { -40.0 };
    require(loudest.is_some_and(|db| db > least), format!("the tone is not in it: {about}"))
}

/// The camera covers a corner of the red window with its own picture.
fn try_camera(folder: &Path, area: Rect) -> Checked {
    let all = recorded::cameras().map_err(|why| why.to_string())?;
    all.iter().for_each(|camera| println!("     {} ({})", camera.name, camera.id));
    if all.is_empty() {
        return Err(not_here("no camera"));
    }
    // One takes a few seconds to start.
    let video = record(folder, area, Format::Mp4, 9000, With::Camera)?;
    let ffmpeg = Finder::new(ffmpeg_folder()).find().ok_or("there is no FFmpeg")?;
    let still = folder.join("camera.png");
    let done = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-y", "-ss", "7", "-i"]).arg(video).args(["-frames:v", "1"]).arg(&still).output();
    let done = done.map_err(|why| why.to_string())?;
    require(done.status.success(), String::from_utf8_lossy(&done.stderr))?;
    let picture = oddsnap_pictures::open::file(&still).map_err(|why| why.to_string())?;
    require_red(&picture, 20, 20)?;
    let corner = color(&picture, picture.width - 70, picture.height - 50);
    require(!is_red(corner), format!("no camera is in the corner, only {corner:?}"))
}

/// A window and a picture on the monitor beside the main one.
fn try_second_monitor(folder: &Path) -> Checked {
    let monitors = screen::monitors();
    let Some(second) = monitors.iter().find(|monitor| !monitor.is_main).copied() else { return Err(not_here("no second monitor")) };
    let area = Rect::new(second.work.x + 60, second.work.y + 60, 400, 300);
    let (window, _) = red_window(Kind::Float, area, second.scale.min(1.4)).ok_or("no window opens there")?;
    pump(1200);
    let checked = (|| {
        let picture = screen::grab(area, false)?;
        save(folder, &picture, "second monitor")?;
        require_red(&picture, 20, 20)?;
        let whole = screen::grab(second.area, false)?;
        require((whole.width, whole.height) == (second.area.w, second.area.h), format!("size {} x {}", whole.width, whole.height))?;
        // Over the edge between the two, as the capture screen does.
        let main = monitors.iter().find(|monitor| monitor.is_main).copied().unwrap_or(second);
        let left = main.area.x.min(second.area.x);
        let top = main.area.y.min(second.area.y);
        let all = Rect::new(left, top, main.area.right().max(second.area.right()) - left, main.area.bottom().max(second.area.bottom()) - top);
        let both = screen::grab(all, false)?;
        save(folder, &both, "both monitors")?;
        require_red(&both, area.x - all.x + 20, area.y - all.y + 20)?;
        let video = record(folder, area, Format::Mp4, 2500, With::Nothing)?;
        let frames = frames_in(&video)?;
        require(frames > 45, format!("{frames} pictures"))
    })();
    surface::close(window);
    checked
}

fn frames_in(video: &Path) -> Result<usize, Problem> {
    let ffmpeg = Finder::new(ffmpeg_folder()).find().ok_or("there is no FFmpeg")?;
    let done = Command::new(ffmpeg).args(["-hide_banner", "-i"]).arg(video).args(["-map", "0:v", "-f", "null", "-"]).output().map_err(|why| why.to_string())?;
    let about = String::from_utf8_lossy(&done.stderr).into_owned();
    let count = about.rsplit("frame=").next().and_then(|rest| rest.split_whitespace().next()).and_then(|count| count.parse().ok());
    count.ok_or(Problem::Wrong(about))
}

fn find_window(near: Rect) -> Option<Rect> {
    // Some systems count the title and the edges, and some put it where they want.
    let is_near = |found: Rect| (found.w - near.w).abs() < 30 && (0..80).contains(&(found.h - near.h));
    window_list::all(screen::monitors()[0].area, NO_WINDOW).into_iter().map(|window| window.area).find(|area| is_near(*area))
}

/// None where the system cannot be asked.
#[cfg(target_os = "linux")]
fn has_icon() -> Option<bool> {
    let name = "string:org.kde.StatusNotifierWatcher";
    let question = ["--session", "--print-reply", "--dest=org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.freedesktop.DBus.Properties.Get", name, "string:RegisteredStatusNotifierItems"];
    let done = Command::new("dbus-send").args(question).output().ok().filter(|done| done.status.success())?;
    Some(String::from_utf8_lossy(&done.stdout).contains("StatusNotifierItem"))
}

#[cfg(not(target_os = "linux"))]
fn has_icon() -> Option<bool> {
    None
}

/// Where `get_ffmpeg` of `oddsnap-extras` put one.
fn ffmpeg_folder() -> Vec<PathBuf> {
    std::env::var_os("ODDSNAP_FFMPEG").map(PathBuf::from).into_iter().collect()
}

/// Plays silence through the sound system, as the recording editor plays a film.
fn try_speaker() -> Checked {
    let mut speaker = Speaker::open().ok_or_else(|| not_here("no speakers"))?;
    let start = Instant::now();
    let mut written = 0;
    while speaker.played() < 44_100 && start.elapsed() < Duration::from_secs(5) {
        while speaker.has_room() && written < 88_200 {
            require(speaker.write(&vec![0; PIECE]), "it takes no sound")?;
            written += PIECE;
        }
        pump(20);
    }
    println!("     {} of {written} bytes after {:.2} s", speaker.played(), start.elapsed().as_secs_f64());
    require(speaker.played() >= 44_100, "it does not go on")?;
    speaker.reset();
    require(speaker.played() < 44_100, "it goes on after a reset")
}

fn main() -> ExitCode {
    if std::env::var_os("CI").is_none() {
        eprintln!("This uses the pointer, the keys and the clipboard, so it only runs on GitHub's machines.");
        return ExitCode::FAILURE;
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = PathBuf::from(arguments.first().map_or("system-check", String::as_str));
    std::fs::create_dir_all(&folder).expect("a folder for the pictures");
    events::start(happened).expect("the system has no windows");
    println!("{}, accent {:?}, wallpaper {:?}, language {}", if screen::is_dark() { "dark" } else { "light" }, screen::accent(), screen::wallpaper(), this_pc::language());
    let monitors = screen::monitors();
    monitors.iter().for_each(|monitor| println!("{monitor:?}"));
    let mut checks = Checks { folder, problems: Vec::new(), needs_all: false };

    checks.check("There is a monitor", |_| require(monitors.first().is_some_and(|monitor| monitor.area.w > 100), "none"));
    let Some(monitor) = monitors.first().copied() else { return ExitCode::FAILURE };
    checks.check("Pictures of the screen are allowed", |_| {
        if !screen::can_capture() {
            screen::ask_to_capture();
        }
        require(screen::can_capture(), "the system says no")
    });
    let area = Rect::new(monitor.work.x + 100, monitor.work.y + 100, 400, 300);
    let Some((window, heard)) = red_window(Kind::Float, area, monitor.scale.min(1.4)) else {
        eprintln!("FAIL A window opens");
        return ExitCode::FAILURE;
    };
    pump(1500);
    checks.check("A screenshot flashes", |folder| try_flash(folder, area));
    let has = |what: &str| arguments.iter().any(|argument| argument == what);
    if has("devices") {
        // Here they have to be there.
        checks.needs_all = true;
        checks.check("A second monitor", try_second_monitor);
        // There is no made-up sound card for Windows on Arm.
        checks.needs_all = !cfg!(all(windows, target_arch = "aarch64"));
        checks.check("Sound is played", |_| try_speaker());
        checks.check("Sound is recorded", |folder| try_recorded_sound(folder, area, With::Sound));
        checks.check("The microphone is recorded", |folder| try_recorded_sound(folder, area, With::Microphone));
        checks.needs_all = true;
        checks.check("The camera is recorded", |folder| try_camera(folder, area));
    } else if !has("flash") {
        everything(&mut checks, area, window, &heard);
    }
    surface::close(window);
    pump(200);
    if checks.problems.is_empty() {
        println!("Everything works.");
        return ExitCode::SUCCESS;
    }
    println!("{} do not work: {}", checks.problems.len(), checks.problems.join("; "));
    ExitCode::FAILURE
}

fn everything(checks: &mut Checks, area: Rect, red: Handle, heard: &Heard) {
    checks.check("The icon is in the panel", |_| {
        let icon = tray::Tray::new("OddSnap check");
        icon.add();
        pump(1500);
        match has_icon() {
            Some(is_there) => require(is_there, "it is not there"),
            None => Err(not_here("nobody can be asked for it, but nothing went wrong")),
        }
    });
    checks.check("A picture of the screen has the right pixels", |folder| {
        let picture = screen::grab(area, false)?;
        save(folder, &picture, "area")?;
        require((picture.width, picture.height) == (area.w, area.h), format!("size {} x {}", picture.width, picture.height))?;
        require_red(&picture, 20, 20)?;
        require_red(&picture, area.w - 20, area.h - 20)
    });
    checks.check("The whole screen", |folder| save(folder, &screen::grab(screen::monitors()[0].area, true)?, "screen"));
    // One with a title, as programs have. The other one is like the bar of OddSnap, which is not for pictures of windows.
    let size = (360, 240);
    let titled = Kind::Titled { title: "OddSnap check window".into(), smallest: size, largest: size, owner: NO_WINDOW, is_on_top: false, is_tool: false };
    let area_of_red = area;
    let area = Rect::new(area.right() + 60, area.y, size.0, size.1);
    let opened = red_window(titled, area, 1.0);
    let window = opened.as_ref().map_or(NO_WINDOW, |(window, _)| *window);
    pump(1000);
    checks.check("Windows are found where they are", |_| {
        let all = window_list::all(screen::monitors()[0].area, NO_WINDOW);
        all.iter().for_each(|window| println!("     {window:?}"));
        require(find_window(area).is_some(), format!("none is at {area:?}"))
    });
    checks.check("The window in use", |_| {
        surface::activate(window);
        pump(500);
        window_list::in_front(NO_WINDOW).map(drop).map_err(Problem::from)
    });
    checks.check("One window alone", |folder| {
        if is_wayland() {
            return Err(not_here("no program can ask for one, so the area around it is taken"));
        }
        let found = find_window(area).and_then(window_list::at).ok_or("there is none")?;
        let picture = screen::grab_window(found)?;
        save(folder, &picture, "window")?;
        require_red(&picture, picture.width / 2, picture.height - 40)
    });
    surface::close(window);
    let (area, window) = (area_of_red, red);
    pump(500);
    checks.check("The pointer moves", |_| {
        let to = Point { x: area.x + 50, y: area.y + 60 };
        input::move_pointer(to);
        pump(200);
        let at = input::pointer();
        require((at.x - to.x).abs() <= 2 && (at.y - to.y).abs() <= 2, format!("{at:?} instead of {to:?}"))?;
        match screen::pointer_picture() {
            None if cfg!(windows) => Err(not_here("Windows shows no pointer on a computer without a mouse")),
            None if is_wayland() => Err(not_here("the desktop itself puts the pointer into its pictures")),
            picture => require(picture.is_some_and(|(picture, _)| picture.width > 4), "it has no picture"),
        }
    });
    checks.check("A shortcut works in every program", |_| try_shortcut());
    checks.check("Keys are seen for recordings", |_| try_keys(area));
    surface::activate(window);
    pump(500);
    checks.check("A page is scrolled at the pace of a mouse wheel", |_| try_wheel(area, heard));
    checks.check("Text in the clipboard", |_| {
        clipboard::copy_text("before")?;
        let before = clipboard::copies();
        clipboard::copy_text("Zażółć 日本語")?;
        pump(300);
        require(clipboard::is_still_there(clipboard::copies()) && !clipboard::is_still_there(before), "it does not know its own copy")?;
        let text = clipboard::text();
        require(text.as_deref() == Some("Zażółć 日本語"), format!("{text:?}"))
    });
    checks.check("A picture in the clipboard", |_| {
        let picture = Image { pixels: vec![RED_PIXEL; 60 * 40], width: 60, height: 40 };
        clipboard::copy(&picture, None)?;
        pump(300);
        require(clipboard::has_picture(), "it is not noticed")?;
        let back = clipboard::picture()?.ok_or("nothing")?;
        require((back.width, back.height) == (60, 40), format!("size {} x {}", back.width, back.height))?;
        require_red(&back, 30, 20)?;
        if cfg!(target_os = "linux") {
            // It asks this program, which has to answer meanwhile.
            let asked = std::thread::spawn(|| Command::new("xclip").args(["-selection", "clipboard", "-t", "TARGETS", "-o"]).output());
            events::wait_until(&|| asked.is_finished());
            let answer = asked.join().map_err(|_| "xclip")?.map_err(|why| why.to_string())?;
            require(String::from_utf8_lossy(&answer.stdout).contains("image/png"), "other programs don't see a PNG")?;
        }
        Ok(())
    });
    checks.check("Text is read from a picture", |_| {
        println!("     languages: {:?}", reading::languages());
        let picture = screen::grab(area, false)?;
        let text = reading::read(&picture, "en-US", "en-US")?;
        require(text.contains("OddSnap") && text.contains("2468"), format!("'{text}'"))
    });
    checks.check("Many pictures in a row", |_| {
        let start = Instant::now();
        let mut last = None;
        for _ in 0..60 {
            last = Some(screen::grab(area, false)?);
        }
        println!("     {:.1} ms each", start.elapsed().as_secs_f64() * 1000.0 / 60.0);
        require_red(&last.ok_or("none")?, 20, 20)
    });
    checks.check("A video is recorded", |folder| {
        let video = record(folder, area, Format::Mp4, 2500, With::Nothing)?;
        let ffmpeg = Finder::new(ffmpeg_folder()).find().ok_or("there is no FFmpeg")?;
        let about = describe(&ffmpeg, &video).unwrap_or_default();
        let frames = frames_in(&video)?;
        println!("     {frames} pictures");
        require(about.contains("Video: h264") && about.contains(" 400x300") && frames > 45, format!("{frames} pictures, {about}"))
    });
    checks.check("A GIF is recorded", |folder| record(folder, area, Format::Gif, 1500, With::Nothing).map(drop));
    checks.check("The sound cards are listed", |_| {
        println!("     {} speakers, {} microphones", recorded::speakers().len(), recorded::microphones().len());
        Ok(())
    });
    checks.check("Sound is played", |_| try_speaker());
    checks.check("Sound is recorded", |folder| try_recorded_sound(folder, area, With::Sound));
    checks.check("Files go to the trash", |folder| {
        let file = std::path::absolute(folder.join("trash me.txt")).map_err(|why| why.to_string())?;
        std::fs::write(&file, "x").map_err(|why| why.to_string())?;
        let is_recycled = files::recycle(&file).map_err(|why| why.to_string())?;
        if !is_recycled {
            return Err(not_here("there is no trash"));
        }
        require(!file.exists(), "it is still there")
    });
    checks.check("The screen stays on", |_| {
        drop(this_pc::keep_awake("OddSnap check"));
        Ok(())
    });
    checks.check("A window is kept out of pictures", |folder| {
        let start = Start { kind: Kind::Float, area, blends: false, is_click_through: false, in_captures: InCaptures::Never, right_to_left: false };
        let secret = surface::open(start, Rc::new(|_, _| false)).ok_or("no window")?;
        surface::show(secret, false);
        surface::fill(secret, Color::rgb(20, 220, 60));
        pump(500);
        let hidden = surface::hide_from_picture();
        let picture = screen::grab(area, false);
        drop(hidden);
        surface::close(secret);
        let picture = picture?;
        save(folder, &picture, "kept-out")?;
        require_red(&picture, 20, 20)
    });
}
