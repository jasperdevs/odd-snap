//! The monitors, pictures of them, and how the system looks.

use crate::handle::Handle;
use crate::system::screen as system;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    /// The number that the system has for it.
    pub id: u64,
    pub area: Rect,
    /// Without panels, docks and the menu bar.
    pub work: Rect,
    pub scale: f32,
    pub is_main: bool,
    /// Pictures in a second.
    pub refresh_rate: u32,
}

/// The main one is first. Only empty without a screen.
pub fn monitors() -> Vec<Monitor> {
    system::monitors()
}

/// Whether one window can cover all monitors. On macOS each of them has desktops of its own, so the capture screen covers only
/// the one with the pointer.
pub fn can_span() -> bool {
    system::can_span()
}

/// False when the user first has to allow it in the settings of the system.
pub fn can_capture() -> bool {
    system::can_capture()
}

/// Asks the user to allow it.
pub fn ask_to_capture() {
    system::ask_to_capture();
}

static COMPATIBLE: AtomicBool = AtomicBool::new(false);

/// Only the oldest way to read the screen from now on, for PCs where the others go wrong.
pub fn be_compatible(is_on: bool) {
    COMPATIBLE.store(is_on, Ordering::Relaxed);
}

/// Systems with one way to read the screen do not ask.
pub fn is_compatible() -> bool {
    COMPATIBLE.load(Ordering::Relaxed)
}

/// What is on the screen now, without the windows of OddSnap that are not in captures. What is outside of the monitors is
/// black. `pointer`: with it. From any thread.
pub fn grab(area: Rect, pointer: bool) -> Result<Image, String> {
    system::grab(area, pointer)
}

/// The same for a capture screen that someone waits for. The graphics card can wait for something to change, so Windows only
/// asks it for what a plain copy gets wrong.
pub fn grab_quickly(area: Rect, pointer: bool) -> Result<Image, String> {
    #[cfg(all(windows, not(feature = "made-up")))]
    return system::grab_quickly(area, pointer);
    #[cfg(any(not(windows), feature = "made-up"))]
    system::grab(area, pointer)
}

/// `grab_quickly` while the caller does something else. Starts now.
pub struct Coming(Result<std::thread::JoinHandle<Result<Image, String>>, Result<Image, String>>);

impl Coming {
    pub fn start(area: Rect, pointer: bool) -> Self {
        // Elsewhere the system can want it from the main thread, or asks the user first.
        #[cfg(all(windows, not(feature = "made-up")))]
        if let Ok(thread) = std::thread::Builder::new().spawn(move || system::grab_beside(area, pointer)) {
            return Self(Ok(thread));
        }
        Self(Err(grab_quickly(area, pointer)))
    }

    pub fn wait(self) -> Result<Image, String> {
        match self.0 {
            Ok(thread) => thread.join().unwrap_or_else(|_| Err("Windows gave no picture of the screen.".into())),
            Err(there) => there,
        }
    }
}

impl From<Image> for Coming {
    fn from(picture: Image) -> Self {
        Self(Err(Ok(picture)))
    }
}

impl From<Result<Image, String>> for Coming {
    fn from(picture: Result<Image, String>) -> Self {
        Self(Err(picture))
    }
}

/// Whether something that may be a game fills a screen there. Then no window should come above it before the picture is taken.
pub fn is_full(area: Rect) -> bool {
    #[cfg(all(windows, not(feature = "made-up")))]
    return system::is_full(area);
    #[cfg(any(not(windows), feature = "made-up"))]
    !area.is_empty()
}

/// For who wants captures to be fast and does not mind the memory: what takes long to open is there before the next one.
/// Only Windows has something for this.
pub fn stay_ready(_stays: bool) {
    #[cfg(all(windows, not(feature = "made-up")))]
    system::stay_ready(_stays);
}

/// One window without anything in front of or behind it, with its see-through corners. For any program. Colors are
/// multiplied by how solid they are.
pub fn grab_window(window: Handle) -> Result<Image, String> {
    system::grab_window(window)
}

/// What the pointer looks like, not multiplied, and where its corner is on the screen.
pub fn pointer_picture() -> Option<(Image, Point)> {
    system::pointer_picture()
}

