//! What OddSnap uses but does not come with: FFmpeg, Python, the translators and the speech model. Installing, updating
//! and removing them, using them, and what the settings show about them. No windows.
//!
//! The app makes one [`Extras`]. That one does everything on threads of its own, so all of it can be called from the
//! thread of the windows, except where it says that something waits.

pub mod captions;
mod computer;
mod dependencies;
mod extras;
mod ffmpeg;
mod google;
mod jobs;
mod python;
mod rows;
mod scripts;
mod talk;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod threads;
mod translation;
mod translators;
mod whisper;
mod winget;
mod worker;

pub use computer::{Computer, ThisComputer};
pub use dependencies::{Installed, UpdateState};
pub use extras::{Extras, FindFfmpeg, Page, Parts, Step, ToTranslate};
pub use jobs::{failure, failure_details, Job, Jobs, Snapshot};
pub use oddsnap_stickers::programs::Kind;
pub use oddsnap_stickers::{Error, Programs, Ran, Result, System};
pub use talk::{Heard, Talk, Talks};
pub use translation::{busy_text, language_name, source_language, target_language, Engine, LANGUAGES};
pub use whisper::Whisper;
pub use winget::Progress;

use oddsnap_uploads::{Stop, Translate};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What the app is told, on any thread. It should only pass it on to its own thread.
///
/// Texts are as in the other packages: those with parts filled in are translated, the others are English and looked up
/// when they are shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The texts and buttons of the settings can be different now.
    Changed,
    Message(Message),
    /// This was just installed to be used, so it belongs in the settings.
    UseTranslator(Engine),
    OpenWeb(&'static str),
    Log(Log),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub text: String,
    pub is_error: bool,
    /// The key of the job that failed. The C# app shows its own text for those that start with "runtime:sticker-".
    pub job: Option<String>,
    /// What a button says and the page it opens.
    pub button: Option<(&'static str, &'static str)>,
}

impl Message {
    fn new(title: &str, text: &str) -> Self {
        Self { title: title.to_owned(), text: text.to_owned(), ..Self::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    pub is_error: bool,
    pub about: &'static str,
    pub text: String,
}

type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// What everything here works with.
struct Here {
    programs: Arc<dyn Talks>,
    computer: Arc<dyn Computer>,
    translate: Arc<Translate>,
    /// Where programs keep what is only needed for a while. winget downloads to it.
    temporary: PathBuf,
    tell: Tell,
}

impl Here {
    fn run(&self, program: &std::path::Path, arguments: &[&str], stop: &Stop) -> Result<Ran> {
        self.programs.run(program, arguments, &[], stop)
    }

    fn say(&self, key: &str) -> String {
        (self.translate)(key)
    }

    fn fill(&self, key: &str, part: &str) -> String {
        self.say(key).replace("{0}", part)
    }

    fn warn(&self, about: &'static str, text: impl Into<String>) {
        (self.tell)(Event::Log(Log { is_error: false, about, text: text.into() }));
    }
}

fn other(text: impl Into<String>) -> Error {
    Error::Other(text.into())
}

/// What a program said was wrong, or the usual text.
fn failed(ran: &Ran, usual: &str) -> String {
    [&ran.errors, &ran.output].into_iter().map(|text| text.trim()).find(|text| !text.is_empty()).unwrap_or(usual).to_owned()
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}
