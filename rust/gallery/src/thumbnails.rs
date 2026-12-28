//! The small pictures of captures, made on threads of their own and kept as files, so the next time is quick.

use oddsnap_core::image::Image;
use oddsnap_history::{path_key, Entry, Kind};
use oddsnap_pictures::{open, scale};
use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// Sharp on a card at twice the usual size of the screen.
pub const WIDTH: i32 = 336;
/// In memory at once.
const MOST: usize = 96;
const MOST_FAILED: usize = 256;
/// An answer of ffmpeg that is smaller holds no picture.
const LEAST_BYTES: u64 = 1024;
const PATIENCE: Duration = Duration::from_secs(12);

/// What only the app can do for them.
pub trait Source: Send + Sync {
    /// Where the small picture of a capture is or belongs: `History::thumbnail`. None without the file of the capture.
    fn place(&self, entry: &Entry) -> Option<PathBuf>;
    /// Runs ffmpeg with this until it is done or the time is over. False when it failed or is not there.
    fn ffmpeg(&self, args: &[OsString], patience: Duration) -> bool;
}

/// A picture that is at most `WIDTH` wide.
pub type Small = Arc<Image>;

fn key(entry: &Entry) -> String {
    // An edited capture has another date.
    format!("{} {} {}", path_key(&entry.path), entry.size, entry.captured_at.0)
}

#[derive(Default)]
struct State {
    /// Of pictures and of videos, so that a slow video never holds up the pictures.
    waiting: [VecDeque<Arc<Entry>>; 2],
    working: HashSet<String>,
    /// The last one was used last.
    made: Vec<(String, Small)>,
    failed: VecDeque<String>,
    ends: bool,
}

type Tell = Box<dyn Fn(&Arc<Entry>) + Send + Sync>;

struct Shared {
    source: Arc<dyn Source>,
    tell: Tell,
    state: Mutex<State>,
    more: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }
}

pub struct Thumbnails(Arc<Shared>);

fn lane(entry: &Entry) -> usize {
    usize::from(entry.kind == Kind::Video)
}

impl Thumbnails {
    /// `tell` hears from another thread that the picture of a capture is there now.
    pub fn new(source: Arc<dyn Source>, tell: impl Fn(&Arc<Entry>) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared { source, tell: Box::new(tell), state: Mutex::default(), more: Condvar::new() });
        for lane in [0, 0, 1, 1] {
            let shared = shared.clone();
            std::thread::spawn(move || work(&shared, lane));
        }
        Self(shared)
    }

    pub fn get(&self, entry: &Entry) -> Option<Small> {
        let (key, mut state) = (key(entry), self.0.state());
        let at = state.made.iter().position(|(one, _)| *one == key)?;
        let found = state.made.remove(at);
        let small = found.1.clone();
        state.made.push(found);
        Some(small)
    }

    /// The most important ones first. What was asked for before and is not in here is not needed any more.
    pub fn want(&self, entries: impl IntoIterator<Item = Arc<Entry>>) {
        let mut waiting: [VecDeque<Arc<Entry>>; 2] = Default::default();
        // Choosing them can ask `get`, which needs the state too.
        let entries: Vec<_> = entries.into_iter().take(MOST).collect();
        let mut state = self.0.state();
        for entry in entries {
            let key = key(&entry);
            let is_known = state.working.contains(&key) || state.failed.contains(&key) || state.made.iter().any(|(one, _)| *one == key);
            if !is_known {
                waiting[lane(&entry)].push_back(entry);
            }
        }
        state.waiting = waiting;
        drop(state);
        self.0.more.notify_all();
    }

    /// Those that failed get another chance, for example after ffmpeg was installed.
    pub fn try_again(&self) {
        self.0.state().failed.clear();
    }

    /// When the window that shows them closes.
    pub fn trim_memory(&self) {
        let mut state = self.0.state();
        state.made.clear();
        state.waiting = Default::default();
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.0.state().ends = true;
        self.0.more.notify_all();
    }
}

fn work(shared: &Shared, lane: usize) {
    let mut state = shared.state();
    loop {
        if state.ends {
            return;
        }
        let Some(entry) = state.waiting[lane].pop_front() else {
            state = shared.more.wait(state).unwrap_or_else(|broken| broken.into_inner());
            continue;
        };
        let key = key(&entry);
        state.working.insert(key.clone());
        drop(state);
        // A broken file must not end the thread, or no other picture would come.
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(&entry, &*shared.source))).ok().flatten();
        let is_there = made.is_some();
        state = shared.state();
        state.working.remove(&key);
        match made {
            Some(small) => state.made.push((key, Arc::new(small))),
            None => state.failed.push_back(key),
        }
        if state.made.len() > MOST {
            state.made.remove(0);
        }
        if state.failed.len() > MOST_FAILED {
            state.failed.pop_front();
        }
        if is_there && !state.ends {
            drop(state);
            (shared.tell)(&entry);
            state = shared.state();
        }
    }
}

