//! Records GIFs. The pictures are made while it records, on several threads, so the GIF is nearly done when it stops.

mod colors;
pub mod cut;
pub mod film;
mod many;
mod packed;
mod picture;

use crate::clock::{Clock, Pause};
use crate::source::OpenFrames;
use crate::{delete, trim, unique, Error, Event, Report, Result, Size};
use many::{Many, Places};
use oddsnap_core::image::Image;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

/// They are huge long before that.
pub const LONGEST: Duration = Duration::from_secs(60 * 60);
const FOLDER: &str = "oddsnap_gif_";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// For how long the recording waits when the pictures are not made fast enough. After that it loses one.
const PATIENCE: Duration = Duration::from_millis(100);
const END: u8 = 0x3B;

#[derive(Clone, Debug)]
pub struct GifOptions {
    pub size: Size,
    /// From 5 to 30.
    pub fps: i32,
    pub longest: Duration,
    pub warm_up: Duration,
    /// Seconds to leave out at the start and end.
    pub trim: (f64, f64),
}

struct Shared {
    options: GifOptions,
    clock: Arc<dyn Clock>,
    pause: Pause,
    created: Duration,
    stop: AtomicBool,
    recorded: Mutex<Duration>,
    first: Mutex<Option<Image>>,
    report: Report,
}

/// The pictures in their file, without the end of it.
struct Taken {
    places: Places,
    /// How many were taken. Fewer are written when the disk is full.
    count: usize,
    /// The one that it can also start with, where the start is cut off.
    second: Option<usize>,
}

pub struct GifRecorder {
    shared: Arc<Shared>,
    folder: PathBuf,
    /// When they could not get to their place.
    keeps_folder: bool,
    capturing: Option<JoinHandle<Result<Taken>>>,
}

impl GifRecorder {
    pub fn start(mut options: GifOptions, open: OpenFrames, clock: Arc<dyn Clock>, report: Report) -> Result<Self> {
        if options.size.is_empty() {
            return Err(Error::new("There is nothing to record."));
        }
        options.fps = options.fps.clamp(5, 30);
        let folder = std::env::temp_dir().join(format!("{FOLDER}{}", unique()));
        std::fs::create_dir(&folder)?;
        let shared = Arc::new(Shared {
            pause: Pause::new(clock.clone()),
            created: clock.now(),
            stop: AtomicBool::new(false),
            recorded: Mutex::new(Duration::ZERO),
            first: Mutex::new(None),
            options,
            clock,
            report,
        });
        let mut recorder = Self { shared: shared.clone(), folder: folder.clone(), keeps_folder: false, capturing: None };
        recorder.capturing = Some(std::thread::Builder::new().name("GifCapture".into()).spawn(move || shared.capture(open, &frames(&folder)))?);
        Ok(recorder)
    }

    pub fn is_recording(&self) -> bool {
        self.capturing.as_ref().is_some_and(|thread| !thread.is_finished())
    }

    pub fn is_paused(&self) -> bool {
        self.shared.pause.is_paused()
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.pause.set(paused);
    }

    pub fn elapsed(&self) -> Duration {
        self.shared.pause.active(self.shared.created)
    }

    fn stop(&mut self) -> Option<Result<Taken>> {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.capturing.take()?.join().ok()
    }

    /// The first picture that is surely in the GIF, small. Also whether it ended early.
    pub fn finish(mut self, path: &Path) -> Result<(Option<Image>, bool)> {
        let no_frames = || Error::new("No frames captured.");
        let Taken { places: Places { all: places, failure }, count: taken, second } = self.stop().unwrap_or_else(|| Err(no_frames()))?;
        let written = places.len() - 1;
        if written == 0 {
            return Err(failure.map_or_else(no_frames, Error::from));
        }
        let options = &self.shared.options;
        let fps = playback_fps(taken as u32, *self.shared.recorded.lock().unwrap(), options.fps);
        let (mut from, mut count) = (0, written);
        let whole = Duration::from_secs_f64(written as f64 / fps);
        if let Some((_, length)) = trim::automatic(whole, options.trim.0, options.trim.1) {
            from = second.unwrap_or(0).min(written - 1);
            count = ((length.as_secs_f64() * fps).round_ties_even() as usize).clamp(1, written - from);
        }
        let frames = frames(&self.folder);
        let result = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
            set_delays(&frames, &places[from..from + count], |i| (frame_delay((from + i) as u32, f64::from(options.fps)), frame_delay(i as u32, fps)))?;
            put(&frames, path, places[from]..places[from + count], from == 0)
        });
        if let Err(error) = result {
            delete(path, "failed GIF", &self.shared.report);
            self.keeps_folder = true;
            return Err(Error::new(format!("GIF encoding failed. What was recorded is in {} for a day. {error}", self.folder.display())));
        }
        let first = self.shared.first.lock().unwrap().take();
        Ok((first, failure.is_some()))
    }

    /// Stops without a file.
    pub fn discard(self) {}
}

