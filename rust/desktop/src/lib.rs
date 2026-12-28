//! What OddSnap needs from macOS and Linux that is not the same on both. This file and those beside it say what that is;
//! `linux` and `mac` do it. Nothing else of OddSnap asks which of the two it runs on. Windows has its own package.
//!
//! Everything is for the main thread unless it says otherwise. Places are in pixels, as many as the monitor has, counted
//! from the corner of the main monitor. Keys have the numbers that Windows gives them, as everywhere in OddSnap.
#![cfg(any(target_os = "linux", target_os = "macos"))]

#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod system;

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
