//! Plays sounds one after the other on a thread of its own, which starts with the first one.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const MOST_WAITING: usize = 8;

/// Plays one sound, and returns early when enough of it was heard and the question it gets is answered with yes.
type Play<T> = Box<dyn FnMut(T, &dyn Fn() -> bool) + Send>;

pub struct Queue<T>(Arc<Shared<T>>);

struct Shared<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

struct State<T> {
    /// With each, whether it is played to its end while others wait.
    waiting: VecDeque<(T, bool)>,
    closed: bool,
    /// Until the thread starts and takes it.
    play: Option<Play<T>>,
    runs: bool,
}

impl<T> Shared<T> {
    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Send + 'static> Queue<T> {
    pub fn new(play: impl FnMut(T, &dyn Fn() -> bool) + Send + 'static) -> Self {
        let state = State { waiting: VecDeque::new(), closed: false, play: Some(Box::new(play)), runs: false };
        Self(Arc::new(Shared { state: Mutex::new(state), changed: Condvar::new() }))
    }

    /// What waits does not cut a sound short that goes `to_the_end`. Closing does. Too many are forgotten.
    pub fn add(&self, sound: T, to_the_end: bool) {
        let mut state = self.0.state();
        if state.closed || state.waiting.len() >= MOST_WAITING {
            return;
        }
        if let Some(play) = state.play.take() {
            let shared = self.0.clone();
            state.runs = std::thread::Builder::new().name("OddSnapSoundPlayback".into()).spawn(move || shared.play_all(play)).is_ok();
        }
        if state.runs {
            state.waiting.push_back((sound, to_the_end));
            self.0.changed.notify_all();
        }
    }

    /// Stops what is playing and forgets what waits. Says whether that was done in time.
    pub fn close(&self, patience: Duration) -> bool {
        let mut state = self.0.state();
        state.closed = true;
        state.waiting.clear();
        self.0.changed.notify_all();
        let (state, _) = self.0.changed.wait_timeout_while(state, patience, |state| state.runs).unwrap_or_else(PoisonError::into_inner);
        !state.runs
    }
}

impl<T> Shared<T> {
    fn play_all(&self, mut play: Play<T>) {
        loop {
            let state = self.state();
            let mut state = self.changed.wait_while(state, |s| !s.closed && s.waiting.is_empty()).unwrap_or_else(PoisonError::into_inner);
            let next = if state.closed { None } else { state.waiting.pop_front() };
            let Some((sound, to_the_end)) = next else {
                state.runs = false;
                self.changed.notify_all();
                return;
            };
            drop(state);
            play(sound, &|| {
                let state = self.state();
                state.closed || !to_the_end && !state.waiting.is_empty()
            });
        }
    }
}

impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.closed = true;
        state.waiting.clear();
        self.0.changed.notify_all();
    }
}
