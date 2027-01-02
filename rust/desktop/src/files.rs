//! Files and folders, and the clock.

use crate::handle::Handle;
use crate::system::files as system;
use std::path::{Path, PathBuf};

/// Endings without a dot, with a name in the language of the user. No endings: every file.
pub type Types<'a> = &'a [(&'a str, &'a [&'a str])];

/// `is_new`: a capture that is no file yet. Its dialog begins in the folder that it would go to, and it is no page. When
/// Windows cannot show the dialog, it goes there.
pub fn ask_where_to_save(owner: Handle, now: Option<&Path>, is_new: bool) -> Option<PathBuf> {
    if let Some(folder) = now.filter(|_| is_new).and_then(Path::parent) {
        // Without it the dialog begins somewhere else, and that is all.
        let _ = std::fs::create_dir_all(folder);
    }
    system::ask_where_to_save(owner, now, is_new)
}

/// The system asks before another file is replaced.
pub fn ask_to_save(owner: Handle, name: &str, types: Types, ending: &str) -> Option<PathBuf> {
    system::ask_to_save(owner, name, types, ending)
}

pub fn ask_to_open(owner: Handle, title: &str, types: Types) -> Option<PathBuf> {
    system::ask_to_open(owner, title, types)
}

/// A file, a folder or a page, in the program that the user has for it.
pub fn open(what: &str) -> bool {
    system::open(what)
}

/// Its folder, with the file selected.
pub fn show_in_folder(path: &Path) {
    system::show_in_folder(path);
}

/// Into the trash. False when there is none for it, and then nothing happens to the file.
pub fn recycle(path: &Path) -> std::io::Result<bool> {
    system::recycle(path)
}

/// Into the trash, for what the user said yes to. Where there is none, Windows asks before it is gone for good. Says whether
/// it is gone; the error is the number that Windows gives.
pub fn delete_asked(path: &Path) -> Result<bool, i32> {
    system::delete_asked(path)
}

/// Another program has it open in a way that it cannot be deleted. Only Windows has that.
pub fn is_in_use(path: &Path) -> bool {
    system::is_in_use(path)
}

/// The name of the program that has the keyboard, for file names. Empty when it is not known.
pub fn process_in_front() -> String {
    system::process_in_front()
}

/// Seconds since 1970, and how many of them the clock here is ahead of London.
pub fn seconds_here(moment: std::time::SystemTime) -> (i64, i32) {
    system::seconds_here(moment)
}
