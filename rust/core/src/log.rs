//! What went wrong, in a file per day. It has no pictures, no text from the screen and no keys.

use crate::file_name::Time;
use regex_lite::Regex;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

const MOST_FILES: usize = 30;
const LARGEST: u64 = 5 * 1024 * 1024;

pub struct Log {
    folder: PathBuf,
    now: fn() -> Time,
    /// Whether old files were deleted since the start.
    state: Mutex<bool>,
    is_off: AtomicBool,
}

impl Log {
    pub fn new(folder: PathBuf, now: fn() -> Time) -> Self {
        Self { folder, now, state: Mutex::default(), is_off: AtomicBool::new(false) }
    }

    /// The user can say that nothing is kept.
    pub fn turn(&self, on: bool) {
        self.is_off.store(!on, Ordering::Relaxed);
    }

    pub fn error(&self, what: &str) {
        self.write("ERROR", what);
    }

    pub fn warning(&self, what: &str) {
        self.write("WARN", what);
    }

    /// Nobody is told when it cannot be written: that would be about nothing the user did.
    fn write(&self, level: &str, what: &str) {
        if self.is_off.load(Ordering::Relaxed) {
            return;
        }
        let mut cleaned = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let t = (self.now)();
        let path = self.folder.join(format!("oddsnap-{:04}{:02}{:02}.log", t.year, t.month, t.day));
        let line = format!(
            "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}] [{level}] {}\r\n",
            t.year, t.month, t.day, t.hour, t.minute, t.second, t.millisecond, without_secrets(what)
        );
        let _ = fs::create_dir_all(&self.folder);
        if fs::metadata(&path).is_ok_and(|file| file.len() > LARGEST) {
            let _ = keep_the_end(&path);
        }
        let _ = fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut file| file.write_all(line.as_bytes()));
        if !std::mem::replace(&mut *cleaned, true) {
            delete_old(&self.folder);
        }
    }
}

fn keep_the_end(path: &Path) -> std::io::Result<()> {
    let text = fs::read(path)?;
    let half = text.len() / 2;
    let start = text[half..].iter().position(|b| *b == b'\n').map_or(half, |i| half + i + 1);
    fs::write(path, &text[start..])
}

fn delete_old(folder: &Path) {
    let Ok(files) = fs::read_dir(folder) else { return };
    let mut files: Vec<PathBuf> = files.flatten().map(|file| file.path()).collect();
    files.retain(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with("oddsnap-") && name.ends_with(".log")
    });
    files.sort();
    for old in files.iter().rev().skip(MOST_FILES) {
        let _ = fs::remove_file(old);
    }
}

/// Answers of services can have keys in them.
pub fn without_secrets(text: &str) -> String {
    const NAMES: &str = r"api[-_ ]?key|access[-_ ]?token|token|password|secret|authorization|x-api-key";
    let replace = |text: String, pattern: &str, with: &str| {
        Regex::new(pattern).expect("a pattern of our own").replace_all(&text, with).into_owned()
    };
    let text = replace(text.to_owned(), r"(?i)\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]+", "$1 [redacted]");
    let text = replace(text, &format!(r#"(?i)("[^"]*(?:{NAMES}|key)[^"]*"\s*:\s*")[^"]*""#), "$1[redacted]\"");
    let text = replace(text, &format!(r"(?i)\b({NAMES}|key|sig(?:nature)?|x-amz-signature|x-amz-credential)=[^&\s;,]+"), "$1=[redacted]");
    replace(text, &format!(r"(?i)\b({NAMES})\s*:\s*[^\r\n;,]+"), "$1: [redacted]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_stay_out() {
        for (text, clean) in [
            ("GET https://x.test/a?key=abc123&size=4", "GET https://x.test/a?key=[redacted]&size=4"),
            ("Authorization: Bearer abc.def", "Authorization: [redacted]"),
            ("sent Bearer abc.def==, failed", "sent Bearer [redacted], failed"),
            (r#"{"accessToken" : "abc", "size": "4"}"#, r#"{"accessToken" : "[redacted]", "size": "4"}"#),
            ("The disk is full", "The disk is full"),
        ] {
            assert_eq!(without_secrets(text), clean);
        }
    }

    #[test]
    fn one_file_a_day_and_not_too_many() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-log-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for day in 1..=31 {
            fs::write(folder.join(format!("oddsnap-202501{day:02}.log")), "old").unwrap();
        }
        fs::write(folder.join("other.txt"), "stays").unwrap();
        let now = || Time { year: 2026, month: 2, day: 3, hour: 4, minute: 5, second: 6, millisecond: 7 };
        let log = Log::new(folder.clone(), now);
        log.error("save: one");
        log.warning("save: two");
        let text = fs::read_to_string(folder.join("oddsnap-20260203.log")).unwrap();
        assert_eq!(text, "[2026-02-03 04:05:06.007] [ERROR] save: one\r\n[2026-02-03 04:05:06.007] [WARN] save: two\r\n");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), MOST_FILES + 1);
        fs::remove_dir_all(folder).unwrap();
    }
}
