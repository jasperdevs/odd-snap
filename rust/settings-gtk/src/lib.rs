//! The window with the settings and the small windows on Linux, with GTK and libadwaita. `oddsnap-pages`,
//! `oddsnap-gallery` and `oddsnap-panels` say what is in them. `oddsnap-settings-window` is the same for Windows.
//!
//! Nothing newer than GTK 4.6 and libadwaita 1.1, which Ubuntu 22.04 has.

#[cfg(any(target_os = "linux", test))]
mod glyphs;
#[cfg(any(target_os = "linux", test))]
mod key_codes;
#[cfg(any(target_os = "linux", test))]
mod sizes;
#[cfg(any(target_os = "linux", test))]
mod styles;

#[cfg(target_os = "linux")]
mod buttons;
#[cfg(target_os = "linux")]
mod cards;
#[cfg(target_os = "linux")]
mod dates;
#[cfg(target_os = "linux")]
mod dialogs;
#[cfg(target_os = "linux")]
mod history;
#[cfg(target_os = "linux")]
mod keys;
#[cfg(target_os = "linux")]
mod lists;
#[cfg(target_os = "linux")]
mod look;
#[cfg(target_os = "linux")]
mod menus;
#[cfg(target_os = "linux")]
mod page;
#[cfg(target_os = "linux")]
mod small;
#[cfg(target_os = "linux")]
mod window;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
pub use all::*;

#[cfg(target_os = "linux")]
mod all {
    pub use crate::dates::SystemDates;
    pub use crate::dialogs::choose_folder;
    pub use crate::history::{history_changed, index_changed, set_history, Answer, Delete, Shelf};
    pub use crate::keys::when_listening;
    pub use crate::look::{hold_still, Error, Result};
    pub use crate::small::{
        ask as ask_in, close as close_small, handle as handle_of_small, open as open_small, refresh as refresh_small, restyle_all, Small,
    };
    pub use crate::window::{close, handle, open, refresh, Start};

    /// For a shortcut that the app has taken from the system, so the windows do not hear its keys. False when nobody
    /// waits for one, and then it does what it always does.
    pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
        crate::small::takes_shortcut(modifiers, key) || crate::keys::takes_shortcut(modifiers, key)
    }
}
