//! The mouse and the keyboard of the user, in every program.

use crate::system::input as system;
use oddsnap_core::geometry::Point;
use oddsnap_drawing::Modifiers;
use oddsnap_recording::overlay::InputOverlay;
use std::sync::Arc;

pub fn pointer() -> Point {
    system::pointer()
}

pub fn move_pointer(to: Point) {
    system::move_pointer(to);
}

/// From any thread.
pub fn is_key_down(key: u32) -> bool {
    system::is_key_down(key)
}

/// Whether it was pressed since this was asked last, where the system knows that. Else whether it is down now.
#[cfg(all(windows, not(feature = "made-up")))]
pub fn was_pressed(key: u32) -> bool {
    system::was_pressed(key)
}

/// Whether it is down now.
#[cfg(any(not(windows), feature = "made-up"))]
pub fn was_pressed(key: u32) -> bool {
    is_key_down(key)
}

pub fn held() -> Modifiers {
    system::held()
}

/// Whether `scroll` reaches other programs.
pub fn can_scroll() -> bool {
    system::can_scroll()
}

/// Turns the wheel over whatever is under the pointer: 120 is one step, negative is down. Less than a step adds up. From
/// any thread.
pub fn scroll(amount: i32) {
    system::scroll(amount);
}

/// Tells the overlay of a recording about every click and key until this is dropped.
pub fn watch(overlay: Arc<InputOverlay>) -> oddsnap_recording::Result<Watcher> {
    system::Watcher::start(overlay).map(Watcher)
}

pub struct Watcher(#[allow(dead_code)] system::Watcher);
