//! Reads the pictures of a recording as fast as they are shown. FFmpeg decodes them, because it reads every format that
//! can be recorded.

use crate::ffmpeg::{command, number, Args, Running};
use crate::Size;
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Enough to get over a hiccup, and not much memory.
const AHEAD: usize = 6;
/// More only costs time, and a window seldom shows more.
pub const WIDEST: i32 = 1920;
/// How far sound and picture may be apart before it is heard.
pub const MAX_DRIFT: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub pixels: Vec<u32>,
    pub size: Size,
    pub time: Duration,
}

/// Pictures from one place on, at one speed.
#[derive(Default)]
struct Run {
    frames: VecDeque<Frame>,
    free: Vec<Vec<u32>>,
    stopped: bool,
    ended: bool,
    read_until: Duration,
}

type Shared = Arc<(Mutex<Run>, Condvar)>;

pub struct Player {
    ffmpeg: PathBuf,
    path: PathBuf,
    fps: f64,
    run: Option<(Shared, Running)>,
}

impl Player {
    pub fn new(ffmpeg: &Path, path: &Path, fps: f64) -> Self {
        let fps = if fps.is_finite() { fps.clamp(1.0, 60.0) } else { 30.0 };
        Self { ffmpeg: ffmpeg.to_owned(), path: path.to_owned(), fps, run: None }
    }

    /// Starts to read. What was read before is forgotten.
    pub fn play(&mut self, from: Duration, speed: f64, size: Size) {
        self.stop();
        // A window that is minimized has no room for a picture.
        if size.w < 2 || size.h < 2 {
            return;
        }
        let Some((process, output)) = start(&self.ffmpeg, arguments(&self.path, from, speed, size, self.fps, false)) else { return };
        let shared: Shared = Arc::new((Mutex::new(Run { read_until: from, ..Run::default() }), Condvar::new()));
        self.run = Some((shared.clone(), process));
        let between = speed / self.fps;
        std::thread::spawn(move || {
            read(&shared, output, from, between, size);
            shared.0.lock().unwrap().ended = true;
        });
    }

    /// How far the pictures reach that were read so far. Playing on beyond that has to wait.
    pub fn read_until(&self) -> Duration {
        let Some((run, _)) = &self.run else { return Duration::MAX };
        let run = run.0.lock().unwrap();
        if run.ended { Duration::MAX } else { run.read_until }
    }

    /// Where the pictures ended, once there are no more. Before the end of the recording if it can't be read on.
    pub fn ended_at(&self) -> Option<Duration> {
        let run = self.run.as_ref()?.0 .0.lock().unwrap();
        run.ended.then_some(run.read_until)
    }

    /// The picture that belongs to a moment, when there is a newer one than before.
    pub fn take(&self, time: Duration) -> Option<Frame> {
        let (shared, _) = self.run.as_ref()?;
        let mut run = shared.0.lock().unwrap();
        let mut newest = None;
        while run.frames.front().is_some_and(|next| next.time <= time) {
            let next = run.frames.pop_front();
            if let Some(Frame { pixels, .. }) = std::mem::replace(&mut newest, next) {
                run.free.push(pixels);
            }
        }
        if newest.is_some() {
            shared.1.notify_all();
        }
        newest
    }

    /// For the next picture, so not each one needs new memory.
    pub fn give_back(&self, frame: Frame) {
        if let Some((run, _)) = &self.run {
            run.0.lock().unwrap().free.push(frame.pixels);
        }
    }

