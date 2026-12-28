//! What OddSnap needs from macOS and Linux that is not the same on both. This file and those beside it say what that is;
//! `linux` and `mac` do it. Nothing else of OddSnap asks which of the two it runs on. Windows has its own package.
//!
//! Everything is for the main thread unless it says otherwise. Places are in pixels, as many as the monitor has, counted
//! from the corner of the main monitor. Keys have the numbers that Windows gives them, as everywhere in OddSnap.
//!
//! With the feature `made-up` there is no system at all: windows are only in memory, and tests say what happens to them.

#[cfg(all(target_os = "linux", not(feature = "made-up")))]
#[path = "linux/mod.rs"]
mod system;
#[cfg(all(target_os = "macos", not(feature = "made-up")))]
#[path = "mac/mod.rs"]
mod system;
// Windows moves here too. Until then it only has the made-up one.
#[cfg(any(windows, feature = "made-up"))]
#[path = "made_up/mod.rs"]
pub mod system;

pub mod clipboard;
pub mod events;
pub mod files;
pub mod input;
pub mod menu;
pub mod open_with;
pub mod recorded;
pub mod screen;
pub mod shortcuts;
pub mod surface;
pub mod this_pc;
pub mod tray;
pub mod window_list;

pub use system::letters::SystemFonts;
pub use system::reading::SystemReader;
pub use system::secrets::ThisUser;
pub use system::sounds::SystemSounds;
