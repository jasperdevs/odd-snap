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

/// One window without anything in front of or behind it, with its see-through corners. For any program. Colors are
/// multiplied by how solid they are.
pub fn grab_window(window: Handle) -> Result<Image, String> {
    system::grab_window(window)
}

/// What the pointer looks like, not multiplied, and where its corner is on the screen.
pub fn pointer_picture() -> Option<(Image, Point)> {
    system::pointer_picture()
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
        let is_dark = is_dark();
        let usual = if is_dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 95, 184) };
        let look = Look::new(is_dark, accent().unwrap_or(usual), scale);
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
