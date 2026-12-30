//! The settings, history and the small windows, made with the controls of each system: a package for each, with the same
//! functions. What is not the same for all is here.

#[cfg(target_os = "macos")]
use oddsnap_settings_appkit as native;
#[cfg(target_os = "linux")]
use oddsnap_settings_gtk as native;
#[cfg(windows)]
use oddsnap_settings_window as native;

use oddsnap_desktop::{surface, Handle, NO_WINDOW};
use std::cell::Cell;

pub use native::{
    ask_in, close, close_small, history_changed, index_changed, refresh, refresh_small, restyle_all, set_history, takes_shortcut, when_listening,
    Answer, Delete, Shelf, Small, Start,
};
#[cfg(not(windows))]
pub use native::SystemDates;
#[cfg(windows)]
pub use native::WindowsDates as SystemDates;

#[cfg(windows)]
fn why(error: windows_core::Error) -> String {
    error.message()
}

#[cfg(target_os = "linux")]
fn why(error: native::Error) -> String {
    error.to_string()
}

#[cfg(target_os = "macos")]
fn why(error: native::Error) -> String {
    error
}

/// Before the loop of the program.
pub fn get_ready() {
    #[cfg(windows)]
    oddsnap_desktop::system::events::look_first(native::takes);
}

thread_local! {
    static KEEPS_OUT: Cell<bool> = const { Cell::new(false) };
}

/// Whether captures and shared screens show the windows of OddSnap. Pinned captures are always there to be seen.
pub fn keep_out(keeps: bool) {
    KEEPS_OUT.set(keeps);
    surface::keep_out(keeps);
    // Elsewhere the call above reaches these too.
    #[cfg(windows)]
    native::keep_out(keeps);
}

/// The language of the app and "Disable animations", also for the small windows. A Mac only has its own setting.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn follow(language: &str, is_still: bool) {
    #[cfg(windows)]
    native::follow(language, is_still);
    #[cfg(target_os = "linux")]
    native::hold_still(is_still);
}

/// Windows does this itself for one that opens.
fn look_at_new() {
    if !cfg!(windows) && KEEPS_OUT.get() {
        surface::keep_out(true);
    }
}

/// An error is from the system, in its own language.
pub fn open(start: Start) -> Result<(), String> {
    #[cfg(windows)]
    let why = |error: windows_core::Error| format!("{} ({:#010X})", error.message(), error.code().0);
    native::open(start).map_err(why)?;
    look_at_new();
    Ok(())
}

pub fn open_panel(start: Small) -> Result<(), String> {
    native::open_small(start).map_err(why)?;
    look_at_new();
    Ok(())
}

/// `NO_WINDOW` when it is not open.
pub fn handle() -> Handle {
    native::handle().map_or(NO_WINDOW, |window| Handle(window as _))
}

/// None when the user chose nothing.
pub fn choose_folder(small: &str, old: &str) -> Result<Option<String>, String> {
    native::choose_folder(native::handle_of_small(small).unwrap_or(0), old).map_err(why)
}
