//! Files and folders from the system, the clock, and names for captures.

use oddsnap_core::file_name::{self, Facts, Time};
use oddsnap_core::image::Image;
use oddsnap_core::settings::Settings;
use oddsnap_history::Now;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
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
    file_name::available_beside(&folder, &format!("{name}{after}"), settings.format.ending(), &|path| reserved().iter().any(|other| other == path))
}

/// Names of files that are not written yet.
static RESERVED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn reserved() -> MutexGuard<'static, Vec<PathBuf>> {
    RESERVED.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Nothing else gets this name from `name_for` as long as this is there.
pub struct Reserved(PathBuf);

impl Reserved {
    pub fn new(path: &Path) -> Self {
        reserved().push(path.to_owned());
        Self(path.to_owned())
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        let mut all = reserved();
        if let Some(i) = all.iter().position(|path| *path == self.0) {
            all.swap_remove(i);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_captures_in_the_same_second_get_two_names() {
        let folder = std::env::temp_dir().join(format!("oddsnap-names-{}", std::process::id()));
        let settings = Settings::read(Path::new("no such file"), &folder);
        let settings = Settings { file_name: "same".into(), folder: folder.clone(), monthly_folders: false, ..settings };
        let image = Image { pixels: vec![0], width: 1, height: 1 };
        let first = name_for(&image, &settings, "", "");
        let reserved = Reserved::new(&first);
        let second = name_for(&image, &settings, "", "");
        assert_eq!([&first, &second], [&folder.join("same.png"), &folder.join("same (2).png")]);
        drop(reserved);
        assert_eq!(name_for(&image, &settings, "", ""), first);
    }
}
