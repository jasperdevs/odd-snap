//! Made-up captures for the tests.

use crate::dates::English;
use oddsnap_history::{Entry, Kind, Moment, Note, Now};
use oddsnap_languages::Texts;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// 30 July 2026, 18:45 on a clock that is two hours ahead of UTC.
fn now() -> Now {
    Now { utc: SystemTime::UNIX_EPOCH + Duration::from_secs(1_785_429_900), offset_minutes: 120 }
}

pub fn dates() -> English {
    English(now)
}

pub fn texts(code: &str) -> Texts {
    Texts::new(code, "en")
}

pub fn before(minutes: i64) -> Moment {
    let ticks = now().moment().utc_ticks(0) - minutes * 600_000_000;
    Moment::from_utc_ticks(ticks)
}

pub fn entry(name: &str, kind: Kind, minutes: i64) -> Entry {
    Entry {
        file_name: name.into(), path: format!("C:\\made up\\{name}"), captured_at: before(minutes), width: 640, height: 480, size: 2048, kind,
        upload_url: None, upload_provider: None, upload_error: None,
    }
}

/// Newest first, an hour apart.
pub fn entries(count: usize, kind: Kind) -> Vec<Arc<Entry>> {
    (0..count).map(|i| Arc::new(entry(&format!("{i}.png"), kind, i as i64 * 60))).collect()
}

pub fn note(text: &str, format: &str, minutes: i64) -> Note {
    Note::new(text, format, before(minutes))
}

/// Goes away with everything in it.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!("oddsnap-gallery-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
