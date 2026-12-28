//! Giving captures to other programs and to the printer.

use crate::handle::Handle;
use crate::system::open_with as system;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use std::path::Path;

pub fn can_share() -> bool {
    system::can_share()
}

/// The share menu of the system, beside this part of the screen. `words` translates what it says itself.
pub fn share(path: &Path, beside: Rect, words: &dyn Fn(&str) -> String) -> Result<(), String> {
    system::share(path, beside, words)
}

/// Lets the user choose the program.
pub fn choose(path: &Path) -> Result<bool, String> {
    system::choose(path)
}

/// Asks for the printer. False when the user cancels. What goes wrong later comes to `failed`.
pub fn print(owner: Handle, picture: Image, failed: Box<dyn FnOnce(String) + Send>) -> Result<bool, String> {
    system::print(owner, picture, failed)
}
