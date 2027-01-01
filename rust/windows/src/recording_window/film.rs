//! Reads a recording for its window, on threads of its own, and saves it. None of it needs the window: what is read goes
//! out as [`News`].
//!
//! Only what holds `gate` may have the recording open. Before the file is replaced everything else has to let go of it, or
//! Windows does not allow it. If saving fails they go on by themselves.

use crate::files;
use oddsnap_desktop::speaker::{Sound, Speaker};
use oddsnap_desktop::SystemFonts;
use oddsnap_core::image::Image;
use oddsnap_editor::recording::{picture_count, pictures_per_second, strip_wants, Film, STRIP_WIDTH};
use oddsnap_extras::captions::{download, folder};
use oddsnap_extras::Whisper;
use oddsnap_pictures::{open, scale};
use oddsnap_recording::captions::{Caption, LettersOf};
use oddsnap_recording::export::{edited_name, save, Plan, RecordingInfo};
use oddsnap_recording::player::{read_one, Frame, Player};
use oddsnap_recording::speech::{write_captions, Model};
use oddsnap_recording::{sound, trim, Error, Result, Size};
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::{Stop, Translate};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, RwLock, RwLockWriteGuard};
use std::time::Duration;

/// How often to look for new small pictures while they are made.
const LOOK_AGAIN: Duration = Duration::from_millis(120);
const SMALL_WIDTH: i32 = 960;
/// For what only waits for a wish.
const LONG: Duration = Duration::from_secs(3600);

/// What was read or done. It comes from other threads.
pub enum News {
    Small(u64, Image),
    Sharp(u64, Frame),
    Strip(usize, Image),
    CannotShow,
    /// The first one is whether the model is downloaded, and the second goes to 1.
    CaptionsProgress(bool, f64),
    CaptionsWritten(Vec<Caption>),
    /// Why, in the language of the user.
    CaptionsFailed(String),
    Saving(f64),
    /// The file it went to.
    Saved(Result<PathBuf>),
}

/// The newest wish of a window. Older ones are forgotten.
struct Newest<T>(Mutex<Wish<T>>, Condvar);

struct Wish<T> {
    newest: Option<T>,
    /// Nobody wishes anything anymore.
    is_over: bool,
}

impl<T> Newest<T> {
    fn new() -> Self {
        Self(Mutex::new(Wish { newest: None, is_over: false }), Condvar::new())
    }

    fn set(&self, wish: Option<T>) {
        self.0.lock().unwrap().newest = wish;
        self.1.notify_all();
    }

    fn put_back(&self, wish: T) {
        self.0.lock().unwrap().newest.get_or_insert(wish);
    }

    fn end(&self) {
        *self.0.lock().unwrap() = Wish { newest: None, is_over: true };
        self.1.notify_all();
    }

    /// Waits for one, but not longer than this.
    fn take(&self, longest: Duration) -> Option<T> {
        let wish = self.0.lock().unwrap();
        self.1.wait_timeout_while(wish, longest, |wish| wish.newest.is_none() && !wish.is_over).unwrap().0.newest.take()
    }
}

/// What captions are made with.
pub struct Ears {
    pub model: Model,
    /// The folder of the settings.
    pub data: PathBuf,
    /// The folder of the program, which has the library.
    pub program: PathBuf,
    pub translate: Arc<Translate>,
}

/// Everything about a recording that several threads need.
pub struct Reading {
    pub ffmpeg: PathBuf,
    path: PathBuf,
    pub info: RecordingInfo,
    /// For the small pictures and the sound. It is deleted when the last one lets go of this.
    folder: PathBuf,
    news: Box<dyn Fn(News) + Send + Sync>,
    gate: RwLock<()>,
    /// Those that read have to stop: for a moment, or because the window is closed.
    stop: AtomicBool,
    closed: AtomicBool,
    download: Stop,
    small: Newest<(u64, Duration)>,
    sharp: Newest<(u64, Duration, Size)>,
    /// All small pictures are there that will ever be.
    has_pictures: AtomicBool,
    has_sound: AtomicBool,
}

impl Drop for Reading {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Reading {
    pub fn new(ffmpeg: &Path, path: &Path, info: RecordingInfo, news: impl Fn(News) + Send + Sync + 'static) -> std::io::Result<Arc<Self>> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let folder = std::env::temp_dir().join(format!("oddsnap_edit_{}_{}", std::process::id(), NEXT.fetch_add(1, SeqCst)));
        // Another program had the same number once, and could not clean up.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder)?;
        Ok(Arc::new(Self {
            ffmpeg: ffmpeg.to_owned(),
            path: path.to_owned(),
            info,
            folder,
            news: Box::new(news),
            gate: RwLock::new(()),
            stop: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            download: Stop::default(),
            small: Newest::new(),
            sharp: Newest::new(),
            has_pictures: AtomicBool::new(false),
            has_sound: AtomicBool::new(false),
        }))
    }

