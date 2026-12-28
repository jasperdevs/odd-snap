//! Stickers: cutting the subject of a picture out of its background, its outline and shadow, and what is kept to change
//! it later. No windows. Everything here waits until it is done, so call it from another thread.

mod cut;
mod document;
mod download;
mod effects;
mod kept;
mod maker;
mod models;
mod online;
mod onnx;
mod picture;
pub mod programs;
pub mod python;
mod runtime;
mod scale;
mod settings;
pub mod turns;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

pub use document::{Document, Sticker};
pub use effects::with_effects;
pub use kept::{has, load, save};
pub use maker::{Made, Maker};
pub use models::Places;
pub use programs::{Programs, Ran, System};
pub use settings::{Engine, Provider, RunsOn, Settings, SECRETS};

use download::Temporary;
use oddsnap_uploads::Failure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// By the user.
    Stopped,
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self::Other(text.into())
    }

    /// `from` is who should have answered.
    pub(crate) fn no_answer(from: &str, failure: Failure) -> Self {
        Self::Other(match failure {
            Failure::TimedOut => format!("{from} did not answer in time."),
            Failure::Unreachable => format!("{from} could not be reached."),
            Failure::File(error) => error.to_string(),
            Failure::Other(text) => text,
        })
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::Stopped => "Stopped.",
            Self::Other(text) => text,
        })
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Other(error.to_string())
    }
}
