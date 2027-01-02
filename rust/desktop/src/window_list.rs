//! The windows of all programs.

use crate::handle::Handle;
use crate::system::window_list as system;
use oddsnap_core::capture::Window;
use oddsnap_core::geometry::{Point, Rect};

/// From the top one down. `area` is what the capture covers, and `except` is the window of the capture itself.
pub fn all(area: Rect, except: Handle) -> Vec<Window> {
    system::all(area, except)
}

/// The window that covers exactly this part of the screen.
pub fn at(area: Rect) -> Option<Handle> {
    system::at(area)
}

/// Where the window in front is on the screen, or why it cannot be captured.
pub fn in_front(except: Handle) -> Result<(Handle, Rect), &'static str> {
    system::in_front(except)
}

/// What a program says it consists of around this point of the screen, the largest first. Slow, so not on the main thread.
pub fn parts_around(window: Handle, at: Point) -> Vec<Rect> {
    system::parts_around(window, at)
}

/// Gives a window of any program the keyboard.
pub fn activate(window: Handle) {
    system::activate(window);
}
