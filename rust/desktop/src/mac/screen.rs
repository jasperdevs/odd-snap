use super::capture::{self, NO_PICTURE};
use super::kit::{from_appkit, image_of, main_thread, pixels_of, place_of, space};
use super::rules::drawn::{divided, put};
use super::rules::names::{comes_with_the_system, needs_the_system};
use super::this_pc::defaults;
use crate::events::Handle;
use crate::screen::Monitor;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyClass;
use objc2::{msg_send, ClassType, MainThreadMarker};
use objc2_app_kit::*;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::*;
use objc2_foundation::{ns_string, NSNumber, NSURL};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, Style};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

fn number_of(screen: &NSScreen) -> u32 {
    let number = screen.deviceDescription().objectForKey(ns_string!("NSScreenNumber"));
    number.and_then(|number| number.downcast::<NSNumber>().ok()).map_or(0, |number| number.unsignedIntValue())
}

/// Pictures in a second. Monitors that change it say 0 when they are asked the old way.
pub fn refresh_rate_of(screen: Option<&NSScreen>) -> u32 {
    let mode = CGDisplayCopyDisplayMode(screen.map_or_else(|| CGMainDisplayID(), number_of));
    let rate = CGDisplayMode::refresh_rate(mode.as_deref()).round() as u32;
    let most = || screen.map_or(0, |screen| screen.maximumFramesPerSecond() as u32);
    [rate, most()].into_iter().find(|rate| *rate > 0).unwrap_or(60)
}

pub fn monitors() -> Vec<Monitor> {
    let scale = space().factor as f32;
    let monitor = |(i, screen): (usize, Retained<NSScreen>)| Monitor {
        id: number_of(&screen).into(),
        area: from_appkit(screen.frame()),
        work: from_appkit(screen.visibleFrame()),
        scale,
        // Always the first one of AppKit. What it calls the main one is that with the keyboard.
        is_main: i == 0,
        refresh_rate: refresh_rate_of(Some(&screen)),
    };
    NSScreen::screens(main_thread()).iter().enumerate().map(monitor).collect()
}

pub fn can_span() -> bool {
    false
}

pub fn can_capture() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// macOS only asks once. After that it is a switch in its settings, so those are shown.
pub fn ask_to_capture() {
    let asked = ns_string!("AskedForScreen");
    let kept = defaults();
    if kept.objectForKey(asked).is_some() {
        if let Some(page) = NSURL::URLWithString(ns_string!("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")) {
            NSWorkspace::sharedWorkspace().openURL(&page);
        }
    }
    // SAFETY: a text can be kept there.
    unsafe { kept.setObject_forKey(Some(asked), asked) };
    CGRequestScreenCaptureAccess();
}

/// Since macOS 14. Before that there is an older way, which Apple took out of what new programs may use.
fn has_screenshots() -> bool {
    AnyClass::get(c"SCScreenshotManager").is_some()
}

extern "C-unwind" {
    fn CGWindowListCreateImage(area: CGRect, which: u32, window: u32, how: u32) -> Option<NonNull<CGImage>>;
}

const ON_SCREEN: u32 = 1;
const THIS_WINDOW: u32 = 8;
const WITHOUT_SHADOW: u32 = 1;
const SHARP: u32 = 8;

fn older_picture(area: CGRect, which: u32, window: u32, how: u32) -> Result<CFRetained<CGImage>, String> {
    // SAFETY: it is still there in every macOS before 14 and after it, and what it gives belongs to who asked.
    unsafe { CGWindowListCreateImage(area, which, window, how).map(|picture| CFRetained::from_raw(picture)) }.ok_or_else(|| NO_PICTURE.into())
}

pub fn grab(area: Rect, pointer: bool) -> Result<Image, String> {
    if area.is_empty() {
        return Err("There is nothing to capture.".into());
    }
    let mut pixels = autoreleasepool(|_| if has_screenshots() { grab_parts(area) } else { grab_whole(area) })?;
    pixels.iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
    if pointer {
        if let Some((picture, at)) = pointer_picture() {
            put(&mut pixels, area.w, &picture, (at.x - area.x, at.y - area.y));
        }
    }
    Ok(Image { pixels, width: area.w, height: area.h })
}

fn grab_whole(area: Rect) -> Result<Vec<u32>, String> {
    let picture = older_picture(place_of(space().points(area)), ON_SCREEN, 0, SHARP)?;
    pixels_of(&picture, area.w, area.h).ok_or_else(|| NO_PICTURE.into())
}

fn grab_parts(area: Rect) -> Result<Vec<u32>, String> {
    let content = capture::content()?;
    let mut pixels = vec![0; area.w as usize * area.h as usize];
    for part in capture::parts(&content, area) {
        let to = part.to;
        let read = pixels_of(&*capture::picture(&part)?, to.w, to.h).ok_or(NO_PICTURE)?;
        for (y, row) in (to.y..).zip(read.chunks_exact(to.w as usize)) {
            pixels[y as usize * area.w as usize + to.x as usize..][..row.len()].copy_from_slice(row);
        }
    }
    Ok(pixels)
}

