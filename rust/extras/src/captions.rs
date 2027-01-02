//! Gets the speech model that captions need. What is done with it is in `oddsnap_recording::speech`, and [`crate::Whisper`]
//! is what listens there.

use crate::{other, Error, Result};
use oddsnap_recording::speech::Model;
use oddsnap_uploads::{Client, Failure, Limits, Request, Stop, Translate};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// A connection where nothing moves for this long is broken.
pub(crate) const LONGEST_WAIT: Duration = Duration::from_secs(120);

/// `data` is the folder of the settings.
pub fn folder(data: &Path) -> PathBuf {
    data.join("captions")
}

/// Ends when it is no longer wanted.
pub(crate) struct Stopping<R>(pub R, pub Stop);

impl<R: Read> Read for Stopping<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.1.is_over() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        self.0.read(out)
    }
}

/// Waits. Keeps the model only if it is exactly the expected file. `progress` goes from 0 to 1.
pub fn download(client: &dyn Client, translate: &Translate, model: Model, data: &Path, progress: &mut dyn FnMut(f64), stop: &Stop) -> Result<()> {
    let request = Request { method: "GET", url: model.url(), headers: Vec::new(), body: Vec::new(), ask_first: false };
    let limits = Limits { gap: LONGEST_WAIT, answer: LONGEST_WAIT, stop: stop.clone() };
    let mut get = || {
        let response = client.send(&request, &limits).map_err(|failure| match failure {
            Failure::TimedOut => other("Hugging Face did not answer in time."),
            Failure::Unreachable => other("Hugging Face could not be reached."),
            Failure::File(error) => error.into(),
            Failure::Other(text) => Error::Other(text),
        })?;
        if !(200..300).contains(&response.status) {
            return Err(other(format!("Hugging Face answered with error {}.", response.status)));
        }
        let body = Stopping(response.body, stop.clone());
        model.save(&folder(data), body, progress, &AtomicBool::new(false)).map_err(|error| other(translate(&error.to_string())))
    };
    get().map_err(|error| if stop.is_over() { Error::Stopped } else { error })
}
