//! Reads and saves a small recording that FFmpeg makes up, with the content of the window but without a window or sound.
//! Without FFmpeg on this PC these tests do nothing.

use super::*;
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use oddsnap_core::geometry::Rect;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Boxes;
use oddsnap_drawing::Modifiers;
use oddsnap_editor::form::Skin;
use oddsnap_editor::keys;
use oddsnap_editor::recording::Film;
use oddsnap_recording::ffmpeg::{succeeds, Finder};
use oddsnap_recording::Size;
use std::ffi::OsString;
use std::sync::mpsc::{channel, Receiver};
use std::thread::JoinHandle;

const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
const LONG: Duration = Duration::from_secs(20);

/// A folder of its own, which is deleted after.
struct Clip {
    ffmpeg: PathBuf,
    path: PathBuf,
    folder: PathBuf,
}

impl Drop for Clip {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn clip(name: &str) -> Option<Clip> {
    let ffmpeg = Finder::new(Vec::new()).find()?;
    let folder = std::env::temp_dir().join(format!("oddsnap_editor_test_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("clip.mp4");
    let input = "-hide_banner -loglevel error -y -f lavfi -i testsrc2=size=320x180:rate=30:duration=4 -f lavfi -i sine=duration=4 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest";
    let args: Vec<OsString> = input.split(' ').map(Into::into).chain([path.clone().into()]).collect();
    assert!(succeeds(&ffmpeg, &args, LONG));
    Some(Clip { ffmpeg, path, folder })
}

/// The content of the window, and what reads for it.
struct Rig {
    pane: RecordingEditor,
    reading: Arc<Reading>,
    news: Receiver<News>,
    start: Instant,
    seen: Vec<&'static str>,
    saved: Option<Result<PathBuf, Error>>,
    threads: Vec<JoinHandle<()>>,
    /// The last one, because its file can only be deleted when nothing has it open.
    clip: Clip,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.reading.close();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Rig {
    fn new(name: &str) -> Option<Self> {
        let clip = clip(name)?;
        let info = export::read(&clip.ffmpeg, &clip.path).unwrap();
        let (tell, news) = channel();
        let reading = Reading::new(&clip.ffmpeg, &clip.path, info, move |news| drop(tell.send(news))).unwrap();
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let skin = Skin { look, has_contrast: false, fonts: Rc::new(RefCell::new(Boxes)), words: Rc::new(str::to_owned), right_to_left: false };
        let film = Box::new(Playing::new(reading.clone()));
        let bytes = std::fs::metadata(&clip.path).unwrap().len();
        let setup = RecordingSetup { info, bytes, is_new: false, max_bytes: None, model_megabytes: 60, decimal: '.', screen_width: 1920, film };
        let mut pane = RecordingEditor::new(skin, setup);
        let (w, h) = pane.opening_size();
        let _ = pane.resize(w, h);
        let threads = reading.jobs().into_iter().map(std::thread::spawn).collect();
        Some(Self { clip, pane, reading, news, start: Instant::now(), seen: Vec::new(), saved: None, threads })
    }

    fn now(&self) -> u64 {
        1000 + self.start.elapsed().as_millis() as u64
    }

    /// Like the messages of a window, until something is there.
    fn run_until(&mut self, what: &str, mut is_there: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !is_there(self) {
            assert!(start.elapsed() < LONG, "no {what}, only {:?}", self.seen);
            while let Ok(news) = self.news.try_recv() {
                let pane = &mut self.pane;
                let (name, _) = match news {
                    News::Small(number, picture) => ("small", pane.small(number, picture)),
                    News::Sharp(number, frame) => ("sharp", pane.sharp(number, frame)),
                    News::Strip(index, picture) => ("strip", pane.strip_picture(index, picture)),
                    News::CannotShow => ("cannot", pane.cannot_show()),
                    News::Saving(done) => ("saving", pane.progress(done)),
                    News::Saved(result) => {
                        self.saved = Some(result);
                        ("saved", Default::default())
                    }
                    _ => ("captions", Default::default()),
                };
                self.seen.push(name);
            }
            let now = self.now();
            let _ = self.pane.tick(now);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// It came once more than before.
    fn sees_another(&mut self, what: &'static str) {
        let count = |rig: &Self| rig.seen.iter().filter(|seen| **seen == what).count();
        let before = count(self);
        self.run_until(what, |rig| count(rig) > before);
    }

    fn key(&mut self, code: u32, held: Modifiers) -> bool {
        let now = self.now();
        self.pane.key(code, held, now).want.is_some()
    }

    /// The colors in the middle of the picture.
    fn drawn(&mut self) -> Vec<u32> {
        let (w, h) = self.pane.opening_size();
        let mut pixels = vec![0; (w * h) as usize];
        self.pane.draw(&mut pixels, Rect::new(0, 0, w, h));
        pixels[(250 * w + 200) as usize..(250 * w + 800) as usize].to_vec()
    }

    fn cut_first_second(&mut self) {
        self.key(keys::RIGHT, SHIFT);
        self.key(0x49, NONE);
        assert!(self.pane.has_changes());
    }

    fn save(&mut self, as_new: bool) -> Result<PathBuf, Error> {
        assert!(self.key(keys::S, Modifiers { ctrl: true, shift: as_new, alt: false }));
        let (reading, plan) = (self.reading.clone(), self.pane.plan());
        std::thread::spawn(move || reading.save(&reading.ffmpeg, &plan, as_new));
        self.run_until("saved", |rig| rig.saved.is_some());
        self.saved.take().unwrap()
    }

    fn length(&self, path: &Path) -> f64 {
        export::read(&self.clip.ffmpeg, path).unwrap().duration.as_secs_f64()
    }
}

#[test]
fn a_recording_is_shown_and_played() {
    let Some(mut rig) = Rig::new("shown") else { return };
    rig.run_until("small, strip and sharp", |rig| ["small", "strip", "sharp"].iter().all(|what| rig.seen.contains(what)));
    let first = rig.drawn();
    assert!(first.iter().any(|pixel| *pixel != first[0]));
    rig.key(keys::RIGHT, SHIFT);
    rig.sees_another("sharp");
    let second = rig.drawn();
    assert!(second != first);
    rig.key(keys::SPACE, NONE);
    let mut last = second;
    // Several pictures come after each other.
    for _ in 0..3 {
        let start = Instant::now();
        while rig.drawn() == last {
            assert!(start.elapsed() < LONG);
            let now = rig.now();
            let _ = rig.pane.tick(now);
            std::thread::sleep(Duration::from_millis(5));
        }
        last = rig.drawn();
    }
    // When the last one lets go of it, nothing is left.
    let folder = rig.reading.folder().to_owned();
    assert!(folder.exists());
    let clip = rig.clip.path.clone();
    drop(rig);
    assert!(!folder.exists() && !clip.exists());
}

#[test]
fn a_recording_is_replaced_while_it_is_still_read() {
    let Some(mut rig) = Rig::new("replaced") else { return };
    // At once, so everything still has it open.
    rig.cut_first_second();
    let path = rig.clip.path.clone();
    assert_eq!(rig.save(false), Ok(path.clone()));
    let length = rig.length(&path);
    assert!((2.6..3.4).contains(&length), "{length}");
    assert!(rig.reading.is_closed());
}

#[test]
fn a_copy_leaves_the_recording_as_it_is() {
    let Some(mut rig) = Rig::new("copy") else { return };
    let before = std::fs::read(&rig.clip.path).unwrap();
    rig.cut_first_second();
    let _ = rig.pane.menu_chosen("speed 4");
    let made = rig.save(true).unwrap();
    assert_eq!(made, rig.clip.folder.join("clip-edited.mp4"));
    let length = rig.length(&made);
    assert!((1.2..1.9).contains(&length), "{length}");
    assert!(rig.seen.contains(&"saving"));
    assert_eq!(std::fs::read(&rig.clip.path).unwrap(), before);
}

/// Until this is dropped, the file cannot be replaced: on Windows another program has it open, and elsewhere nothing can
/// change in its folder.
struct Locked {
    #[cfg(windows)]
    _open: std::fs::File,
    #[cfg(unix)]
    folder: PathBuf,
}

impl Locked {
    #[cfg(windows)]
    fn new(file: &Path) -> Self {
        Self { _open: std::fs::OpenOptions::new().read(true).share_mode(1).open(file).unwrap() }
    }

    #[cfg(unix)]
    fn new(file: &Path) -> Self {
        let folder = file.parent().unwrap().to_owned();
        std::fs::set_permissions(&folder, std::os::unix::fs::PermissionsExt::from_mode(0o555)).unwrap();
        Self { folder }
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.folder, std::os::unix::fs::PermissionsExt::from_mode(0o755));
    }
}

#[test]
fn a_save_that_fails_changes_nothing_and_reading_goes_on() {
    let Some(mut rig) = Rig::new("failed") else { return };
    let before = std::fs::read(&rig.clip.path).unwrap();
    rig.cut_first_second();
    let other = Locked::new(&rig.clip.path);
    let why = rig.save(false).unwrap_err();
    assert!(matches!(why, Error::Other(_)), "{why:?}");
    drop(other);
    let _ = rig.pane.failed(&why);
    assert!(rig.pane.has_changes() && !rig.pane.is_saving() && !rig.reading.is_closed());
    rig.sees_another("sharp");
    rig.run_until("strip", |rig| rig.seen.contains(&"strip"));
    assert_eq!(std::fs::read(&rig.clip.path).unwrap(), before);
    assert_eq!(rig.save(false), Ok(rig.clip.path.clone()));
}

#[test]
fn closing_while_it_is_saved_keeps_the_recording() {
    let Some(mut rig) = Rig::new("closed") else { return };
    let before = std::fs::read(&rig.clip.path).unwrap();
    rig.cut_first_second();
    let _ = rig.pane.menu_chosen("speed 0");
    let (reading, plan) = (rig.reading.clone(), rig.pane.plan());
    let saving = std::thread::spawn(move || reading.save(&reading.ffmpeg, &plan, false));
    std::thread::sleep(Duration::from_millis(100));
    rig.reading.close();
    saving.join().unwrap();
    rig.run_until("saved", |rig| rig.saved.is_some());
    assert_eq!(rig.saved, Some(Err(Error::Cancelled)));
    assert_eq!(std::fs::read(&rig.clip.path).unwrap(), before);
    assert_eq!(std::fs::read_dir(&rig.clip.folder).unwrap().count(), 1);
}

#[test]
fn what_is_no_recording_cannot_be_shown() {
    let Some(clip) = clip("broken") else { return };
    std::fs::write(&clip.path, b"nothing").unwrap();
    assert!(export::read(&clip.ffmpeg, &clip.path).is_none());
    let (tell, news) = channel();
    let info = RecordingInfo { duration: Duration::from_secs(3), size: Size::new(320, 180), fps: 30.0, has_sound: true };
    let reading = Reading::new(&clip.ffmpeg, &clip.path, info, move |news| drop(tell.send(news))).unwrap();
    let mut film = Playing::new(reading.clone());
    film.look(1, Duration::ZERO);
    let threads: Vec<_> = reading.jobs().into_iter().map(std::thread::spawn).collect();
    assert!(matches!(news.recv_timeout(LONG), Ok(News::CannotShow)));
    reading.close();
    threads.into_iter().for_each(|thread| thread.join().unwrap());
}