    /// Starts to read. Every job wants a thread of its own, which ends soon after `close`.
    pub fn jobs(self: &Arc<Self>) -> Vec<Box<dyn FnOnce() + Send>> {
        let job = |act: fn(&Self)| {
            let me = self.clone();
            Box::new(move || act(&me)) as Box<dyn FnOnce() + Send>
        };
        let mut jobs = vec![job(Self::make_pictures), job(Self::show_small), job(Self::show_sharp)];
        if self.info.has_sound {
            jobs.push(job(Self::make_sound));
        }
        jobs
    }

    /// The window is gone. A save that is not done yet keeps the recording as it is.
    pub fn close(&self) {
        self.closed.store(true, SeqCst);
        self.stop.store(true, SeqCst);
        self.download.cancel();
        self.small.end();
        self.sharp.end();
    }

    #[cfg(test)]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(SeqCst)
    }

    /// Does something that has the recording open. When it was stopped for a save that failed, it starts again. None when
    /// the window is closed.
    fn read<T>(&self, mut job: impl FnMut(&AtomicBool) -> Result<T>) -> Option<Result<T>> {
        loop {
            let gate = self.gate.read().unwrap();
            if self.is_closed() {
                return None;
            }
            let result = job(&self.stop);
            drop(gate);
            match result {
                Err(Error::Cancelled) if self.is_closed() => return None,
                // Until the one that waits has it.
                Err(Error::Cancelled) => std::thread::sleep(Duration::from_millis(5)),
                result => return Some(result),
            }
        }
    }

    /// Waits until nothing reads the recording anymore.
    pub fn let_go(&self) -> RwLockWriteGuard<'_, ()> {
        self.stop.store(true, SeqCst);
        let gate = self.gate.write().unwrap();
        self.stop.store(false, SeqCst);
        // It may have been closed just now.
        if self.is_closed() {
            self.stop.store(true, SeqCst);
        }
        gate
    }

    // The pictures

    fn make_pictures(&self) {
        let per_second = pictures_per_second(self.info.duration);
        // Without them, `show_small` finds nothing and says so.
        self.read(|stop| trim::make_pictures(&self.ffmpeg, &self.path, &self.folder, per_second, SMALL_WIDTH, stop));
        self.has_pictures.store(true, SeqCst);
    }

    fn picture(&self, index: usize) -> PathBuf {
        self.folder.join(format!("{:05}.jpg", index + 1))
    }

    fn show_small(&self) {
        let (per_second, expected) = (pictures_per_second(self.info.duration), picture_count(self.info.duration));
        let (mut written, mut ready) = (0, 0);
        let mut was_told = false;
        while !self.is_closed() {
            let is_done = self.has_pictures.load(SeqCst);
            while self.picture(written).exists() {
                written += 1;
            }
            // The newest one may still be incomplete.
            let now_ready = if is_done { written } else { written.saturating_sub(1) };
            for index in ready..now_ready {
                if !strip_wants(index, expected) || self.is_closed() {
                    continue;
                }
                if let Ok(picture) = open::file(&self.picture(index)) {
                    let height = (picture.height * STRIP_WIDTH / picture.width.max(1)).max(1);
                    (self.news)(News::Strip(index, scale::resized(&picture, STRIP_WIDTH, height)));
                }
            }
            ready = ready.max(now_ready);
            if is_done && ready == 0 && !std::mem::replace(&mut was_told, true) {
                (self.news)(News::CannotShow);
            }
            let Some((number, time)) = self.small.take(if is_done { LONG } else { LOOK_AGAIN }) else { continue };
            if ready == 0 {
                // It waits for the first one, unless there is a newer wish.
                if !is_done {
                    self.small.put_back((number, time));
                    std::thread::sleep(Duration::from_millis(20));
                }
                continue;
            }
            let index = ((time.as_secs_f64() * per_second) as usize).min(ready - 1);
            if let Ok(picture) = open::file(&self.picture(index)) {
                (self.news)(News::Small(number, picture));
            }
        }
    }

    fn show_sharp(&self) {
        while !self.is_closed() {
            let Some((number, time, size)) = self.sharp.take(LONG) else { continue };
            let frame = self.read(|_| Ok(read_one(&self.ffmpeg, &self.path, time, size)));
            if let Some(Ok(Some(frame))) = frame {
                (self.news)(News::Sharp(number, frame));
            }
        }
    }

    // The sound

    fn sound_file(&self) -> PathBuf {
        self.folder.join("sound.wav")
    }

    /// Until it is there, playing is silent.
    fn make_sound(&self) {
        let made = self.read(|stop| sound::make_preview(&self.ffmpeg, &self.path, &self.sound_file(), stop));
        self.has_sound.store(matches!(made, Some(Ok(()))), SeqCst);
    }

    /// Gets the model if it is missing, and listens. Takes long.
    pub fn write_captions(&self, ears: &Ears) {
        let result = self.listen(ears);
        if self.is_closed() {
            return;
        }
        (self.news)(match result {
            Ok(captions) => News::CaptionsWritten(captions),
            Err(why) => News::CaptionsFailed((ears.translate)(&why)),
        });
    }

    fn listen(&self, ears: &Ears) -> std::result::Result<Vec<Caption>, String> {
        let models = folder(&ears.data);
        if !ears.model.is_ready(&models) {
            (self.news)(News::CaptionsProgress(true, 0.0));
            let mut told = steps(|done| (self.news)(News::CaptionsProgress(true, done)));
            download(&Internet, &*ears.translate, ears.model, &ears.data, &mut told, &self.download).map_err(|why| why.to_string())?;
        }
        (self.news)(News::CaptionsProgress(false, 0.0));
        let library = Whisper::find(&ears.program).ok_or("whisper.dll is missing.")?;
        let mut whisper = Whisper::load(&library).map_err(|why| why.to_string())?;
        let model = ears.model.path(&models);
        let written = self.read(|stop| {
            let mut told = steps(|done| (self.news)(News::CaptionsProgress(false, done)));
            write_captions(&self.ffmpeg, &self.path, &model, &mut whisper, &mut told, stop)
        });
        written.unwrap_or(Err(Error::Cancelled)).map_err(|why| why.to_string())
    }

    // Saving

    /// Takes long. Says how it went in any case. `ffmpeg` can be a better one than when the window was opened.
    pub fn save(&self, ffmpeg: &Path, plan: &Plan, as_new: bool) {
        let output = if as_new { edited_name(&self.path) } else { self.path.clone() };
        let gate = (!as_new).then(|| self.let_go());
        let mut fonts = SystemFonts::default();
        let mut told = steps(|done| (self.news)(News::Saving(done)));
        let result = save(ffmpeg, &self.path, &output, plan, &mut LettersOf(&mut fonts), &mut told, &self.closed);
        if result.is_ok() {
            // Nothing reads the old one again.
            self.close();
        }
        drop(gate);
        (self.news)(News::Saved(result.map(|()| output)));
    }
}

