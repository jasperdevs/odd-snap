//! Linux. The windows that OddSnap draws itself are those of X, also on Wayland through Xwayland, because Wayland lets
//! no program say where its windows go. The dialogs are those of GTK and of the desktop.

pub mod clipboard;
pub mod events;
pub mod files;
pub mod input;
pub mod letters;
pub mod menu;
pub mod open_with;
pub mod reading;
pub mod recorded;
pub mod screen;
pub mod secrets;
pub mod shortcuts;
pub mod sounds;
pub mod speaker;
pub mod surface;
pub mod this_pc;
pub mod tray;
pub mod window_list;

mod bus;
mod cosmic_cursor;
mod dragging;
mod flash;
mod kde;
mod portal;
mod programs;
mod pulse;
mod typing;
mod x;

use crate::plain::entries;
use std::path::PathBuf;

/// Such as "GNOME", "KDE", "COSMIC" and "XFCE".
fn is_desktop(name: &str) -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|all| all.to_ascii_uppercase().contains(name))
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()) || std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

/// A folder of the XDG rules, which only count when they are whole paths.
fn folder(variable: &str, usual: &str) -> PathBuf {
    std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| home().join(usual))
}

fn config_folder() -> PathBuf {
    folder("XDG_CONFIG_HOME", ".config")
}

fn data_home() -> PathBuf {
    folder("XDG_DATA_HOME", ".local/share")
}

/// Where the settings are.
fn own_folder() -> PathBuf {
    config_folder().join("OddSnap")
}

/// What the user starts. The program inside of an AppImage is somewhere else every time.
fn program() -> String {
    let image = std::env::var_os("APPIMAGE").filter(|path| !path.is_empty()).map(PathBuf::from);
    image.or_else(|| std::env::current_exe().ok()).map(|path| path.to_string_lossy().into_owned()).unwrap_or_default()
}

fn is_from_a_build() -> bool {
    entries::is_from_a_build(&program())
}

/// For pictures in the folder that all users of the computer share: only this one can read it.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(bytes)
}

static TEXTS: std::sync::Mutex<Option<oddsnap_languages::Texts>> = std::sync::Mutex::new(None);

/// Most texts are translated before they come here. These few are only said by the parts for Linux.
fn translate(text: &str) -> String {
    let mut texts = TEXTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    texts.get_or_insert_with(|| oddsnap_languages::Texts::new("auto", &this_pc::language())).translate(text).into_owned()
}

/// For the terminal, which is where the log of a desktop session has it.
fn log(what: &str, error: impl std::fmt::Display) {
    eprintln!("OddSnap: {what}: {error}");
}
