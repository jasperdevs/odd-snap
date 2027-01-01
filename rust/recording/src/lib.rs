//! Recordings: taking pictures and sound, making files of them, and editing those. No windows, and nothing here calls
//! a system except the parts in `windows`. FFmpeg does the encoding.

pub mod camera;
pub mod captions;
pub mod clock;
pub mod encode;
pub mod export;
pub mod facts;
pub mod ffmpeg;
pub mod gif;
pub mod install;
pub mod layout;
pub mod matroska;
pub mod marks;
pub mod nv12;
pub mod overlay;
pub mod player;
pub mod session;
pub mod settings;
pub mod sound;
pub mod source;
pub mod speech;
pub mod timeline;
pub mod trim;
pub mod video;
#[cfg(windows)]
pub mod windows;

use std::path::{Path, PathBuf};

/// For "Saving, {0}%", from a number from 0 to 1. Never more than there is, but 0.29 * 100 is a little less than 29.
pub fn percent(done: f64) -> u32 {
    (done * 100.0 + 1e-6) as u32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

impl Size {
    pub const fn new(w: i32, h: i32) -> Self {
        Self { w, h }
    }

    pub const fn is_empty(self) -> bool {
        self.w < 1 || self.h < 1
    }

    pub fn pixels(self) -> usize {
        self.w.max(0) as usize * self.h.max(0) as usize
    }
}

/// In the order of the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Gif,
    Mp4,
    WebM,
    Mkv,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Gif, Format::Mp4, Format::WebM, Format::Mkv];

    pub fn ending(self) -> &'static str {
        match self {
            Format::Gif => "gif",
            Format::Mp4 => "mp4",
            Format::WebM => "webm",
            Format::Mkv => "mkv",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Gif => "GIF",
            Format::Mp4 => "MP4",
            Format::WebM => "WebM",
            Format::Mkv => "MKV",
        }
    }

    /// Everything that is not known is taken for an MP4.
    pub fn of(path: &Path) -> Self {
        let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
        Self::ALL.into_iter().find(|format| ending == format.ending()).unwrap_or(Format::Mp4)
    }
}

/// The text can be shown, in the language of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    TooLong,
    /// This FFmpeg cannot draw captions.
    OtherFfmpeg,
    Other(String),
}

impl Error {
    pub fn new(text: impl Into<String>) -> Self {
        Error::Other(text.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Error::Cancelled => "Cancelled.",
            Error::TooLong => "This recording is too long to fit. Cut it, or allow a larger file.",
            Error::OtherFfmpeg => "Editing recordings needs FFmpeg",
            Error::Other(text) => text,
        })
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Other(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// What a recording tells while it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    /// For the user: it goes on without a sound or the camera.
    Lost(&'static str),
    /// For the log.
    Log(&'static str, &'a str),
}

pub type Report = std::sync::Arc<dyn Fn(Event) + Send + Sync>;

/// Pixels as FFmpeg wants them: blue, green, red and one more.
fn bytes(pixels: &[u32]) -> &[u8] {
    // SAFETY: the same memory, and every byte is allowed.
    unsafe { std::slice::from_raw_parts(pixels.as_ptr().cast(), size_of_val(pixels)) }
}

fn bytes_mut(pixels: &mut [u32]) -> &mut [u8] {
    // SAFETY: as above, and every number is allowed too.
    unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast(), size_of_val(pixels)) }
}

/// A smaller copy for the preview.
fn smaller(pixels: &[u32], size: Size, longest: i32) -> oddsnap_core::image::Image {
    let image = oddsnap_core::image::Image { pixels: pixels.iter().map(|pixel| pixel | 0xFF00_0000).collect(), width: size.w, height: size.h };
    let scale = f64::from(longest) / f64::from(size.w.max(size.h));
    if scale >= 1.0 {
        return image;
    }
    let side = |side: i32| ((f64::from(side) * scale).round_ties_even() as i32).max(1);
    image.scaled(side(size.w), side(size.h), oddsnap_core::look::Color::rgb(0, 0, 0))
}

fn is_filled(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.is_file() && file.len() > 0)
}

/// The same name with something after it, in the same folder.
fn beside(path: &Path, after: &str, ending: &str) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(after);
    name.push(".");
    name.push(ending);
    path.with_file_name(name)
}

/// For files that must not meet those of another OddSnap.
fn unique() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{now:x}{:x}{:x}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// A folder for one task that is gone when the task is done.
struct Folder(PathBuf);

impl Folder {
    fn new(prefix: &str) -> Result<Self> {
        let path = std::env::temp_dir().join(format!("{prefix}{}", unique()));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn delete(path: &Path, what: &str, report: &Report) {
    let is_in_use = |done: &std::io::Result<()>| done.as_ref().is_err_and(|error| error.kind() != std::io::ErrorKind::NotFound);
    let mut done = std::fs::remove_file(path);
    // The FFmpeg of Chocolatey only starts another one, which is there for a moment after the first one ended.
    for _ in 0..20 {
        if !is_in_use(&done) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        done = std::fs::remove_file(path);
    }
    match done {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            report(Event::Log("recording.temp-cleanup", &format!("Could not delete {what}: {error}")));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_percent_is_never_one_too_low() {
        for whole in 0..=100 {
            assert_eq!(super::percent(f64::from(whole) / 100.0), whole);
        }
        assert_eq!((super::percent(0.299), super::percent(0.999)), (29, 99));
    }
}
