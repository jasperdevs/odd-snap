//! The sounds of OddSnap: making them, which one is heard when, how loud, and the user's own file. No windows, and
//! nothing here calls a system except the part in `windows`.
//!
//! The app keeps one [`Sounds`] and calls it from its window thread: nothing in it waits, except [`Sounds::close`].

pub mod own;
mod queue;
mod random;
pub mod sound;
mod sounds;
mod synth;
#[cfg(test)]
mod tests;
mod track;
pub mod wave;
#[cfg(windows)]
pub mod windows;

pub use sound::Sound;
pub use sounds::{Held, Sounds};
pub use synth::render;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A pack is one instrument that plays every event. In the order of the settings file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pack {
    #[default]
    Default,
    Soft,
    Retro,
    Shutter,
    Chime,
    Pop,
    Click,
    Arcade,
    /// The user's own file for captures, and the sounds of `Default` for everything else.
    Custom,
}

impl Pack {
    pub const ALL: [Pack; 9] = [
        Pack::Default,
        Pack::Soft,
        Pack::Retro,
        Pack::Shutter,
        Pack::Chime,
        Pack::Pop,
        Pack::Click,
        Pack::Arcade,
        Pack::Custom,
    ];

    /// From the setting "SoundPack". A number that is not known is taken for the default.
    pub fn of(setting: i64) -> Self {
        usize::try_from(setting).ok().and_then(|i| Self::ALL.get(i).copied()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A capture, and every other message that is not an error and not asked to be silent.
    Capture,
    /// A color was picked.
    Color,
    /// Text was read, or copied from the window with the text.
    Text,
    /// Looking for a code starts.
    Scan,
    /// A recording or a scrolling capture starts.
    RecordStart,
    /// A recording or a scrolling capture ends.
    RecordStop,
    UploadStart,
    UploadDone,
    /// A message about something that went wrong.
    Error,
}

impl Event {
    pub const ALL: [Event; 9] = [
        Event::Capture,
        Event::Color,
        Event::Text,
        Event::Scan,
        Event::RecordStart,
        Event::RecordStop,
        Event::UploadStart,
        Event::UploadDone,
        Event::Error,
    ];
}

/// What each system does itself.
pub trait System: Send + Sync + 'static {
    /// Plays to the end and returns then. Asks `enough` every few hundredths of a second, with how long the sound was
    /// heard so far, and stops at once when it says yes. Always called on the same thread, one sound at a time.
    fn play(&self, sound: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()>;

    /// Reads an audio file, but not much more than `longest` of it. May take a while; called on any thread.
    fn read(&self, path: &Path, longest: Duration) -> Result<Sound>;
}

static SILENT: AtomicBool = AtomicBool::new(false);

/// For tests: from now on this program cannot play anything, and what plays stops. There is no way back.
/// A hidden desktop does not hide sounds.
pub fn be_silent() {
    SILENT.store(true, Ordering::SeqCst);
}

pub fn is_silent() -> bool {
    SILENT.load(Ordering::SeqCst)
}

/// For the log. The user is only told what [`own`] has the texts for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl Error {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
