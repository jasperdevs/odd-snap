//! Files and folders from the system, the clock, and names for captures.

use oddsnap_core::file_name::{self, Facts, Time};
use oddsnap_core::image::Image;
use oddsnap_core::settings::Settings;
use oddsnap_history::Now;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

pub use oddsnap_desktop::files::*;

/// Pictures that can be opened, for `ask_to_open`.
pub const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "webp"];
pub const PICTURES_AND_GIF: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "webp", "gif"];

/// For history: the time, and how far it is ahead of UTC here.
pub fn moment() -> Now {
    let utc = SystemTime::now();
    Now { utc, offset_minutes: seconds_here(utc).1 / 60 }
}

pub fn now() -> Time {
    let now = SystemTime::now();
    let (seconds, ahead) = seconds_here(now);
    let millisecond = now.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.subsec_millis() as u16);
    Time::from_seconds(seconds + i64::from(ahead), millisecond)
}

/// A name that is still free. `after` goes at the end of it.
pub fn name_for(image: &Image, settings: &Settings, process: &str, after: &str) -> PathBuf {
    let (time, random) = (now(), file_name::random());
    let facts = Facts { time, random: &random, width: image.width, height: image.height, process };
    let name = file_name::format(&settings.file_name, &facts);
    let folder = file_name::folder(&settings.folder, settings.monthly_folders, time);
    file_name::available(&folder, &format!("{name}{after}"), settings.format.ending())
}

/// For what the user deletes. It is gone for good where there is no trash. False if it is still there.
pub fn delete(path: &Path) -> bool {
    recycle(path).is_ok_and(|is_recycled| is_recycled || std::fs::remove_file(path).is_ok())
}

static SILENT: AtomicBool = AtomicBool::new(false);

/// For tests. A hidden desktop does not hide sounds.
pub fn be_silent() {
    SILENT.store(true, Ordering::Relaxed);
    oddsnap_sounds::be_silent();
}

pub fn is_silent() -> bool {
    SILENT.load(Ordering::Relaxed)
}