/// Only tells when it is another percent, because each one draws the window again.
fn steps(mut tell: impl FnMut(f64)) -> impl FnMut(f64) {
    let mut last = 0;
    move |done| {
        let now = (done.clamp(0.0, 1.0) * 100.0) as i32;
        if std::mem::replace(&mut last, now) != now {
            tell(f64::from(now) / 100.0);
        }
    }
}

/// The pictures and the sound for the window.
pub struct Playing {
    player: Player,
    sound: Option<Sound>,
    /// No speakers, for example. The picture still plays.
    is_silent: bool,
    reading: Arc<Reading>,
}

impl Playing {
    pub fn new(reading: Arc<Reading>) -> Self {
        let player = Player::new(&reading.ffmpeg, &reading.path, reading.info.fps);
        Self { player, sound: None, is_silent: cfg!(test) || files::is_silent(), reading }
    }
}

impl Film for Playing {
    fn play(&mut self, from: Duration, speed: f64, size: Size) {
        self.player.play(from, speed, size);
    }

    fn read_until(&self) -> Duration {
        self.player.read_until()
    }

    fn ended_at(&self) -> Option<Duration> {
        self.player.ended_at()
    }

    fn take(&mut self, time: Duration) -> Option<Frame> {
        self.player.take(time)
    }

    fn give_back(&mut self, frame: Frame) {
        self.player.give_back(frame);
    }

    fn stop(&mut self) {
        self.player.stop();
    }

    fn follow_sound(&mut self, time: Duration, plays: bool) {
        if self.is_silent || !self.reading.has_sound.load(SeqCst) {
            return;
        }
        if self.sound.is_none() && plays {
            self.sound = Sound::open(&self.reading.sound_file(), Speaker::open);
            self.is_silent = self.sound.is_none();
        }
        if self.sound.as_mut().is_some_and(|sound| !sound.follow(time, plays)) {
            (self.sound, self.is_silent) = (None, true);
        }
    }

    fn stop_sound(&mut self) {
        if let Some(sound) = &mut self.sound {
            sound.stop();
        }
    }

    fn look(&mut self, number: u64, time: Duration) {
        self.reading.small.set(Some((number, time)));
    }

    fn sharpen(&mut self, number: u64, time: Duration, size: Size) {
        self.reading.sharp.set(Some((number, time, size)));
    }

    fn stop_sharpening(&mut self) {
        self.reading.sharp.set(None);
    }
}
