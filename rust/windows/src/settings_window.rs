//! The settings, history and the small windows, made with the controls of each system: a package for each, with the same
//! functions. What is not the same for all is here.

#[cfg(windows)]
use oddsnap_settings_window as native;

use oddsnap_desktop::{surface, Handle, NO_WINDOW};

pub use native::{
    ask_in, close, close_small, history_changed, index_changed, refresh, refresh_small, restyle_all, set_history, takes_shortcut, when_listening,
    Answer, Delete, Shelf, Small, Start,
};
#[cfg(windows)]
pub use native::WindowsDates as SystemDates;

#[cfg(windows)]
fn why(error: windows_core::Error) -> String {
    error.message()
}

/// Before the loop of the program.
#[cfg(windows)]
pub fn get_ready() {
    oddsnap_desktop::system::events::look_first(native::takes);
}

/// Whether captures and shared screens show the windows of OddSnap. Pinned captures are always there to be seen.
pub fn keep_out(keeps: bool) {
    surface::keep_out(keeps);
    // Elsewhere the call above reaches these too.
    #[cfg(windows)]
    native::keep_out(keeps);
}

/// An error is from the system, in its own language.
pub fn open(start: Start) -> Result<(), String> {
    native::open(start).map_err(why)
}

pub fn open_panel(start: Small) -> Result<(), String> {
    native::open_small(start).map_err(why)
}

/// `NO_WINDOW` when it is not open.
pub fn handle() -> Handle {
    native::handle().map_or(NO_WINDOW, |window| Handle(window as u64))
}

/// None when the user chose nothing.
pub fn choose_folder(small: &str, old: &str) -> Result<Option<String>, String> {
    native::choose_folder(native::handle_of_small(small).unwrap_or(0), old).map_err(why)
}
