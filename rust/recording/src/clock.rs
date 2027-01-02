//! Time, and how much of it was paused.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Tests have one of their own.
pub trait Clock: Send + Sync {
    /// Since any moment before the recording.
    fn now(&self) -> Duration;
    fn sleep(&self, time: Duration);
}

pub struct SystemClock(Instant);

impl SystemClock {
    pub fn shared() -> Arc<dyn Clock> {
        Arc::new(Self(Instant::now()))
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// Paused time is left out, so a recording goes on where it stopped.
pub struct Pause {
    clock: Arc<dyn Clock>,
    /// Since when it is paused, and how long it was before that.
    state: Mutex<(Option<Duration>, Duration)>,
}

impl Pause {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock, state: Mutex::new((None, Duration::ZERO)) }
    }

    pub fn is_paused(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }

    /// All paused time so far, with the pause that is going on.
    pub fn total(&self) -> Duration {
        let (since, before) = *self.state.lock().unwrap();
        before + since.map_or(Duration::ZERO, |since| self.clock.now().saturating_sub(since))
    }

    pub fn set(&self, paused: bool) {
        let mut state = self.state.lock().unwrap();
        match (state.0, paused) {
            (None, true) => state.0 = Some(self.clock.now()),
            (Some(since), false) => *state = (None, state.1 + self.clock.now().saturating_sub(since)),
            _ => {}
        }
    }

    /// A start for `active`, for a recording that begins now. A pause before that does not count any more.
    pub fn start(&self) -> Duration {
        // Reading the clock twice during a pause can put the counter just before the second it stopped on.
        let state = self.state.lock().unwrap();
        state.0.unwrap_or_else(|| self.clock.now()).saturating_sub(state.1)
    }

    /// Recorded time since `start`.
    pub fn active(&self, start: Duration) -> Duration {
        self.start().saturating_sub(start)
    }

    /// `meanwhile` runs ten times a second during a pause.
    pub fn wait(&self, stop: &AtomicBool, meanwhile: &mut dyn FnMut()) {
        let mut waited = 0;
        while self.is_paused() && !stop.load(Ordering::Relaxed) {
            self.clock.sleep(Duration::from_millis(4));
            waited += 1;
            if waited % 25 == 0 {
                meanwhile();
            }
        }
    }

    /// Waits until this much is recorded. The system can wake a thread late, so the last bit is not slept.
    pub fn wait_until(&self, start: Duration, due: Duration, stop: &AtomicBool, meanwhile: &mut dyn FnMut()) {
        while !stop.load(Ordering::Relaxed) {
            self.wait(stop, meanwhile);
            let left = due.saturating_sub(self.active(start));
            if left.is_zero() {
                return;
            }
            self.clock.sleep(if left > Duration::from_millis(2) {
                (left - Duration::from_millis(1)).min(Duration::from_millis(20))
            } else {
                Duration::from_micros(200)
            });
        }
    }
}

/// Moves only when somebody sleeps.
#[cfg(test)]
#[derive(Default)]
pub struct TestClock(std::sync::atomic::AtomicU64);

#[cfg(test)]
impl Clock for TestClock {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.0.load(Ordering::Relaxed))
    }

    fn sleep(&self, time: Duration) {
        self.0.fetch_add(time.as_nanos() as u64, Ordering::Relaxed);
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_clock_stays_exactly_on_the_second() {
        struct Ticking(TestClock);
        impl Clock for Ticking {
            fn now(&self) -> Duration {
                let now = self.0.now();
                self.0.sleep(Duration::from_millis(1));
                now
            }
            fn sleep(&self, time: Duration) {
                self.0.sleep(time);
            }
        }
        let clock = Arc::new(Ticking(TestClock::default()));
        let pause = Pause::new(clock.clone());
        let start = pause.start();
        clock.sleep(Duration::from_millis(999));
        pause.set(true);
        clock.sleep(Duration::from_secs(2));
        assert_eq!(pause.active(start), Duration::from_secs(1));
        assert_eq!(pause.start(), start + Duration::from_secs(1));
    }

    #[test]
    fn paused_time_does_not_count() {
        let clock = Arc::new(TestClock::default());
        let pause = Pause::new(clock.clone());
        let go = |ms| clock.sleep(Duration::from_millis(ms));
        go(100);
        pause.set(true);
        go(50);
        let start = pause.start(); // paused during the warm-up: the recording has not begun
        go(10);
        assert_eq!(pause.active(start), Duration::ZERO);
        pause.set(true); // twice is once
        pause.set(false);
        go(30);
        assert_eq!(pause.active(start), Duration::from_millis(30));
        pause.set(true);
        go(500);
        assert_eq!((pause.active(start), pause.is_paused()), (Duration::from_millis(30), true));
        pause.set(false);
        go(5);
        assert_eq!(pause.active(start), Duration::from_millis(35));
        pause.wait_until(start, Duration::from_millis(60), &AtomicBool::new(false), &mut || panic!("there is no pause"));
        assert!(pause.active(start) >= Duration::from_millis(60) && pause.active(start) < Duration::from_millis(61));
    }

    #[test]
    fn a_pause_leaves_time_to_keep_up() {
        let pause = Pause::new(Arc::new(TestClock::default()));
        let (stop, mut times) = (AtomicBool::new(false), 0);
        pause.set(true);
        pause.wait(&stop, &mut || {
            times += 1;
            stop.store(times == 3, Ordering::Relaxed);
        });
        assert_eq!((times, pause.total()), (3, Duration::from_millis(300)));
    }
}