/// The one that is saved, or a new one. Slow.
pub fn make(entry: &Entry, source: &dyn Source) -> Option<Image> {
    let place = source.place(entry)?;
    if let Ok(saved) = open::file(&place) {
        return Some(saved);
    }
    std::fs::create_dir_all(place.parent()?).ok()?;
    if entry.kind == Kind::Video {
        return Path::new(&entry.path).exists().then(|| of_video(&entry.path, &place, source))?;
    }
    let image = open::file(Path::new(&entry.path)).ok()?;
    let small = if image.width > WIDTH {
        let height = (f64::from(image.height) * f64::from(WIDTH) / f64::from(image.width)).round().max(1.0) as i32;
        scale::resized(&image, WIDTH, height)
    } else {
        image
    };
    // The capture can have been edited meanwhile, and its new picture belongs in another file.
    if source.place(entry).as_ref() == Some(&place) {
        let new = with_ending(&place, "new.png");
        let written = small.png().is_some_and(|png| std::fs::write(&new, png).is_ok() && std::fs::rename(&new, &place).is_ok());
        if !written {
            let _ = std::fs::remove_file(&new);
        }
    }
    Some(small)
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    path.with_extension(ending)
}

/// The start of a recording is often black, so it looks a little later each time.
fn of_video(video: &str, place: &Path, source: &dyn Source) -> Option<Image> {
    let new = with_ending(place, "new.jpg");
    let mut found = None;
    for seconds in [Some("0.40"), Some("1.00"), Some("2.00"), None] {
        let mut args: Vec<OsString> = vec!["-y".into()];
        args.extend(seconds.into_iter().flat_map(|s| ["-ss".into(), s.into()]));
        args.extend(["-i".into(), video.into(), "-vf".into()]);
        args.push(if seconds.is_some() { "scale=480:-1" } else { "thumbnail=24,scale=480:-1" }.into());
        args.extend(["-frames:v", "1", "-q:v", "3"].map(OsString::from));
        args.push(new.clone().into());
        if !source.ffmpeg(&args, PATIENCE) || std::fs::metadata(&new).map_or(0, |file| file.len()) < LEAST_BYTES {
            continue;
        }
        found = open::file(&new).ok().filter(|image| !too_dark(image));
        if found.is_some() {
            break;
        }
    }
    let saved = found.is_some() && std::fs::rename(&new, place).is_ok();
    if !saved {
        let _ = std::fs::remove_file(&new);
    }
    found
}

