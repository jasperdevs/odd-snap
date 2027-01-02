//! A thread that gives sound to something that makes it wait, so that nobody else has to.

use crate::speaker::{Plays, PIECE, PIECES};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// Where the sound goes. All of this can take as long as it wants.
pub trait Slow {
    fn write(&mut self, part: &[u8]) -> Result<(), String>;
    /// Forgets what was not heard yet.
    fn clear(&mut self);
    /// Waits until everything was heard.
    fn drain(&mut self);
}

/// Twenty milliseconds: how late it can notice that it should be silent.
const PART: usize = PIECE / 3;

#[derive(Default)]
struct Shared {
    waiting: VecDeque<Vec<u8>>,
    /// Counts the resets. What belongs to an older one is no longer wanted.
    round: u64,
    taken: u64,
    is_broken: bool,
    is_closed: bool,
}

type Both = Arc<(Mutex<Shared>, Condvar)>;

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct SoundThread(Both);

impl SoundThread {
    /// `open` runs on the thread too. When it fails, `write` says so.
    pub fn start<S: Slow>(open: impl FnOnce() -> Result<S, String> + Send + 'static, report: impl Fn(&str) + Send + 'static) -> Self {
        let both = Both::default();
        let own = both.clone();
        std::thread::spawn(move || {
            if let Err(problem) = open().and_then(|to| run(&own, to)) {
                lock(&own.0).is_broken = true;
                report(&problem);
            }
        });
        Self(both)
    }
}

fn run(both: &Both, mut to: impl Slow) -> Result<(), String> {
    let (shared, changed) = &**both;
    let (mut round, mut is_drained) = (0, true);
    loop {
        let piece = {
            let mut now = lock(shared);
            loop {
                if now.is_closed || now.round != round {
                    break None;
                }
                if let Some(piece) = now.waiting.pop_front() {
                    break Some(piece);
                }
                if !is_drained {
                    break None;
                }
                now = changed.wait(now).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let Some(piece) = piece else {
            let now = lock(shared);
            let (is_closed, wanted) = (now.is_closed, now.round);
            drop(now);
            if is_closed || wanted != round {
                to.clear();
                (round, is_drained) = (wanted, true);
            } else {
                // Without this the last bit is never heard: a server waits for more before it starts.
                to.drain();
                is_drained = true;
            }
            if is_closed {
                return Ok(());
            }
            continue;
        };
        is_drained = false;
        for part in piece.chunks(PART) {
            to.write(part)?;
            let mut now = lock(shared);
            if now.is_closed || now.round != round {
                break;
            }
            now.taken += part.len() as u64;
        }
    }
}

impl Plays for SoundThread {
    fn has_room(&self) -> bool {
        lock(&self.0 .0).waiting.len() < PIECES
    }

    fn write(&mut self, piece: &[u8]) -> bool {
        let mut now = lock(&self.0 .0);
        if now.is_broken {
            return false;
        }
        now.waiting.push_back(piece.to_owned());
        drop(now);
        self.0 .1.notify_one();
        true
    }

    fn reset(&mut self) {
        let mut now = lock(&self.0 .0);
        now.waiting.clear();
        now.round += 1;
        now.taken = 0;
        drop(now);
        self.0 .1.notify_one();
    }

    /// What was taken, which is a little ahead of what is heard. The C# app counts in the same way. How long the way to
    /// the ear is depends on the speakers, and starting again would not make it shorter.
    fn played(&self) -> u64 {
        lock(&self.0 .0).taken
    }
}

/// Does not wait for the thread, which ends soon after.
impl Drop for SoundThread {
    fn drop(&mut self) {
        lock(&self.0 .0).is_closed = true;
        self.0 .1.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::time::Duration;

    #[derive(Debug, PartialEq)]
    enum Did {
        Wrote(u8, usize),
        Cleared,
        Drained,
        Gone,
    }

    /// Takes a part each time it may, and nothing is heard.
    struct Fake {
        did: Sender<Did>,
        may: Receiver<Result<(), String>>,
    }

    impl Slow for Fake {
        fn write(&mut self, part: &[u8]) -> Result<(), String> {
            self.may.recv().unwrap()?;
            self.did.send(Did::Wrote(part[0], part.len())).map_err(|error| error.to_string())
        }

        fn clear(&mut self) {
            let _ = self.did.send(Did::Cleared);
        }

        fn drain(&mut self) {
            let _ = self.did.send(Did::Drained);
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = self.did.send(Did::Gone);
        }
    }

    type Test = (SoundThread, Receiver<Did>, Sender<Result<(), String>>, Receiver<String>);

    fn start() -> Test {
        let (did, done) = channel();
        let (allow, may) = channel();
        let (say, said) = channel();
        let speaker = SoundThread::start(move || Ok(Fake { did, may }), move |text| say.send(text.to_owned()).unwrap());
        (speaker, done, allow, said)
    }

    fn next(done: &Receiver<Did>) -> Did {
        done.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn wait_for(is_so: impl Fn() -> bool) {
        let start = std::time::Instant::now();
        while !is_so() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::yield_now();
        }
    }

    #[test]
    fn it_takes_as_much_as_there_is_room_for_and_never_waits() {
        let (mut speaker, done, allow, _said) = start();
        assert!(speaker.write(&[1; PIECE]));
        // It has this one now, and is made to wait with it.
        wait_for(|| lock(&speaker.0 .0).waiting.is_empty());
        let mut given = 0;
        while speaker.has_room() {
            assert!(speaker.write(&[2; PART + 4]));
            given += 1;
        }
        assert_eq!((given, speaker.played()), (PIECES, 0));
        for _ in 0..2 {
            allow.send(Ok(())).unwrap();
            assert_eq!(next(&done), Did::Wrote(1, PART));
        }
        wait_for(|| speaker.played() == 2 * PART as u64);

        // The rest is forgotten.
        speaker.reset();
        assert_eq!((speaker.played(), speaker.has_room()), (0, true));
        allow.send(Ok(())).unwrap();
        assert_eq!((next(&done), next(&done)), (Did::Wrote(1, PART), Did::Cleared));
        assert_eq!(speaker.played(), 0);

        // The last one is heard to its end, once.
        assert!(speaker.write(&[3; 8]));
        allow.send(Ok(())).unwrap();
        assert_eq!((next(&done), next(&done)), (Did::Wrote(3, 8), Did::Drained));
        assert_eq!(speaker.played(), 8);
        drop(speaker);
        assert_eq!((next(&done), next(&done)), (Did::Cleared, Did::Gone));
    }

    #[test]
    fn what_goes_wrong_is_said_at_the_next_piece() {
        let (mut speaker, done, allow, said) = start();
        assert!(speaker.write(&[1; 4]));
        allow.send(Err("gone".into())).unwrap();
        assert_eq!((said.recv_timeout(Duration::from_secs(10)).unwrap().as_str(), next(&done)), ("gone", Did::Gone));
        assert!(!speaker.write(&[1; 4]));

        let mut none = SoundThread::start(|| Err::<Fake, _>("no speakers".to_owned()), |_| ());
        wait_for(|| lock(&none.0 .0).is_broken);
        assert!(!none.write(&[1; 4]));
    }
}