/// Puts the pointer into a picture of this part of the screen.
pub fn draw_pointer(pixels: &mut [u32], area: Rect) {
    system::draw_pointer(pixels, area);
}

/// The pointer as it is now, to draw it a little later.
#[cfg(all(windows, not(feature = "made-up")))]
pub(crate) use system::{see_pointer, Shown as Pointer};

#[cfg(any(not(windows), feature = "made-up"))]
pub(crate) struct Pointer {
    /// On the screen.
    pub place: Rect,
    shape: Image,
}

#[cfg(any(not(windows), feature = "made-up"))]
impl Pointer {
    /// The same number as long as it looks the same and stays where it is.
    pub fn look(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut look = DefaultHasher::new();
        (self.place.x, self.place.y, self.shape.width, &self.shape.pixels).hash(&mut look);
        look.finish()
    }

    pub fn draw(&self, pixels: &mut [u32], area: Rect) {
        put_pointer(pixels, area, (self.shape.clone(), Point { x: self.place.x, y: self.place.y }));
    }
}

/// None while no pointer is seen.
#[cfg(any(not(windows), feature = "made-up"))]
pub(crate) fn see_pointer() -> Option<Pointer> {
    pointer_picture().map(|(shape, at)| Pointer { place: Rect::new(at.x, at.y, shape.width, shape.height), shape })
}

/// For systems that only give a picture of it.
#[cfg(any(test, not(windows), feature = "made-up"))]
pub(crate) fn put_pointer(pixels: &mut [u32], area: Rect, (shape, at): (Image, Point)) {
    let place = Rect::new(at.x, at.y, shape.width, shape.height);
    let part = place.intersect(area);
    for y in part.y..part.bottom() {
        for x in part.x..part.right() {
            let color = shape.pixels[((y - at.y) * shape.width + x - at.x) as usize];
            let below = &mut pixels[((y - area.y) * area.w + x - area.x) as usize];
            let solid = color >> 24;
            let mixed = |shift: u32| (((color >> shift & 255) * solid + (*below >> shift & 255) * (255 - solid) + 127) / 255) << shift;
            *below = 0xFF00_0000 | mixed(16) | mixed(8) | mixed(0);
        }
    }
}

pub fn is_dark() -> bool {
    system::is_dark()
}

/// The color that the user chose for the system.
pub fn accent() -> Option<Color> {
    system::accent()
}

pub fn has_contrast() -> bool {
    system::has_contrast()
}

/// The colors of what OddSnap draws, on a monitor with this scale.
pub fn look(scale: f32) -> Look {
    system::contrast_theme(scale).unwrap_or_else(|| {
        let look = Look::of(system::STYLE, is_dark(), accent(), scale);
        Look { has_contrast: has_contrast(), ..look }
    })
}

/// The user turned movement off for the whole system.
pub fn reduces_motion() -> bool {
    system::reduces_motion()
}

/// A file with the picture behind the desktop. None for a plain color, or when reading it would ask the user something.
pub fn wallpaper() -> Option<std::path::PathBuf> {
    system::wallpaper()
}

/// There is one, but the system would ask the user before it can be read. So it waits until the user wants it.
pub fn asks_for_wallpaper() -> bool {
    system::asks_for_wallpaper()
}

/// The same as `wallpaper`, for when the user chose it: this can ask, and waits for the answer.
pub fn wallpaper_anyway() -> Option<std::path::PathBuf> {
    system::wallpaper_anyway()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_goes_over_the_picture_and_not_out_of_it() {
        let area = Rect::new(-10, 5, 3, 2);
        let mut pixels = vec![0xFF00_00FF; 6];
        let shape = Image { pixels: vec![0xFFFF_FFFF, 0x80FF_0000, 0, 0xFF12_3456], width: 2, height: 2 };
        // Its left half is beside the picture.
        put_pointer(&mut pixels, area, (shape.clone(), Point { x: -11, y: 5 }));
        assert_eq!(pixels, [0xFF80_007F, 0xFF00_00FF, 0xFF00_00FF, 0xFF12_3456, 0xFF00_00FF, 0xFF00_00FF]);
        let before = pixels.clone();
        put_pointer(&mut pixels, area, (shape, Point { x: 50, y: 50 }));
        assert_eq!(pixels, before);
    }
}
