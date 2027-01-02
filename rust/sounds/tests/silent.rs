//! In a program of its own: the switch cannot be turned back, and would silence the other tests too.

use oddsnap_sounds::{be_silent, is_silent, render, Event, Pack, Result, Sound, Sounds, System};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

struct Pretend {
    played: Arc<AtomicUsize>,
    started: mpsc::SyncSender<()>,
}

impl System for Pretend {
    fn play(&self, _: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()> {
        self.played.fetch_add(1, Ordering::SeqCst);
        self.started.send(()).unwrap();
        while !enough(Duration::ZERO) {
            std::thread::yield_now();
        }
        Ok(())
    }

    fn read(&self, _: &Path, _: Duration) -> Result<Sound> {
        unreachable!()
    }
}

#[test]
fn a_silent_program_plays_nothing_anymore() {
    let (started, starts) = mpsc::sync_channel(9);
    let played = Arc::new(AtomicUsize::new(0));
    let sounds = Sounds::new(Pretend { played: played.clone(), started }, |_| {});
    sounds.play(Event::Error);
    starts.recv_timeout(Duration::from_secs(20)).unwrap();
    sounds.play(Event::Color);

    // Also stops the one that plays, which would never end by itself, and the one that waits.
    be_silent();
    assert!(is_silent());
    sounds.play(Event::Capture);
    sounds.preview(Arc::new(render(Pack::Pop, Event::Capture, 0)));
    assert!(sounds.close());
    assert_eq!(played.load(Ordering::SeqCst), 1);
}
