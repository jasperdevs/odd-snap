//! What is heard, and when.

use crate::queue::Queue;
use crate::{is_silent, own, render, Event, Pack, Result, Sound, System};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

/// A newer sound may take over after this long: the notes of the one before were heard, and only its ring is left.
const HEARD_ENOUGH: Duration = Duration::from_millis(180);
const TAKES: usize = 5;

/// A pack and its sounds, each made when it is first heard.
struct PackSounds {
    pack: Pack,
    /// One for each event, and then the other takes of a capture.
    made: [OnceLock<Arc<Sound>>; Event::ALL.len() + TAKES - 1],
    take: AtomicU32,
}

impl PackSounds {
    fn new(pack: Pack) -> Arc<Self> {
        Arc::new(Self { pack, made: Default::default(), take: AtomicU32::new(0) })
    }

    fn place(&self, event: Event, take: usize) -> &OnceLock<Arc<Sound>> {
        &self.made[if take == 0 { event as usize } else { Event::ALL.len() + take - 1 }]
    }

    fn get(&self, event: Event, take: usize) -> Arc<Sound> {
        self.place(event, take).get_or_init(|| Arc::new(render(self.pack, event, take as u8))).clone()
    }

    /// Captures are heard most, so they take turns: like a real button, never quite the same twice in a row.
    fn next(&self, event: Event) -> Arc<Sound> {
        let take = if event == Event::Capture { self.take.fetch_add(1, Ordering::Relaxed) as usize % TAKES } else { 0 };
        self.get(event, take)
    }
}

enum Wanted {
    Of(Arc<PackSounds>, Event),
    This(Arc<Sound>),
}

type Log = Box<dyn Fn(&str) + Send + Sync>;

struct Shared {
    system: Box<dyn System>,
    log: Log,
    muted: AtomicBool,
    volume: AtomicU8,
    held: AtomicUsize,
    pack: Mutex<Arc<PackSounds>>,
    /// The user's file, and how often one was chosen: a slow file must not replace a newer one.
    own: Mutex<(Option<Arc<Sound>>, u32)>,
    looks: AtomicU32,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// Nothing at all may be heard.
    fn is_quiet(&self) -> bool {
        is_silent() || self.held.load(Ordering::SeqCst) > 0
    }

    fn pack(&self) -> Arc<PackSounds> {
        locked(&self.pack).clone()
    }

    /// The only place that plays.
    fn play(&self, wanted: Wanted, next: &dyn Fn() -> bool) {
        if self.is_quiet() {
            return;
        }
        let sound = match wanted {
            Wanted::Of(pack, event) => pack.next(event),
            Wanted::This(sound) => sound,
        };
        let sound = sound.at_volume(self.volume.load(Ordering::Relaxed));
        // Making it took a moment.
        if self.is_quiet() {
            return;
        }
        if let Err(error) = self.system.play(&sound, &|heard| self.is_quiet() || heard > HEARD_ENOUGH && next()) {
            (self.log)(&format!("Failed to play a queued OddSnap sound. {error}"));
        }
    }
}

/// All sounds of the app. Nothing in here waits for a sound or a file, except [`Sounds::close`].
pub struct Sounds {
    shared: Arc<Shared>,
    queue: Queue<Wanted>,
}