/// Nearly everything in it is black.
pub fn too_dark(image: &Image) -> bool {
    let at = |step: i32, size: i32| (size * step / 12).min(size - 1);
    let dark = (0..144).filter(|n| {
        let pixel = image.pixels[(at(n / 12, image.height) * image.width + at(n % 12, image.width)) as usize];
        [0, 8, 16].iter().all(|shift| pixel >> shift & 255 <= 12)
    });
    dark.count() * 100 >= 144 * 92
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{entry, Folder};
    use std::sync::mpsc::{channel, RecvTimeoutError};

    struct Here {
        folder: PathBuf,
        /// What ffmpeg answers, one after another.
        frames: Mutex<VecDeque<Vec<u8>>>,
        asked: Mutex<Vec<String>>,
    }

    impl Here {
        fn new(folder: &Folder, frames: Vec<Vec<u8>>) -> Self {
            Self { folder: folder.0.clone(), frames: Mutex::new(frames.into()), asked: Mutex::default() }
        }
    }

    impl Source for Here {
        fn place(&self, entry: &Entry) -> Option<PathBuf> {
            let size = std::fs::metadata(&entry.path).ok()?.len();
            let ending = if entry.kind == Kind::Video { "jpg" } else { "png" };
            Some(self.folder.join("thumbs").join(format!("{}-{size}.{ending}", entry.file_name)))
        }

        fn ffmpeg(&self, args: &[OsString], _: Duration) -> bool {
            self.asked.lock().unwrap().push(args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
            let frame = self.frames.lock().unwrap().pop_front();
            frame.is_some_and(|frame| std::fs::write(args.last().unwrap(), frame).is_ok())
        }
    }

    fn picture(width: i32, height: i32, color: u32) -> Image {
        let pixels = (0..width * height).map(|i| 0xFF00_0000 | if i % 7 == 0 { color / 2 } else { color }).collect();
        Image { pixels, width, height }
    }

    fn capture(folder: &Folder, name: &str, content: &[u8], kind: Kind) -> Entry {
        let path = folder.0.join(name);
        std::fs::write(&path, content).unwrap();
        Entry { path: path.to_string_lossy().into_owned(), ..entry(name, kind, 0) }
    }

    #[test]
    fn those_that_are_wanted_can_be_chosen_by_what_is_there() {
        let folder = Folder::new();
        let one = Arc::new(capture(&folder, "a.png", &picture(40, 20, 0x4080C0).png().unwrap(), Kind::Image));
        let (tell, told) = channel();
        // On another thread, so the test ends too when this waits for itself.
        std::thread::spawn({
            let here = Here::new(&folder, vec![]);
            move || {
                let all = Thumbnails::new(Arc::new(here), move |entry| tell.send(entry.file_name.clone()).unwrap());
                all.want([one].into_iter().filter(|entry| all.get(entry).is_none()));
                std::thread::sleep(Duration::from_secs(20));
            }
        });
        assert_eq!(told.recv_timeout(Duration::from_secs(10)).as_deref(), Ok("a.png"));
    }

    #[test]
    fn a_picture_is_made_smaller_once() {
        let folder = Folder::new();
        let here = Here::new(&folder, vec![]);
        let one = capture(&folder, "a.png", &picture(1344, 800, 0x4080C0).png().unwrap(), Kind::Image);
        let small = make(&one, &here).unwrap();
        assert_eq!((small.width, small.height), (336, 200));
        let files: Vec<_> = std::fs::read_dir(folder.0.join("thumbs")).unwrap().flatten().map(|f| f.path()).collect();
        assert_eq!(files, [here.place(&one).unwrap()]);
        // From now on it is the saved one.
        std::fs::write(&files[0], picture(20, 10, 0xFF).png().unwrap()).unwrap();
        assert_eq!(make(&one, &here).unwrap().width, 20);
        let broken = capture(&folder, "b.png", b"no picture", Kind::Image);
        assert!(make(&broken, &here).is_none());
        assert!(make(&entry("gone.png", Kind::Image, 0), &here).is_none());
    }

    #[test]
    fn a_video_shows_the_first_frame_that_is_not_black() {
        let folder = Folder::new();
        let frame = |color| picture(480, 270, color).file(oddsnap_core::image::Format::Jpeg, 95).unwrap();
        let here = Here::new(&folder, vec![frame(0), b"small".to_vec(), frame(0x30A060)]);
        let one = capture(&folder, "a.mp4", b"video", Kind::Video);
        assert_eq!(make(&one, &here).unwrap().width, 480);
        let asked = here.asked.lock().unwrap();
        assert_eq!(asked.len(), 3);
        assert!(asked[2].starts_with("-y -ss 2.00 -i ") && asked[2].contains(" -vf scale=480:-1 -frames:v 1 -q:v 3 "), "{}", asked[2]);
        drop(asked);
        assert!(here.place(&one).unwrap().exists());
        // No ffmpeg: all four ways are tried and nothing stays behind.
        let other = capture(&folder, "b.mp4", b"video", Kind::Video);
        assert!(make(&other, &here).is_none() && here.asked.lock().unwrap().last().unwrap().contains("thumbnail=24"));
        assert_eq!(std::fs::read_dir(folder.0.join("thumbs")).unwrap().count(), 1);
    }

    #[test]
    fn dark_pictures() {
        assert!(too_dark(&picture(480, 270, 0x0A0A0A)) && too_dark(&picture(1, 1, 0)));
        assert!(!too_dark(&picture(480, 270, 0x204060)));
    }

    #[test]
    fn they_come_from_another_thread() {
        let folder = Folder::new();
        let file = picture(400, 300, 0x4080C0).png().unwrap();
        let all: Vec<_> = (0..100).map(|i| Arc::new(capture(&folder, &format!("{i}.png"), &file, Kind::Image))).collect();
        let broken = Arc::new(capture(&folder, "broken.png", b"-", Kind::Image));
        let (to, made) = channel();
        let to = Mutex::new(to);
        let thumbnails = Thumbnails::new(Arc::new(Here::new(&folder, vec![])), move |entry| to.lock().unwrap().send(entry.file_name.clone()).unwrap());
        thumbnails.want([broken.clone()].into_iter().chain(all[..3].iter().cloned()));
        let wait = || made.recv_timeout(Duration::from_secs(20));
        let mut names: Vec<_> = (0..3).map(|_| wait().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["0.png", "1.png", "2.png"]);
        assert_eq!(thumbnails.get(&all[1]).unwrap().width, 336);
        assert!(thumbnails.get(&all[5]).is_none());
        // Nothing is made twice.
        thumbnails.want(all[..3].iter().cloned());
        assert_eq!(made.recv_timeout(Duration::from_millis(100)), Err(RecvTimeoutError::Timeout));
        thumbnails.want(all[4..].iter().cloned());
        for _ in 4..100 {
            wait().unwrap();
        }
        // The oldest had to go.
        assert_eq!((0..3).filter(|i| thumbnails.get(&all[*i]).is_some()).count(), 0);
        thumbnails.trim_memory();
        assert!(thumbnails.get(&all[50]).is_none());
    }
}
