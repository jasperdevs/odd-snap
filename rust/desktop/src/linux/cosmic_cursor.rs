//! COSMIC keeps the size and the theme of the cursor in files and tells X programs nothing about them. Some themes change
//! with what is below the mouse, so the files are followed.

use super::x::X;
use super::{config_folder, data_home, is_desktop, surface};
use crate::plain::read_files;
use gtk4::gio::{self, prelude::*};
use gtk4::glib::{self, SourceId};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;
use x11rb::resource_manager::Database;

thread_local! {
    static WATCHES: RefCell<Vec<gio::FileMonitor>> = const { RefCell::new(Vec::new()) };
    static SOON: RefCell<Option<SourceId>> = const { RefCell::new(None) };
    static SHOWN: RefCell<Option<(Option<String>, Option<u32>)>> = const { RefCell::new(None) };
}

fn is_needed() -> bool {
    is_desktop("COSMIC") && std::env::var_os("XCURSOR_THEME").is_none() && std::env::var_os("XCURSOR_SIZE").is_none()
}

fn files() -> [PathBuf; 2] {
    [config_folder().join("cosmic/com.system76.CosmicComp/v1/cursor_size"), data_home().join("icons/default/index.theme")]
}

fn read() -> (Option<String>, Option<u32>) {
    let [size, theme] = files().map(|file| std::fs::read_to_string(file).unwrap_or_default());
    (read_files::cursor_theme(&theme).map(str::to_owned), read_files::cosmic_cursor_size(&size))
}

pub fn follow() {
    if !is_needed() {
        return;
    }
    SHOWN.set(Some(read()));
    for file in files() {
        if !file.parent().is_some_and(|folder| folder.is_dir()) {
            continue;
        }
        // The system allows only so many of them.
        let watch = gio::File::for_path(file).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE);
        match watch {
            Ok(watch) => {
                watch.connect_changed(|_, _, _, _| changed());
                WATCHES.with_borrow_mut(|all| all.push(watch));
            }
            Err(error) => super::log("cursor", error),
        }
    }
}

fn changed() {
    let soon = glib::timeout_add_local_once(Duration::from_millis(150), || {
        SOON.set(None);
        let now = Some(read());
        if SHOWN.replace(now.clone()) != now {
            surface::reload_cursors();
        }
    });
    if let Some(before) = SOON.replace(Some(soon)) {
        before.remove();
    }
}

/// What says how the cursor looks: that of the screen, with what the files of COSMIC say before it.
pub fn resources(x: &X) -> Database {
    let usual = x11rb::resource_manager::new_from_default(&x.c).unwrap_or_else(|_| Database::new_from_data(b""));
    let Some((theme, size)) = SHOWN.with_borrow(Clone::clone) else { return usual };
    let mut text = String::new();
    if let Some(theme) = theme {
        text += &format!("Xcursor.theme: {theme}\n");
    }
    text += &format!("Xcursor.size: {}\n", size.unwrap_or(24));
    Database::new_from_data(text.as_bytes())
}