fn frames(folder: &Path) -> PathBuf {
    folder.join("frames.gif")
}

/// Writes how long each picture is shown where that is not what was expected while it recorded.
fn set_delays(frames: &Path, places: &[u64], delays: impl Fn(usize) -> (u16, u16)) -> std::io::Result<()> {
    let mut file = File::options().write(true).open(frames)?;
    for (i, place) in places.iter().enumerate() {
        let (expected, right) = delays(i);
        if expected != right {
            file.seek(SeekFrom::Start(place + picture::DELAY_AT as u64))?;
            file.write_all(&right.to_le_bytes())?;
        }
    }
    Ok(())
}

/// Makes a GIF of this part of the file. On a full disk the file itself goes there, if it starts with that part.
fn put(frames: &Path, path: &Path, part: std::ops::Range<u64>, is_first: bool) -> std::io::Result<()> {
    if is_first {
        let mut file = File::options().write(true).open(frames)?;
        file.set_len(part.end)?;
        file.seek(SeekFrom::End(0))?;
        file.write_all(&[END])?;
        drop(file);
        return std::fs::copy(frames, path).map(drop).or_else(|error| {
            let _ = std::fs::remove_file(path);
            std::fs::rename(frames, path).map_err(|_| error)
        });
    }
    let mut from = File::open(frames)?;
    let mut to = BufWriter::new(File::create(path)?);
    std::io::copy(&mut (&from).take(many::HEADER), &mut to)?;
    from.seek(SeekFrom::Start(part.start))?;
    std::io::copy(&mut from.take(part.end - part.start), &mut to)?;
    to.write_all(&[END])?;
    to.flush()
}

