//! Settings, history and the small windows on a Mac, with the controls of the Mac (AppKit). `oddsnap-pages`,
//! `oddsnap-gallery` and `oddsnap-panels` say what is in them. The functions have the names of those for Windows in
//! `oddsnap-settings-window`, so the app does not have to know which it uses. All of them belong to the main thread.
//!
//! The parts that need no Mac are also built for the tests on other systems.
#![cfg(any(target_os = "macos", test))]

mod cards;
mod key_codes;
mod order;
mod outline;
mod places;
mod symbols;
mod visits;

#[cfg(target_os = "macos")]
mod card_view;
#[cfg(target_os = "macos")]
mod controls;
#[cfg(target_os = "macos")]
mod dates;
#[cfg(target_os = "macos")]
mod dialogs;
#[cfg(target_os = "macos")]
mod finder;
#[cfg(target_os = "macos")]
mod history;
#[cfg(target_os = "macos")]
mod keys;
#[cfg(target_os = "macos")]
mod later;
#[cfg(target_os = "macos")]
mod lists;
#[cfg(target_os = "macos")]
mod look;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod side;
#[cfg(target_os = "macos")]
mod small;
#[cfg(target_os = "macos")]
mod views;
#[cfg(target_os = "macos")]
mod wave;
#[cfg(target_os = "macos")]
mod window;

#[cfg(target_os = "macos")]
pub use {
    dates::SystemDates,
    dialogs::choose_folder,
    history::{history_changed, index_changed, set_history, Answer, Delete, Shelf},
    keys::{takes_shortcut, when_listening},
    small::{ask as ask_in, close as close_small, handle as handle_of_small, open as open_small, refresh as refresh_small, restyle_all, Small},
    window::{close, handle, open, refresh, Error, Start},
};

/// For pictures of the windows, which `examples/pictures.rs` takes.
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub mod pictures {
    pub use crate::small::whole as whole_small;
    pub use crate::window::whole;
    use oddsnap_gallery::Tab;

    pub fn show_captures(tab: Tab) {
        crate::history::with_history(|window, history| history.try_tab(window, tab));
    }

    pub fn show_history_settings() {
        crate::history::with_history(|window, history| history.show_settings(window, true));
    }
}
