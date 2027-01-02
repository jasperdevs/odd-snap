//! Taking turns, also between packages.

use crate::{Error, Result};
use oddsnap_uploads::Stop;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Lets one in at a time. Waiting for it can be stopped.
#[derive(Default)]
pub struct Gate {
    is_taken: Mutex<bool>,
    freed: Condvar,
}

pub struct Turn<'a>(&'a Gate);

impl Gate {
    pub const fn new() -> Self {
        Self { is_taken: Mutex::new(false), freed: Condvar::new() }
    }

    pub fn enter(&self, stop: &Stop) -> Result<Turn<'_>> {
        // A stop does not wake this, so it looks for it.
        const LOOK: Duration = Duration::from_millis(50);
        let mut taken = self.is_taken.lock().unwrap_or_else(PoisonError::into_inner);
        while *taken {
            if stop.is_over() {
                return Err(Error::Stopped);
            }
            taken = self.freed.wait_timeout(taken, LOOK).unwrap_or_else(PoisonError::into_inner).0;
        }
        if stop.is_over() {
            return Err(Error::Stopped);
        }
        *taken = true;
        Ok(Turn(self))
    }

    pub fn try_enter(&self) -> Option<Turn<'_>> {
        self.enter(&Stop::default().until(Instant::now() + Duration::from_millis(1))).ok()
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.is_taken.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.0.freed.notify_one();
    }
}
