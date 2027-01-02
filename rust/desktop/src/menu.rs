//! Menus. On macOS those of the system; on Linux, where they cannot be put anywhere, OddSnap draws them.

use crate::handle::Handle;
use crate::system::menu as system;
use oddsnap_core::geometry::Point;
use oddsnap_core::look::Look;

/// The texts are in the language of the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Entry(Entry),
    Group(String, Vec<Entry>),
    Line,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Not 0, which is for a menu where nothing was chosen.
    pub id: usize,
    pub text: String,
    pub shortcut: String,
    /// One of `oddsnap_core::icons`.
    pub icon: Option<&'static str>,
    pub is_chosen: bool,
    pub is_off: bool,
}

/// What of the menu is at the place where it opens. It goes elsewhere when it would leave the monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// The one where a line of text starts.
    Top,
    Bottom,
    TopEnd,
    BottomEnd,
    MiddleStart,
    MiddleEnd,
}

/// Waits until something is chosen or the menu is closed, while everything else goes on. So nothing may be borrowed.
/// `owner` had the mouse, and has it again after that.
pub fn show(owner: Handle, rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look) -> Option<usize> {
    system::show(owner, rows, at, corner, right_to_left, look)
}

/// Why the last one was not shown, once. Only Windows says that.
pub fn why_not() -> Option<String> {
    #[cfg(all(windows, not(feature = "made-up")))]
    return system::why_not();
    #[cfg(any(not(windows), feature = "made-up"))]
    None
}

/// Closes the menu that is open.
pub fn close() {
    system::close();
}
