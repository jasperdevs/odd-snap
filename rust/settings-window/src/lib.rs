//! The window with the settings on Windows. `oddsnap-pages` says what is on the pages, and this draws them with the
//! controls that Windows has itself (Windows.UI.Xaml), so nothing has to be installed.
//!
//! The program needs these two lines in its manifest, under `compatibility` and `application`. Without the second,
//! Windows refuses to put the controls in a window of a desktop program:
//! ```xml
//! <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" />
//! <maxversiontested Id="10.0.18362.0" />
//! ```
//! Every loop that reads messages asks `takes` first, or Tab and shortcuts do nothing in the window.
#![cfg(windows)]

mod appear;
#[allow(warnings, clippy::all)]
mod bindings;
mod cards;
mod dates;
mod dialogs;
mod drag;
mod filter;
mod history;
mod keys;
mod lists;
mod logos;
mod look;
mod motion;
mod page;
mod small;
mod tags;
mod wave;
mod wheel;
mod window;
mod xaml;

#[doc(hidden)]
pub use small::try_view;
pub use small::{ask as ask_in, close as close_small, handle as handle_of_small, open as open_small, refresh as refresh_small, restyle_all, Small};
pub use dates::WindowsDates;
pub use dialogs::choose_folder;
pub use history::{history_changed, index_changed, set_history, Answer, Delete, Shelf};
pub use keys::when_listening;
#[doc(hidden)]
pub use look::try_fonts;
pub use dialogs::try_question;
#[doc(hidden)]
pub use wheel::{offset as try_offset, turn_page as try_wheel};
#[doc(hidden)]
pub use motion::{try_slides, try_to_hold};
#[doc(hidden)]
pub use window::try_page;
pub use window::{close, follow, handle, keep_out, open, refresh, Start};

/// True when the message was for the controls of one of the windows. It is done then.
pub fn takes(message: &windows_sys::Win32::UI::WindowsAndMessaging::MSG) -> bool {
    window::takes(message) || small::takes(message)
}

/// For a shortcut that the app has taken from Windows, so the windows do not hear its keys. False when nobody waits for
/// one, and then it does what it always does.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    small::takes_shortcut(modifiers, key) || keys::takes_shortcut(modifiers, key)
}
