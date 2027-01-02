//! Captures that were made before: the same files and database as the C# app, so both can use a folder one after the
//! other.
//!
//! # How it is stored
//!
//! Everything is in one folder, usually `Pictures\OddSnap History`:
//!
//! - `history.db`: SQLite in WAL mode. Not JSON: only versions before the database wrote that.
//!   - `history_entries`: one row per capture, with its full path as the key. `kind` is 0 picture, 1 GIF, 2 sticker,
//!     3 video. The capture itself is a file, here or wherever the user saves them.
//!   - `ocr_entries`, `color_entries`, `code_entries`: texts, colors and codes, the last 200 of each.
//!   - `captured_at_ticks` is not ticks but `DateTime.ToBinary()`, see [`Moment`]. Lists are read newest first by it.
//!   - `image_search_records`, `image_search_fts` (FTS5) and `image_search_meta`: the text in pictures, see
//!     [`SearchIndex`]. `schemaVersion` is 4; older ones are changed to it.
//! - `yyyy-MM\oddsnap_yyyyMMdd_HHmmss_fff.png` and `stickers\yyyy-MM\oddsnap_sticker_….png`: captures that are only in
//!   history. These are deleted with their entry; files in other folders belong to the user.
//! - `cache\thumbs\<key>-<size>-<date>.png` and `cache\video-thumbs\<key>.jpg`: the key is the SHA-1 of the full path.
//! - `history.db.damaged`: an empty file that asks for a repair at the next start. The repair writes
//!   `history.db.repaired` and puts it in place. What could not be read completely is kept as `history.damaged.db`.
//!   There is no other backup.
//! - `index.json`, `ocr_index.json`, `color_index.json`, `code_index.json`: lists of the first versions. They are
//!   imported once and then renamed to `….migrated`, as is the database of a folder that was moved here.
//!
//! The drawings of captures are in another folder, as `<SHA-256 of the capture>.drawing` and `.sticker`. Here they are
//! only deleted, together with their capture.
//!
//! Columns this version does not know keep what is in them: rows are changed, not written again.
//!
//! # What the app has to do
//!
//! Nothing here starts threads or timers. After a change, call [`History::flush`] a moment later (C# waits 250 ms) and
//! [`History::clean_up`] in the background. Dropping [`History`] does both.

pub mod drawings;
mod entry;
mod files;
mod history;
mod matching;
mod migrate;
mod moment;
mod paths;
mod repair;
mod search;
mod store;
#[cfg(test)]
mod tests;

pub use entry::{kind_for_path, Entry, Kind, Note, NoteKind};
pub use history::{delete_recording, History, Host, Places, Recycle, Retention};
pub use matching::{normalize, score};
pub use moment::{Clock, Moment, Now};
pub use paths::{key as path_key, stable_key};
pub use search::{ReadState, Record, SearchIndex, Sources};

#[derive(Debug)]
pub enum Error {
    Database(rusqlite::Error),
    File(std::io::Error),
}

impl Error {
    /// Whether the database itself is broken, and not just busy or missing something.
    pub fn is_damage(&self) -> bool {
        matches!(self, Self::Database(error) if repair::is_damage(error))
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Database(error) => error.fmt(f),
            Self::File(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::File(error)
    }
}

pub(crate) type Log = Box<dyn Fn(&str) + Send + Sync>;

/// A panic elsewhere must not take history with it.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