    pub fn stop(&mut self) {
        if let Some((shared, _)) = self.run.take() {
            shared.0.lock().unwrap().stopped = true;
            shared.1.notify_all();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

fn read(shared: &Shared, mut output: ChildStdout, from: Duration, between: f64, size: Size) {
    for number in 0.. {
        let mut run = shared.0.lock().unwrap();
        while !run.stopped && run.frames.len() >= AHEAD {
            run = shared.1.wait(run).unwrap();
        }
        if run.stopped {
            return;
        }
        let mut pixels = run.free.pop().unwrap_or_default();
        drop(run);
        pixels.resize(size.pixels(), 0);
        if output.read_exact(crate::bytes_mut(&mut pixels)).is_err() {
            return;
        }
        let at = |number: i32| from + Duration::from_secs_f64(between * f64::from(number));
        let mut run = shared.0.lock().unwrap();
        run.frames.push_back(Frame { pixels, size, time: at(number) });
        run.read_until = at(number + 1);
    }
}

/// One sharp picture. Slow, so not for the thread of a window.
pub fn read_one(ffmpeg: &Path, path: &Path, time: Duration, size: Size) -> Option<Frame> {
    if size.is_empty() {
        return None;
    }
    let (_process, mut output) = start(ffmpeg, arguments(path, time, 1.0, size, 0.0, true))?;
    let mut pixels = vec![0; size.pixels()];
    output.read_exact(crate::bytes_mut(&mut pixels)).ok()?;
    Some(Frame { pixels, size, time })
}

fn start(ffmpeg: &Path, args: Args) -> Option<(Running, ChildStdout)> {
    let mut command = command(ffmpeg);
    command.args(["-hide_banner", "-loglevel", "quiet", "-nostdin"]).args(args.0).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut process = Running::new(command.spawn().ok()?);
    let output = process.0.stdout.take()?;
    Some((process, output))
}

fn arguments(path: &Path, from: Duration, speed: f64, size: Size, fps: f64, only_one: bool) -> Args {
    // Much faster than normal, pictures that no other one builds on are not even decoded.
    let args = Args::new(if speed >= 4.0 { "-skip_frame noref -ss" } else { "-ss" });
    let args = args.one(number(from.as_secs_f64(), 6)).words("-i").one(path).words("-an -sn -vf");
    let scale = format!("scale={}:{}:flags=bilinear", size.w, size.h);
    // After -ss, times count from the place that was asked for. The first picture may come later than that, and fps fills
    // the gap with it, so every picture keeps its own time.
    let args = if only_one {
        args.one(scale).words("-frames:v 1")
    } else {
        args.one(format!("setpts=PTS/{},fps={}:start_time=0,{scale}", number(speed, 6), number(fps, 6)))
    };
    args.words("-f rawvideo -pix_fmt bgra pipe:1")
}

/// How large to read the pictures: as they are shown, with even sides, and never larger than they are.
pub fn fit_into(video: Size, width: f64, height: f64) -> Size {
    if video.is_empty() {
        return Size::default();
    }
    let (w, h) = (f64::from(video.w), f64::from(video.h));
    let scale = (width.min(f64::from(WIDEST)) / w).min(height / h).min(1.0);
    let even = |side: f64| ((side * scale / 2.0).round_ties_even() as i32 * 2).max(2);
    Size::new(even(w), even(h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn pictures_are_as_large_as_they_are_shown() {
        for (w, h, expected) in [(1000.0, 600.0, (1000, 562)), (5000.0, 3000.0, (1920, 1080)), (300.0, 2000.0, (300, 168))] {
            assert_eq!(fit_into(Size::new(2560, 1440), w, h), Size::new(expected.0, expected.1));
        }
    }

    #[test]
    fn the_same_words_as_in_csharp() {
        let args = |speed, one| arguments(Path::new("a.mp4"), Duration::from_millis(1500), speed, Size::new(320, 180), 29.97, one).text();
        assert_eq!(args(4.0, false), "-skip_frame noref -ss 1.5 -i a.mp4 -an -sn -vf setpts=PTS/4,fps=29.97:start_time=0,scale=320:180:flags=bilinear -f rawvideo -pix_fmt bgra pipe:1");
        assert_eq!(args(1.0, true), "-ss 1.5 -i a.mp4 -an -sn -vf scale=320:180:flags=bilinear -frames:v 1 -f rawvideo -pix_fmt bgra pipe:1");
    }

    #[test]
    fn every_picture_is_played_in_time() {
        let Some(ffmpeg) = crate::ffmpeg::tests::installed() else { return };
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let film = folder.0.join("film.mp4");
        let make = Args::new("-f lavfi -i testsrc2=size=640x360:rate=30:duration=3 -c:v libx264 -preset ultrafast -pix_fmt yuv420p").one(&film);
        crate::ffmpeg::run_quietly(&ffmpeg, &make, None, &Default::default(), |_| ()).unwrap();

        let size = Size::new(320, 180);
        let mut player = Player::new(&ffmpeg, &film, 30.0);
        player.play(Duration::from_secs(1), 1.0, size);
        let (mut times, mut last, start) = (Vec::new(), Vec::new(), Instant::now());
        while times.len() < 60 && start.elapsed().as_secs() < 60 {
            let now = Duration::from_secs_f64(1.001 + times.len() as f64 / 30.0);
            let Some(frame) = player.take(now) else {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            };
            assert_ne!(frame.pixels, last);
            times.push(frame.time.as_secs_f64());
            last.clone_from(&frame.pixels);
            player.give_back(frame);
        }
        assert_eq!((times.len(), times[0]), (60, 1.0));
        assert!((times[59] - (1.0 + 59.0 / 30.0)).abs() < 0.001);
        assert_eq!(read_one(&ffmpeg, &film, Duration::from_secs(2), size).unwrap().pixels.len(), size.pixels());
        player.stop();
        assert_eq!(player.take(Duration::MAX), None);
    }
}
