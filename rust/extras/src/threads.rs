//! Work on threads of its own, which all ends when the app does, and taking turns.

use crate::{lock, Error, Result};
use oddsnap_uploads::Stop;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Threads(Arc<(Mutex<Running>, Condvar)>);

#[derive(Default)]
struct Running {
    is_closed: bool,
    next: u64,
    stops: Vec<(u64, Stop)>,
}

/// Also when the work panics.
struct Ended(Threads, u64);

impl Drop for Ended {
    fn drop(&mut self) {
        let (running, changed) = &*self.0 .0;
        lock(running).stops.retain(|(id, _)| *id != self.1);
        changed.notify_all();
    }
}

impl Threads {
    /// False when the app is about to end. `stop` is canceled then.
    pub fn start(&self, stop: &Stop, work: impl FnOnce() + Send + 'static) -> bool {
        let mut running = lock(&self.0 .0);
        if running.is_closed {
            return false;
        }
        let id = running.next;
        let ended = Ended(self.clone(), id);
        let started = std::thread::Builder::new().name("extras".into()).spawn(move || {
            let _ended = ended;
            work();
        });
        // It waits for this lock when it is done already, so it can't end before it is in the list.
        if started.is_ok() {
            running.next += 1;
            running.stops.push((id, stop.clone()));
        }
        started.is_ok()
    }

    /// Nothing starts after this. False if something still runs after `longest`.
    pub fn close(&self, longest: Duration) -> bool {
        let (running, changed) = &*self.0;
        let mut running = lock(running);
        running.is_closed = true;
        let stops: Vec<Stop> = running.stops.iter().map(|(_, stop)| stop.clone()).collect();
        drop(running);
        stops.iter().for_each(Stop::cancel);
        let running = lock(&self.0 .0);
        let waited = changed.wait_timeout_while(running, longest, |running| !running.stops.is_empty());
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }
}

/// Lets one in at a time. Waiting for it can be stopped.
#[derive(Default)]
pub struct Gate {
    is_taken: Mutex<bool>,
    freed: Condvar,
}

pub struct Turn<'a>(&'a Gate);

impl Gate {
    pub fn enter(&self, stop: &Stop) -> Result<Turn<'_>> {
        // A stop does not wake this, so it looks for it.
        const LOOK: Duration = Duration::from_millis(50);
        let mut taken = lock(&self.is_taken);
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
        *lock(&self.0.is_taken) = false;
        self.0.freed.notify_one();
    }
}
