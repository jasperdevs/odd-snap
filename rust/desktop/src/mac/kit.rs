//! What several parts of the Mac half need.

use super::rules::drawn::divided;
use super::rules::places::{Area, Space};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage, NSScreen};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreate, CGBitmapInfo, CGBlendMode, CGColorRenderingIntent, CGColorSpace, CGColorSpaceModel, CGContext, CGDataProvider, CGImage,
};
use objc2_foundation::{NSArray, NSError, NSRunLoop, NSRunLoopCommonModes, NSTimer, NSURL};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// macOS cannot go on after a panic that goes through it.
pub fn guarded<T>(otherwise: T, act: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(act)).unwrap_or(otherwise)
}

pub fn locked<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// AppKit only works on the main thread.
pub fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("this is for the main thread")
}

pub fn app() -> Retained<NSApplication> {
    NSApplication::sharedApplication(main_thread())
}

pub fn why(error: &NSError) -> String {
    error.localizedDescription().to_string()
}

pub fn url(path: &Path) -> Result<Retained<NSURL>, String> {
    NSURL::from_file_path(path).ok_or_else(|| "macOS does not know this file.".into())
}

// Places

static SPACE: Mutex<Option<Space>> = Mutex::new(None);

/// For any thread.
pub fn space() -> Space {
    let known = *locked(&SPACE);
    known.unwrap_or_else(|| if MainThreadMarker::new().is_some() { look_at_screens() } else { Space { factor: 1.0, height: 0.0 } })
}

/// At the start, and when the monitors changed.
pub fn look_at_screens() -> Space {
    let screens = NSScreen::screens(main_thread());
    let factor = screens.iter().map(|screen| screen.backingScaleFactor()).fold(1.0, f64::max);
    let space = Space { factor, height: screens.firstObject().map_or(0.0, |screen| screen.frame().size.height) };
    *locked(&SPACE) = Some(space);
    space
}

pub fn area_of(place: CGRect) -> Area {
    Area { x: place.origin.x, y: place.origin.y, w: place.size.width, h: place.size.height }
}

pub fn place_of(area: Area) -> CGRect {
    CGRect::new(CGPoint::new(area.x, area.y), CGSize::new(area.w, area.h))
}

/// From where AppKit has something on the screen.
pub fn from_appkit(place: CGRect) -> Rect {
    let space = space();
    space.pixels(space.flipped(area_of(place)))
}

pub fn to_appkit(area: Rect) -> CGRect {
    let space = space();
    place_of(space.flipped(space.points(area)))
}

pub fn point_from_appkit(at: CGPoint) -> Point {
    let space = space();
    space.pixel(at.x, space.height - at.y)
}

// Time

/// Stops when it is dropped.
pub struct Timer(Retained<NSTimer>);

impl Timer {
    /// Also while a menu or a question is open.
    pub fn new(milliseconds: u32, repeats: bool, act: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_| guarded((), &act));
        // SAFETY: it is made and fires on the main thread, so the block may hold anything.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(f64::from(milliseconds) / 1000.0, repeats, &block);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            Self(timer)
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.0.invalidate();
    }
}

// Pictures

/// Blue in the lowest byte, as everywhere in OddSnap.
const LITTLE: u32 = 2 << 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha {
    /// The colors are multiplied by it.
    Multiplied,
    Plain,
    Ignored,
}

impl Alpha {
    fn info(self) -> u32 {
        LITTLE | match self {
            Alpha::Multiplied => 2,
            Alpha::Plain => 4,
            Alpha::Ignored => 6,
        }
    }
}

pub fn srgb() -> Option<CFRetained<CGColorSpace>> {
    // SAFETY: a name that is always there.
    CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
}

/// A part of a picture that is `width` wide. Colors mean what `colors` says.
pub fn part_of(pixels: &[u32], width: i32, part: Rect, alpha: Alpha, colors: Option<&CGColorSpace>) -> Option<CFRetained<CGImage>> {
    unsafe extern "C-unwind" fn free(kept: *mut c_void, _: std::ptr::NonNull<c_void>, _: usize) {
        drop(Box::from_raw(kept.cast::<Vec<u32>>()));
    }
    let mut kept = Vec::with_capacity((part.w * part.h) as usize);
    for y in part.y..part.bottom() {
        kept.extend_from_slice(&pixels[(y * width + part.x) as usize..][..part.w as usize]);
    }
    let (start, bytes) = (kept.as_ptr(), kept.len() * 4);
    let kept = Box::into_raw(Box::new(kept));
    let (w, h) = (part.w as usize, part.h as usize);
    // SAFETY: the pixels stay where they are until macOS calls `free`, and there are as many as it is told.
    unsafe {
        let provider = CGDataProvider::with_data(kept.cast(), start.cast(), bytes, Some(free))?;
        CGImage::new(w, h, 8, 32, w * 4, colors, CGBitmapInfo(alpha.info()), Some(&provider), std::ptr::null(), true, CGColorRenderingIntent::RenderingIntentDefault)
    }
}

pub fn whole(image: &Image) -> Option<CFRetained<CGImage>> {
    part_of(&image.pixels, image.width, Rect::new(0, 0, image.width, image.height), Alpha::Plain, srgb().as_deref())
}

/// For AppKit, with a size in points.
pub fn for_appkit(picture: &CGImage, w: f64, h: f64) -> Retained<NSImage> {
    NSImage::initWithCGImage_size(NSImage::alloc(), picture, CGSize::new(w, h))
}

/// Memory that macOS draws in, from the top. It starts empty.
pub fn draw_in(pixels: &mut [u32], (w, h): (i32, i32), colors: Option<&CGColorSpace>, act: impl FnOnce(&CGContext)) -> bool {
    assert!(w >= 0 && h >= 0 && pixels.len() >= w as usize * h as usize);
    // SAFETY: the memory is as large as macOS is told, and it is done with it when the context goes.
    let context = unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), w as usize, h as usize, 8, w as usize * 4, colors, Alpha::Multiplied.info()) };
    context.as_deref().map(act).is_some()
}

/// As large as asked, still multiplied. In the colors of the picture itself, so that nothing is converted.
pub fn pixels_of(picture: &CGImage, w: i32, h: i32) -> Option<Vec<u32>> {
    let own = CGImage::color_space(Some(picture)).filter(|space| CGColorSpace::model(Some(space)) == CGColorSpaceModel::RGB);
    let colors = own.or_else(srgb);
    let mut pixels = vec![0; (w.max(0) * h.max(0)) as usize];
    let done = draw_in(&mut pixels, (w, h), colors.as_deref(), |context| {
        CGContext::set_blend_mode(Some(context), CGBlendMode::Copy);
        CGContext::draw_image(Some(context), CGRect::new(CGPoint::ZERO, CGSize::new(w.into(), h.into())), Some(picture));
    });
    done.then_some(pixels)
}

/// With its own size, as OddSnap keeps pictures.
pub fn image_of(picture: &CGImage) -> Option<Image> {
    let (width, height) = (CGImage::width(Some(picture)) as i32, CGImage::height(Some(picture)) as i32);
    let mut pixels = pixels_of(picture, width, height)?;
    pixels.iter_mut().for_each(|pixel| *pixel = divided(*pixel));
    (width > 0 && height > 0).then_some(Image { pixels, width, height })
}

pub fn urls(paths: &NSArray<NSURL>) -> Vec<std::path::PathBuf> {
    paths.iter().filter_map(|url| url.to_file_path()).collect()
}

/// Where OddSnap keeps what belongs to this user.
pub fn data_folder() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map_or_else(std::env::temp_dir, Into::into);
    home.join("Library/Application Support/OddSnap")
}