pub fn grab_window(window: Handle) -> Result<Image, String> {
    const GONE: &str = "The window is gone.";
    let number = u32::try_from(window.0).map_err(|_| GONE)?;
    autoreleasepool(|_| {
        let picture = if has_screenshots() {
            capture::picture_of_window(number)?.ok_or(GONE)?
        } else {
            // This means as large as the window.
            let all = CGRect::new(CGPoint::new(f64::INFINITY, f64::INFINITY), CGSize::ZERO);
            older_picture(all, THIS_WINDOW, number, WITHOUT_SHADOW | SHARP)?
        };
        image_of(&picture).ok_or_else(|| NO_PICTURE.into())
    })
}

pub fn pointer_picture() -> Option<(Image, Point)> {
    autoreleasepool(|_| {
        // Apple would like it to be in the picture of the screen already. But OddSnap can take it out again.
        // SAFETY: an old method that takes nothing and gives a cursor or nothing.
        let cursor: Option<Retained<NSCursor>> = unsafe { msg_send![NSCursor::class(), currentSystemCursor] };
        let cursor = cursor?;
        let image = cursor.image();
        let space = space();
        let size = image.size();
        let pixels = |points: f64| (points * space.factor).round() as i32;
        let (width, height) = (pixels(size.width), pixels(size.height));
        // It has several sizes, and gives the one that fits this best.
        let mut place = CGRect::new(CGPoint::ZERO, CGSize::new(width.into(), height.into()));
        // SAFETY: the place is there while this runs.
        let picture = unsafe { image.CGImageForProposedRect_context_hints(&mut place, None, None) }?;
        let read = pixels_of(&picture, width, height)?.into_iter().map(divided).collect();
        let (spot, at) = (cursor.hotSpot(), super::input::pointer());
        Some((Image { pixels: read, width, height }, Point { x: at.x - pixels(spot.x), y: at.y - pixels(spot.y) }))
    })
}

pub const STYLE: Style = Style::Mac;

pub fn is_dark() -> bool {
    defaults().stringForKey(ns_string!("AppleInterfaceStyle")).is_some_and(|style| style.to_string() == "Dark")
}

pub fn accent() -> Option<Color> {
    let color = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let part = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Color::rgb(part(color.redComponent()), part(color.greenComponent()), part(color.blueComponent())))
}

pub fn has_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

/// A Mac has more contrast, but no themes of colors for it.
pub fn contrast_theme(_scale: f32) -> Option<Look> {
    None
}

pub fn reduces_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

const SIPS_PATIENCE: Duration = Duration::from_secs(5);

/// It may not be there, or not be for OddSnap. From any thread, but the main one has to have time.
fn wallpaper_file() -> Option<PathBuf> {
    let find = |main| NSWorkspace::sharedWorkspace().desktopImageURLForScreen(&*NSScreen::mainScreen(main)?)?.to_file_path();
    if let Some(main) = MainThreadMarker::new() {
        return find(main);
    }
    let (tell, told) = std::sync::mpsc::channel();
    super::events::post(Box::new(move || drop(tell.send(find(main_thread())))));
    told.recv_timeout(Duration::from_secs(5)).ok()?
}

pub fn wallpaper() -> Option<PathBuf> {
    readable(wallpaper_file().filter(|path| comes_with_the_system(path))?)
}

pub fn asks_for_wallpaper() -> bool {
    wallpaper_file().is_some_and(|path| !comes_with_the_system(&path))
}

pub fn wallpaper_anyway() -> Option<PathBuf> {
    let path = wallpaper_file()?;
    // This is what macOS asks for, and it waits for the answer. The other program below would not get so much time.
    std::fs::File::open(&path).ok()?;
    readable(path)
}

/// As a kind of picture that OddSnap can read.
fn readable(path: PathBuf) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    if !needs_the_system(&path) {
        return Some(path);
    }
    let changed = path.metadata().and_then(|about| about.modified()).ok();
    let mut hash = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&(&path, changed), &mut hash);
    let copy = std::env::temp_dir().join(format!("oddsnap-wallpaper-{:x}.jpg", std::hash::Hasher::finish(&hash)));
    if copy.is_file() {
        return Some(copy);
    }
    let mut sips = std::process::Command::new("/usr/bin/sips");
    sips.args(["-s", "format", "jpeg"]).arg(&path).arg("--out").arg(&copy).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let (mut running, start) = (sips.spawn().ok()?, Instant::now());
    while start.elapsed() < SIPS_PATIENCE {
        match running.try_wait() {
            Ok(Some(status)) => return (status.success() && copy.is_file()).then_some(copy),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break,
        }
    }
    let _ = running.kill();
    let _ = running.wait();
    // Half of it would be taken for all of it the next time.
    let _ = std::fs::remove_file(&copy);
    None
}

pub fn draw_pointer(pixels: &mut [u32], area: Rect) {
    if let Some(pointer) = pointer_picture() {
        crate::screen::put_pointer(pixels, area, pointer);
    }
}