impl Drop for GifRecorder {
    fn drop(&mut self) {
        self.stop();
        if !self.keeps_folder {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}

impl Shared {
    fn capture(&self, open: OpenFrames, path: &Path) -> Result<Taken> {
        let mut frames = open()?;
        let GifOptions { size, fps, longest, warm_up, trim } = self.options;
        let mut many = Many::new(size, true, Box::new(BufWriter::with_capacity(1 << 18, File::create(path)?)))?;
        self.clock.sleep(warm_up.saturating_sub(self.clock.now().saturating_sub(self.created)));
        let start = self.pause.start();
        let (mut slot, mut second, mut lost) = (1, None, 0);
        loop {
            self.pause.wait(&self.stop, &mut || frames.keep_up());
            // Who stops at once still gets the one picture, also when the computer had no time for it until now.
            let stops = self.stop.load(Ordering::Relaxed);
            if stops && self.first.lock().unwrap().is_some() || self.pause.active(self.created) >= longest {
                break;
            }
            let buffer = many.buffer(PATIENCE);
            lost += usize::from(buffer.is_none());
            if let Some(mut pixels) = buffer {
                let time = self.pause.active(start).as_secs_f64();
                if frames.take(&mut pixels).is_ok() {
                    let starts = second.is_none() && trim.0 > 0.0 && time + 0.5 / f64::from(fps) >= trim.0;
                    let mut first = self.first.lock().unwrap();
                    if first.is_none() || starts {
                        *first = Some(crate::smaller(&pixels, size, 640));
                    }
                    drop(first);
                    if starts {
                        second = Some(many.added());
                    }
                    let delay = frame_delay(many.added() as u32, f64::from(fps));
                    if !many.add(pixels, delay, starts) {
                        // Usually a full disk. The recording stops, and what was written so far becomes the GIF.
                        break;
                    }
                } else {
                    many.give_back(pixels);
                }
            }
            if stops {
                break;
            }
            // On a fixed clock, so short delays do not add up. Missed slots are skipped.
            let elapsed = self.pause.active(start).as_secs_f64();
            slot = slot.max((elapsed * f64::from(fps)) as i64);
            let due = start + self.pause.total() + Duration::from_secs_f64(slot as f64 / f64::from(fps));
            while !self.stop.load(Ordering::Relaxed) {
                let left = due.saturating_sub(self.clock.now());
                if left.is_zero() {
                    break;
                }
                self.clock.sleep(left.min(Duration::from_millis(20)));
            }
            slot += 1;
        }
        *self.recorded.lock().unwrap() = self.pause.active(start);
        // The screen is free again while the last ones are made.
        drop(frames);
        let count = many.added();
        let places = many.finish();
        if let Some(error) = &places.failure {
            (self.report)(Event::Log("gif.frame-write", &error.to_string()));
        }
        if lost > 0 {
            (self.report)(Event::Log("gif.lost-frames", &lost.to_string()));
        }
        Ok(Taken { places, count, second })
    }
}

/// The rate pictures really arrived at. A busy computer takes fewer than it should, and playing those at the usual rate
/// would speed the recording up.
fn playback_fps(frames: u32, recorded: Duration, wanted: i32) -> f64 {
    let wanted = f64::from(wanted);
    if frames < 2 || recorded.is_zero() { wanted } else { (f64::from(frames) / recorded.as_secs_f64()).clamp(0.1, wanted) }
}

/// In hundredths of a second, which is all a GIF knows, so the rounding is spread over the pictures. Programs that show
/// GIFs take less than two for a mistake.
fn frame_delay(index: u32, fps: f64) -> u16 {
    let at = |frame: u32| (f64::from(frame) * 100.0 / fps).round_ties_even();
    ((at(index + 1) - at(index)) as u16).max(2)
}

/// Frees the space of recordings that were cut off by a crash or a power cut.
pub fn delete_abandoned() {
    delete_abandoned_in(&std::env::temp_dir());
}

fn delete_abandoned_in(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(FOLDER) && entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_ours && is_abandoned(&entry.path()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Another OddSnap, such as a portable one, may be recording right now.
fn is_abandoned(folder: &Path) -> bool {
    let changed = |path: &Path| std::fs::metadata(path).and_then(|file| file.modified()).ok();
    let Ok(files) = std::fs::read_dir(folder) else { return false };
    let newest = files.flatten().filter_map(|file| changed(&file.path())).chain(changed(folder)).max();
    newest.is_some_and(|newest| SystemTime::now().duration_since(newest).is_ok_and(|age| age > DAY))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_plays_at_the_captured_rate() {
        // Slower than asked; the first frame must not push it above that; and too little to tell.
        for (frames, seconds, expected) in [(49, 3.75, 13.067), (61, 4.0, 15.0), (1, 0.01, 15.0), (0, 0.0, 15.0)] {
            assert!((playback_fps(frames, Duration::from_secs_f64(seconds), 15) - expected).abs() < 0.005);
        }
    }

    #[test]
    fn delays_add_up_to_the_recorded_time() {
        for fps in [15.0, 13.067, 30.0] {
            let total: f64 = (0..150).map(|i| f64::from(frame_delay(i, fps))).sum();
            assert!((total - 15_000.0 / fps).abs() <= 1.0);
        }
    }

    #[test]
    fn only_pictures_of_an_old_recording_are_abandoned() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let (old, new, other) = (folder.0.join("oddsnap_gif_1"), folder.0.join("oddsnap_gif_2"), folder.0.join("other"));
        for path in [&old, &new, &other] {
            std::fs::create_dir(path).unwrap();
            std::fs::write(path.join("frames.gif"), "").unwrap();
        }
        assert!(!is_abandoned(&old));
        let long_ago = SystemTime::now() - DAY * 2;
        for path in [&old, &other] {
            std::fs::File::options().write(true).open(path.join("frames.gif")).unwrap().set_modified(long_ago).unwrap();
            set_folder_time(path, long_ago);
        }
        assert!(is_abandoned(&old));
        delete_abandoned_in(&folder.0);
        assert_eq!([&old, &new, &other].map(|path| path.exists()), [false, true, true]);
    }

    fn set_folder_time(path: &Path, time: SystemTime) {
        let mut options = std::fs::File::options();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::custom_flags(options.write(true), 0x0200_0000); // allows a folder
        #[cfg(not(windows))]
        options.read(true);
        options.open(path).unwrap().set_modified(time).unwrap();
    }
}