/// No sound is heard until this is dropped.
#[must_use]
pub struct Held(Arc<Shared>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.held.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Sounds {
    /// `log` gets what went wrong, from any thread.
    pub fn new(system: impl System, log: impl Fn(&str) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            system: Box::new(system),
            log: Box::new(log),
            muted: AtomicBool::new(false),
            volume: AtomicU8::new(100),
            held: AtomicUsize::new(0),
            pack: Mutex::new(PackSounds::new(Pack::Default)),
            own: Mutex::default(),
            looks: AtomicU32::new(0),
        });
        let player = shared.clone();
        Self { shared, queue: Queue::new(move |wanted, next| player.play(wanted, next)) }
    }

    /// The setting "MuteSounds". It mutes every event, but not [`Sounds::preview`].
    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    /// The setting "SoundVolume", from 0 to 100. Also for sounds that wait already.
    pub fn set_volume(&self, volume: i64) {
        self.shared.volume.store(volume.clamp(0, 100) as u8, Ordering::Relaxed);
    }

    /// The setting "SoundPack".
    pub fn set_pack(&self, pack: Pack) {
        let mut current = locked(&self.shared.pack);
        if current.pack != pack {
            *current = PackSounds::new(pack);
        }
    }

    pub fn pack(&self) -> Pack {
        locked(&self.shared.pack).pack
    }

    /// The setting "CustomCaptureSoundPath", empty for none. The file is read on another thread. Until then what was
    /// heard before stays, and the sound of the pack is heard when the file cannot be read.
    pub fn set_own_sound(&self, path: &str) {
        let mine = {
            let mut own = locked(&self.shared.own);
            own.1 = own.1.wrapping_add(1);
            if own::path(path).is_none() {
                own.0 = None;
                return;
            }
            own.1
        };
        let path = path.to_owned();
        self.aside(move |shared| {
            let sound = own::read(&*shared.system, path.as_ref());
            if let Err(error) = &sound {
                (shared.log)(&format!("Could not load the custom capture sound {path}. {error}"));
            }
            let mut own = locked(&shared.own);
            if own.1 == mine {
                own.0 = sound.ok().map(Arc::new);
            }
        });
    }

    /// Plays the sound of this event, after those that wait already.
    pub fn play(&self, event: Event) {
        if self.shared.muted.load(Ordering::Relaxed) || self.shared.is_quiet() {
            return;
        }
        let pack = self.shared.pack();
        let own = if event == Event::Capture && pack.pack == Pack::Custom { locked(&self.shared.own).0.clone() } else { None };
        match own {
            // The user's own sound is not cut short by the next one.
            Some(sound) => self.queue.add(Wanted::This(sound), true),
            None => self.queue.add(Wanted::Of(pack, event), false),
        }
    }

    /// Makes the sound of a starting recording beforehand, so that it is over in time also on a slow computer. For when
    /// the recording window opens.
    pub fn prepare_record_start(&self) {
        let pack = self.shared.pack();
        if self.shared.muted.load(Ordering::Relaxed) || self.shared.is_quiet() || pack.place(Event::RecordStart, 0).get().is_some() {
            return;
        }
        self.aside(move |_| {
            pack.get(Event::RecordStart, 0);
        });
    }

    /// For as long as desktop sound is recorded: it would hear OddSnap too. Stops what plays, and what waits is not
    /// heard later. Taken before the start sound, and dropped before the stop sound.
    pub fn hold(&self) -> Held {
        self.shared.held.fetch_add(1, Ordering::SeqCst);
        Held(self.shared.clone())
    }

    /// For the settings: gives what a capture sounds like now, on another thread, to draw it and to play it with
    /// [`Sounds::preview`]. `path` is the setting. When this is asked again before it is done, only the last one answers.
    pub fn show_capture(&self, path: &str, then: impl FnOnce(Arc<Sound>) + Send + 'static) {
        let mine = self.shared.looks.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        let (pack, path) = (self.shared.pack(), path.to_owned());
        self.aside(move |shared| {
            let file = own::path(&path).filter(|_| pack.pack == Pack::Custom);
            let sound = file.and_then(|file| {
                let sound = own::read(&*shared.system, file);
                sound.map_err(|error| (shared.log)(&format!("Could not read {path}. {error}"))).ok()
            });
            let sound = sound.map(Arc::new).unwrap_or_else(|| pack.get(Event::Capture, 0));
            if shared.looks.load(Ordering::SeqCst) == mine {
                then(sound);
            }
        });
    }

    /// For the settings. Heard also when sounds are muted.
    pub fn preview(&self, sound: Arc<Sound>) {
        if !self.shared.is_quiet() {
            self.queue.add(Wanted::This(sound), self.pack() == Pack::Custom);
        }
    }

    /// Whether a file that was just chosen can be played, told on another thread. Only then it is saved, so a bad file
    /// never silences captures. Otherwise the user is told [`own::NOT_SUPPORTED`] and [`own::TRY_ANOTHER`].
    pub fn check_file(&self, path: &str, then: impl FnOnce(Result<Arc<Sound>>) + Send + 'static) {
        let path = path.to_owned();
        self.aside(move |shared| {
            let sound = own::read(&*shared.system, path.as_ref());
            if let Err(error) = &sound {
                (shared.log)(&format!("Could not read {path}. {error}"));
            }
            then(sound.map(Arc::new));
        });
    }

    /// When the app ends. Stops what is playing, and waits at most 0.75 seconds for that. Nothing plays afterwards.
    pub fn close(&self) -> bool {
        self.queue.close(Duration::from_millis(750))
    }

    fn aside(&self, work: impl FnOnce(&Shared) + Send + 'static) {
        let shared = self.shared.clone();
        if let Err(error) = std::thread::Builder::new().name("OddSnapSound".into()).spawn(move || work(&shared)) {
            (self.shared.log)(&format!("Could not start a thread for a sound. {error}"));
        }
    }
}
