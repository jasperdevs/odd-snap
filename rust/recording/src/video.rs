//! Records MP4, WebM and MKV: pictures and sound go to FFmpeg while they are taken.

use crate::camera::{Camera, CameraOptions};
use crate::clock::{Clock, Pause};
use crate::encode::Encoder;
use crate::ffmpeg::{self, Args, Running, Said};
use crate::matroska::StreamWriter;
use crate::sound::{InStep, SoundFormat, DESKTOP, MICROPHONE};
use crate::source::{ConvertedFrames, FrameSource, Heard, OpenFrames, Preview, SoundSource, Sources};
use crate::{beside, delete, encode, is_filled, nv12, Error, Event, Format, Report, Result, Size};
use oddsnap_core::image::Image;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Longer than anybody records on purpose.
pub const LONGEST: Duration = Duration::from_secs(6 * 60 * 60);
/// How much longer or shorter a video may be before it is repaired.
const TOLERANCE: f64 = 0.35;
const PREVIEW: i32 = 640;
/// Pictures wait for the encoder in these. It takes a moment to start, and none may be lost then.
const MOST_BUFFERS: usize = 32;
const FEWEST_BUFFERS: usize = 6;
/// All of them together, at most.
const MEMORY: usize = 300 << 20;
const IDLE: Duration = Duration::from_secs(30);

const CAMERA_LOST: &str = "The camera could not start. The recording goes on without it.";
const DESKTOP_LOST: &str = "Desktop audio could not be written. The recording may not contain desktop audio.";
const MICROPHONE_LOST: &str = "Microphone audio could not be written. The recording may not contain microphone audio.";

#[derive(Clone, Debug)]
pub struct VideoOptions {
    pub size: Size,
    pub format: Format,
    /// From 5 to 60.
    pub fps: i32,
    pub longest: Duration,
    /// 0 for the original size.
    pub max_height: i32,
    /// How long to wait before the first picture, so the sound that says it starts is not in it.
    pub warm_up: Duration,
}

pub struct Video {
    pub path: PathBuf,
    /// Small, for the preview.
    pub first: Option<Image>,
    /// FFmpeg stopped before the recording did, so only the first part is there.
    pub ended_early: bool,
}

/// Frames go back and forth between taking and encoding, so a long recording needs no more memory than a short one.
/// The one that came back last goes out first: then only those that are needed take memory.
struct Buffers {
    free: Mutex<Free>,
    returned: Condvar,
}

struct Free {
    used: Vec<Vec<u32>>,
    /// How many there can be besides, which have no memory yet.
    unused: usize,
}

impl Free {
    fn take(&mut self) -> Option<Vec<u32>> {
        self.used.pop().or_else(|| {
            self.unused = self.unused.checked_sub(1)?;
            Some(Vec::new())
        })
    }
}

impl Buffers {
    fn new(bytes: usize) -> Self {
        let count = (MEMORY / bytes.max(1)).clamp(FEWEST_BUFFERS, MOST_BUFFERS);
        Self { free: Mutex::new(Free { used: Vec::new(), unused: count }), returned: Condvar::new() }
    }

    /// Waits for the encoder when that is behind. None when the recording stops.
    fn take(&self, stop: &AtomicBool) -> Option<Vec<u32>> {
        let mut free = self.free.lock().unwrap();
        while !stop.load(Ordering::Relaxed) {
            if let Some(buffer) = free.take() {
                return Some(buffer);
            }
            free = self.returned.wait_timeout(free, Duration::from_millis(20)).unwrap().0;
        }
        None
    }

    /// Waits as long as it takes: the encoder gives every one back, also after it failed.
    fn take_at_the_end(&self) -> Vec<u32> {
        let mut free = self.returned.wait_while(self.free.lock().unwrap(), |free| free.used.is_empty() && free.unused == 0).unwrap();
        free.take().unwrap_or_default()
    }

    fn take_if_free(&self) -> Option<Vec<u32>> {
        self.free.lock().unwrap().take()
    }

    fn give(&self, buffer: Vec<u32>) {
        let mut free = self.free.lock().unwrap();
        // The many that were needed while it started are not needed again.
        if free.used.len() < FEWEST_BUFFERS { free.used.push(buffer) } else { free.unused += 1 }
        drop(free);
        self.returned.notify_one();
    }
}

/// For how long to wait for the graphics card, and for an encoder that is behind.
#[derive(Clone, Copy, PartialEq)]
enum Wait {
    No,
    UntilStop,
    Always,
}

/// What the encoder gets.
enum Given {
    Picture(Vec<u32>, i64),
    /// The number of the sound, and how long the recording was at the end of this piece.
    Sound(usize, Vec<u8>, Duration),
}

/// An FFmpeg, and the file that it writes.
struct Part {
    path: PathBuf,
    process: Running,
    said: Said,
    /// The picture that it begins with.
    first: i64,
}

struct Shared {
    options: VideoOptions,
    ffmpeg: PathBuf,
    path: PathBuf,
    /// Pictures come from the graphics card with the colors of the video.
    on_card: bool,
    encoder: Encoder,
    /// Two when the graphics card failed while it encoded, and the processor went on.
    parts: Mutex<Vec<Part>>,
    sounds: Vec<SoundFormat>,
    /// How many of them work.
    heard: AtomicU32,
    /// Nobody wants the file any more.
    is_gone: AtomicBool,
    clock: Arc<dyn Clock>,
    pause: Pause,
    stop: AtomicBool,
    buffers: Buffers,
    /// When the picture started.
    start: Mutex<Option<Duration>>,
    recorded: Mutex<Duration>,
    first: Mutex<Option<Image>>,
    camera: Mutex<Option<Box<dyn Camera>>>,
    failure: Mutex<Option<Error>>,
    taken: AtomicU32,
    dropped: AtomicU32,
    report: Report,
}

pub struct VideoRecorder {
    shared: Arc<Shared>,
    created: Duration,
    capturing: Option<JoinHandle<()>>,
    /// They work from when their thread has ended.
    sounds: Vec<JoinHandle<Option<Box<dyn SoundSource>>>>,
}

impl VideoRecorder {
    pub fn start(ffmpeg: &Path, path: &Path, mut options: VideoOptions, sources: Sources, clock: Arc<dyn Clock>, report: Report) -> Result<Self> {
        let size = nv12::even(options.size);
        if size.is_empty() {
            return Err(Error::new("There is nothing to record."));
        }
        options.fps = options.fps.clamp(5, 60);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut wanted = Vec::new();
        for (source, format, lost) in [(sources.desktop, DESKTOP, DESKTOP_LOST), (sources.microphone, MICROPHONE, MICROPHONE_LOST)] {
            wanted.extend(source.map(|source| (source, format, lost)));
        }
        let created = clock.now();
        let shared = Arc::new(Shared {
            pause: Pause::new(clock.clone()),
            stop: AtomicBool::new(false),
            buffers: Buffers::new(nv12::length(size)),
            start: Mutex::new(None),
            recorded: Mutex::new(Duration::ZERO),
            first: Mutex::new(None),
            camera: Mutex::new(None),
            failure: Mutex::new(None),
            taken: AtomicU32::new(0),
            dropped: AtomicU32::new(0),
            report,
            // Drawing the camera needs the original colors.
            on_card: sources.converts && size == options.size && sources.camera.is_none(),
            encoder: if options.format == Format::WebM { Encoder::X264 } else { encode::encoder(ffmpeg, encode::output_size(size, options.max_height)) },
            ffmpeg: ffmpeg.to_owned(),
            path: path.to_owned(),
            parts: Mutex::default(),
            sounds: wanted.iter().map(|(_, format, _)| *format).collect(),
            heard: AtomicU32::new(0),
            is_gone: AtomicBool::new(false),
            options,
            clock,
        });
        let input = shared.start_ffmpeg(shared.encoder, path.to_owned(), 0)?;

        // In the background: pictures show the camera as soon as it is ready.
        let camera_options = sources.camera.map(|(open, options)| {
            let shared = shared.clone();
            let began = std::time::Instant::now();
            std::thread::spawn(move || match open() {
                Ok(camera) => {
                    (shared.report)(Event::Log("recording.webcam-ready", &format!("{} ms", began.elapsed().as_millis())));
                    let mut place = shared.camera.lock().unwrap();
                    if !shared.stop.load(Ordering::Relaxed) {
                        *place = Some(camera);
                    }
                }
                Err(error) => {
                    (shared.report)(Event::Log("recording.webcam-start", &error.to_string()));
                    if !shared.stop.load(Ordering::Relaxed) {
                        (shared.report)(Event::Lost(CAMERA_LOST));
                    }
                }
            });
            options
        });

        let (send, receive) = mpsc::channel();
        // They start at once. What is heard before the first picture is not kept.
        let sounds = (0..).zip(wanted).map(|(number, (source, format, lost))| {
            let (shared, send) = (shared.clone(), send.clone());
            std::thread::spawn(move || shared.listen(number, source, format, lost, send))
        });
        let sounds = sounds.collect();
        let capturing = {
            let shared = shared.clone();
            std::thread::Builder::new().name("VideoCapture".into()).spawn(move || shared.capture(sources.frames, camera_options, created, input, send, receive))?
        };
        Ok(Self { shared, created, capturing: Some(capturing), sounds })
    }

    /// As if the graphics card failed. False when there is none.
    #[cfg(test)]
    pub fn lose_card(&self) -> bool {
        self.shared.parts.lock().unwrap()[0].process.kill();
        self.shared.encoder != Encoder::X264
    }

    pub fn is_recording(&self) -> bool {
        self.capturing.as_ref().is_some_and(|thread| !thread.is_finished())
    }

    pub fn is_paused(&self) -> bool {
        self.shared.pause.is_paused()
    }

    /// Takes no pictures and sound until it goes on. The result has no gap.
    pub fn set_paused(&self, paused: bool) {
        self.shared.pause.set(paused);
    }

    pub fn elapsed(&self) -> Duration {
        self.shared.pause.active(self.created)
    }

    /// Waits until the file is complete.
    pub fn finish(mut self) -> Result<Video> {
        self.stop_sources();
        let failure = self.shared.failure.lock().unwrap().take();
        if let Some(failure) = failure {
            self.discard();
            return Err(failure);
        }

        // The last pictures are still on their way to FFmpeg, which finishes the file once its input is closed.
        let capturing = self.capturing.take();
        let used = |_: &mut ()| self.shared.parts.lock().unwrap().last_mut().and_then(|part| part.process.time_used());
        let written = ffmpeg::wait_while_working(&mut (), |_| capturing.as_ref().is_none_or(JoinHandle::is_finished), used, IDLE);
        let mut parts = std::mem::take(&mut *self.shared.parts.lock().unwrap());
        let Some(last) = parts.last_mut() else { return Err(Error::new("FFmpeg did not start.")) };
        if !written || !last.process.wait_for_exit() {
            last.process.kill();
            return Err(Error::new(format!("Video encoding timed out. {}", last.said.now())));
        }
        if let Some(thread) = capturing {
            let _ = thread.join();
        }

        let (code, said) = (last.process.code(), last.said.finish());
        // It can also fail to open the screen at the very end.
        let failure = self.shared.failure.lock().unwrap().take();
        if let Some(failure) = failure {
            self.discard();
            return Err(failure);
        }
        let has_sound = self.shared.heard.load(Ordering::Relaxed) > 0;
        let path = &self.shared.path;
        let ended_early = code != 0;
        if let [first, second] = &parts[..] {
            // It was not the card, but for example a full disk, and the processor could not go on either.
            if code != 0 && self.is_playable(path) && !self.is_playable(&second.path) {
                delete(&second.path, "second part", &self.shared.report);
            } else {
                self.join(first, second, has_sound)?;
            }
        }
        if ended_early {
            // What was written until then can still be played.
            if !self.is_playable(path) {
                self.delete_if_empty();
                return Err(Error::new(format!("Video encoding failed (exit code {code}). {said}")));
            }
            self.log("recording.ended-early", &format!("FFmpeg exit={code}. {said}"));
        }
        if !is_filled(path) {
            self.delete_if_empty();
            return Err(Error::new(format!("Video encoding failed — no output file produced. {said}")));
        }

        self.give_usual_layout(has_sound);
        if !ended_early {
            self.repair(has_sound);
        }
        let frames = expected_frames(self.length(), self.shared.options.fps);
        let (taken, dropped) = (self.shared.taken.load(Ordering::Relaxed), self.shared.dropped.load(Ordering::Relaxed));
        self.log(
            "recording.stats",
            &format!(
                "duration={:.3}s encodedFrames={frames} capturedFrames={taken} droppedFrames={dropped} encoder={:?}",
                self.length().as_secs_f64(),
                self.shared.encoder
            ),
        );
        let first = self.shared.first.lock().unwrap().take();
        Ok(Video { path: path.clone(), first, ended_early })
    }

    /// After a failure. One that has more than its beginning is left, for another program may be able to repair it.
    fn delete_if_empty(&self) {
        const BEGINNING: u64 = 4096;
        if std::fs::metadata(&self.shared.path).is_ok_and(|file| file.len() <= BEGINNING) {
            delete(&self.shared.path, "empty video", &self.shared.report);
        }
    }

    /// Stops without a file.
    pub fn discard(mut self) {
        self.end();
        delete(&self.shared.path, "discarded video", &self.shared.report);
    }

    fn stop_sources(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        for mut source in self.sounds.drain(..).filter_map(|thread| thread.join().ok().flatten()) {
            source.stop();
        }
    }

    /// Nothing runs any more after this, and nothing is left but the file.
    fn end(&mut self) {
        self.shared.is_gone.store(true, Ordering::Relaxed);
        self.stop_sources();
        // Killing it also frees a thread that waits for it.
        self.shared.parts.lock().unwrap().iter_mut().for_each(|part| part.process.kill());
        // Only once nothing takes pictures any more, or the last one is without the camera.
        if let Some(thread) = self.capturing.take() {
            let _ = thread.join();
        }
        *self.shared.camera.lock().unwrap() = None;
        for part in self.shared.parts.lock().unwrap().drain(..).skip(1) {
            delete(&part.path, "second part", &self.shared.report);
        }
    }

    fn log(&self, name: &'static str, text: &str) {
        (self.shared.report)(Event::Log(name, text));
    }

    fn is_playable(&self, path: &Path) -> bool {
        is_filled(path) && crate::facts::duration(&self.shared.ffmpeg, path).is_some_and(|length| length.as_secs_f64() > 0.1)
    }

    fn length(&self) -> Duration {
        let recorded = *self.shared.recorded.lock().unwrap();
        if recorded.is_zero() { Duration::from_millis(100) } else { recorded }
    }

    /// Runs FFmpeg and puts what it made in the place of the video.
    fn replace(&self, name: &'static str, args: Args, made: &Path, is_good: impl Fn(&Path) -> bool) -> bool {
        let result = ffmpeg::run(&self.shared.ffmpeg, &args, None).and_then(|result| {
            if !result.is_good() || !is_good(made) {
                return Err(Error::new(format!("FFmpeg exit={} timed out={}. {}", result.code, result.timed_out, result.said)));
            }
            Ok(oddsnap_core::patient::rename(made, &self.shared.path)?)
        });
        if let Err(error) = &result {
            self.log(name, &error.to_string());
            delete(made, "unfinished video", &self.shared.report);
        }
        result.is_ok()
    }

    /// The card failed in between. Together they have to be made again.
    fn join(&self, first: &Part, second: &Part, has_sound: bool) -> Result<()> {
        let options = &self.shared.options;
        let seam = Duration::from_secs_f64(second.first as f64 / f64::from(options.fps));
        if seam >= Duration::from_millis(100) && self.is_playable(&first.path) {
            let made = beside(&first.path, "_joined", options.format.ending());
            let codec = encode::finished_codec(options.format, options.fps, self.output_size());
            let args = encode::join(&first.path, &second.path, &made, &codec, options.format, seam, has_sound);
            if self.replace("recording.join", args, &made, |made| self.is_playable(made)) {
                delete(&second.path, "second part", &self.shared.report);
                return Ok(());
            }
            // Both are left, for they are all that there is.
            return Err(Error::new(format!("The graphics card failed. What was recorded after that is in {}.", second.path.display())));
        }
        // It failed at the start, and wrote nothing that can be played.
        let length = self.length();
        *self.shared.recorded.lock().unwrap() = length.saturating_sub(seam);
        Ok(oddsnap_core::patient::rename(&second.path, &first.path)?)
    }

    /// FFmpeg writes an MP4 in pieces while it records. A sound that nobody heard is left out.
    fn give_usual_layout(&self, has_sound: bool) {
        let format = self.shared.options.format;
        if format != Format::Mp4 && (has_sound || self.shared.sounds.is_empty()) {
            return;
        }
        let made = beside(&self.shared.path, "_finished", format.ending());
        if format == Format::Mp4 && (has_sound || self.shared.sounds.is_empty()) {
            let result = crate::layout::finish(&self.shared.path, &made).and_then(|is_made| match is_made && self.is_playable(&made) {
                true => Ok(oddsnap_core::patient::rename(&made, &self.shared.path).map(|()| true)?),
                false => Ok(false),
            });
            match result {
                Ok(true) => return,
                // FFmpeg may know better.
                Ok(false) => {}
                Err(error) => self.log("recording.layout", &error.to_string()),
            }
            delete(&made, "unfinished video", &self.shared.report);
        }
        let args = encode::finish(&self.shared.path, &made, has_sound);
        // If this fails, the recording itself is complete and plays.
        self.replace("recording.finish", args, &made, |made| self.is_playable(made));
    }

    fn output_size(&self) -> Size {
        encode::output_size(nv12::even(self.shared.options.size), self.shared.options.max_height)
    }

    fn repair(&self, has_sound: bool) {
        let wanted = self.length();
        let Some(actual) = crate::facts::duration(&self.shared.ffmpeg, &self.shared.path).filter(|_| wanted.as_secs_f64() > 0.1) else { return };
        if (actual.as_secs_f64() - wanted.as_secs_f64()).abs() <= TOLERANCE {
            return;
        }
        self.log("recording.duration-mismatch", &format!("Expected about {wanted:.3?} but encoded {actual:.3?}."));
        let options = &self.shared.options;
        let made = beside(&self.shared.path, "_repaired", options.format.ending());
        let codec = encode::finished_codec(options.format, options.fps, self.output_size());
        let args = encode::repair(&self.shared.path, &made, &codec, options.format, wanted, actual, has_sound);
        self.replace("recording.duration-repair", args, &made, is_filled);
    }
}

impl Drop for VideoRecorder {
    fn drop(&mut self) {
        self.end();
    }
}

impl Shared {
    fn start_ffmpeg(&self, encoder: Encoder, path: PathBuf, first: i64) -> Result<ChildStdin> {
        let (format, fps, size) = (self.options.format, self.options.fps, nv12::even(self.options.size));
        let args = encode::recording(format, fps, size, encode::output_size(size, self.options.max_height), encoder, self.sounds.len(), &path);
        let mut command = ffmpeg::command(&self.ffmpeg);
        let mut process = Running::new(command.args(args.0).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?);
        let said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
        let input = process.0.stdin.take().ok_or_else(|| Error::new("FFmpeg did not start."))?;
        self.parts.lock().unwrap().push(Part { path, process, said, first });
        Ok(input)
    }

    fn capture(&self, open: OpenFrames, camera: Option<CameraOptions>, created: Duration, input: ChildStdin, send: mpsc::Sender<Given>, given: mpsc::Receiver<Given>) {
        let frames = open().and_then(|mut frames| match self.on_card && frames.converted().is_none() {
            true => Err(Error::new("The screen gave pictures of another kind.")),
            false => Ok(frames),
        });
        match frames {
            Ok(mut frames) => {
                // Most of it is often over by now.
                self.clock.sleep(self.options.warm_up.saturating_sub(self.clock.now().saturating_sub(created)));
                std::thread::scope(|scope| {
                    scope.spawn(|| self.encode(input, given));
                    if !self.on_card {
                        self.take_frames(frames, camera, send);
                    } else if let Some(frames) = frames.converted() {
                        self.take_converted(frames, send);
                    }
                });
            }
            // The recording ends, and saving it reports this.
            Err(error) => *self.failure.lock().unwrap() = Some(error),
        }
    }

    fn take_frames(&self, mut frames: Box<dyn FrameSource>, camera: Option<CameraOptions>, send: mpsc::Sender<Given>) {
        let VideoOptions { size, fps, longest, .. } = self.options;
        let bytes = nv12::length(nv12::even(size));
        let (mut pixels, mut before) = (vec![0; size.pixels()], vec![0; size.pixels()]);
        let start = self.pause.start();
        *self.start.lock().unwrap() = Some(start);
        let (mut frame, mut sent) = (-1, None);
        // Who stops at once still gets one picture. Without any there would be no video.
        let never = AtomicBool::new(false);
        while frame < 0 || !self.stop.load(Ordering::Relaxed) && self.pause.active(start) < longest {
            self.pause.wait_until(start, Duration::from_secs_f64((frame + 1) as f64 / f64::from(fps)), &self.stop, &mut || frames.keep_up());
            let Some(mut converted) = self.buffers.take(if frame < 0 { &never } else { &self.stop }) else { break };
            frame = frame_number(self.pause.active(start), frame, fps);
            if frames.take(&mut pixels).is_err() {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                self.buffers.give(converted);
                continue;
            }
            let mut first = self.first.lock().unwrap();
            if first.is_none() {
                *first = Some(crate::smaller(&pixels, size, PREVIEW));
            }
            drop(first);
            if let (Some(options), Some(camera)) = (camera, &*self.camera.lock().unwrap()) {
                camera.look(&mut |picture, camera_size| crate::camera::draw(&mut pixels, size, picture, camera_size, options));
            }
            self.taken.fetch_add(1, Ordering::Relaxed);
            if sent.is_some_and(|sent| !is_due(frame, sent, fps)) && pixels == before {
                self.buffers.give(converted);
                continue;
            }
            converted.resize(bytes.div_ceil(4), 0);
            nv12::convert_all(&pixels, size, &mut crate::bytes_mut(&mut converted)[..bytes]);
            sent = Some(frame);
            std::mem::swap(&mut pixels, &mut before);
            let _ = send.send(Given::Picture(converted, frame));
        }
        // Before the channel closes: the last picture lasts until then.
        *self.recorded.lock().unwrap() = self.pause.active(start);
        // Its light goes out now, not when the file is ready.
        *self.camera.lock().unwrap() = None;
    }

    /// As `take_frames`, for pictures that are read a moment after they were taken.
    fn take_converted(&self, frames: &mut dyn ConvertedFrames, send: mpsc::Sender<Given>) {
        let VideoOptions { size, fps, longest, .. } = self.options;
        let start = self.pause.start();
        *self.start.lock().unwrap() = Some(start);
        let (mut frame, mut sent) = (-1, None);
        while frame < 0 || !self.stop.load(Ordering::Relaxed) && self.pause.active(start) < longest {
            self.pause.wait_until(start, Duration::from_secs_f64((frame + 1) as f64 / f64::from(fps)), &self.stop, &mut || frames.keep_up());
            if !frames.has_room() {
                self.hand_over(frames, Wait::UntilStop, &send);
                if !frames.has_room() {
                    break; // it stopped while the encoder was behind
                }
            }
            frame = frame_number(self.pause.active(start), frame, fps);
            let mut first = self.first.lock().unwrap();
            let mut keep = |pixels: &[u32]| *first = Some(crate::smaller(pixels, size, PREVIEW));
            let preview: Preview = if sent.is_none() { Some(&mut keep) } else { None };
            match frames.take(frame, sent.is_none_or(|sent| is_due(frame, sent, fps)), None, preview) {
                Ok(is_new) => {
                    self.taken.fetch_add(1, Ordering::Relaxed);
                    sent = if is_new { Some(frame) } else { sent };
                }
                Err(_) => _ = self.dropped.fetch_add(1, Ordering::Relaxed),
            }
            drop(first);
            while self.hand_over(frames, Wait::No, &send) {}
        }
        *self.recorded.lock().unwrap() = self.pause.active(start);
        while self.hand_over(frames, Wait::Always, &send) {}
        // The graphics card can fail with the very last pictures too. The recording still ends with the newest.
        if let Err(error) = frames.take_lost(None) {
            (self.report)(Event::Log("recording.last-picture", &error.to_string()));
        }
        while self.hand_over(frames, Wait::Always, &send) {}
    }

    /// Gives the encoder the oldest picture that was taken. False when there was none, or it was not ready.
    fn hand_over(&self, frames: &mut dyn ConvertedFrames, wait: Wait, send: &mpsc::Sender<Given>) -> bool {
        let buffer = match wait {
            Wait::No => self.buffers.take_if_free(),
            Wait::UntilStop => self.buffers.take(&self.stop),
            Wait::Always => Some(self.buffers.take_at_the_end()),
        };
        let Some(mut pixels) = buffer else { return false };
        let length = nv12::length(self.options.size);
        pixels.resize(length.div_ceil(4), 0);
        let frame = frames.read(&mut crate::bytes_mut(&mut pixels)[..length], wait != Wait::No);
        match frame {
            Some(frame) => _ = send.send(Given::Picture(pixels, frame)),
            None => self.buffers.give(pixels),
        }
        frame.is_some()
    }

    /// Next to the taking of pictures, so neither waits for the other.
    fn encode(&self, input: ChildStdin, given: mpsc::Receiver<Given>) {
        let result = Encoding::new(self, input, 0).and_then(|encoding| self.write(encoding, &given));
        if let Err(error) = result {
            // FFmpeg is gone, for example because the disk is full. Nothing more would be kept, so the recording stops.
            (self.report)(Event::Log("recording.encoder-write", &error.to_string()));
            self.stop.store(true, Ordering::Relaxed);
            for given in given {
                if let Given::Picture(pixels, _) = given {
                    self.buffers.give(pixels);
                }
            }
        }
    }

    fn write(&self, mut encoding: Encoding, given: &mpsc::Receiver<Given>) -> std::io::Result<()> {
        let fps = self.options.fps;
        let mut last: Option<(Vec<u32>, i64)> = None;
        for given in given {
            let (pixels, frame) = match given {
                Given::Picture(pixels, frame) => (pixels, frame),
                Given::Sound(number, piece, recorded) => {
                    // When it fails, so does the next picture.
                    let _ = encoding.sound(number, &piece, recorded);
                    continue;
                }
            };
            if last.as_ref().is_some_and(|(sent, sent_frame)| !needs_sending(&pixels, frame, sent, *sent_frame, fps)) {
                self.buffers.give(pixels);
                continue;
            }
            if let Err(error) = encoding.picture(&pixels, frame) {
                let again = self.go_on_without_card(frame, &error);
                let again = again.and_then(|mut again| again.picture(&pixels, frame).map(|()| again));
                match again {
                    Ok(again) => encoding = again,
                    Err(_) => {
                        self.buffers.give(pixels);
                        last.into_iter().for_each(|(sent, _)| self.buffers.give(sent));
                        return Err(error);
                    }
                }
            }
            if let Some((sent, _)) = last.replace((pixels, frame)) {
                self.buffers.give(sent);
            }
        }
        let recorded = *self.recorded.lock().unwrap();
        if let Some((pixels, frame)) = last {
            let end = expected_frames(recorded, fps) - 1;
            if end > frame {
                encoding.picture(&pixels, end)?;
            }
        }
        encoding.end(recorded)
    }

    /// The processor encodes what comes from this picture on, if the card was the reason.
    fn go_on_without_card(&self, frame: i64, why: &std::io::Error) -> std::io::Result<Encoding> {
        let is_first_time = self.parts.lock().unwrap().len() == 1;
        if self.encoder == Encoder::X264 || !is_first_time || self.is_gone.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("There is nothing else to try."));
        }
        (self.report)(Event::Log("recording.card", &why.to_string()));
        let path = beside(&self.path, "_rest", self.options.format.ending());
        Encoding::new(self, self.start_ffmpeg(Encoder::X264, path, frame).map_err(std::io::Error::other)?, frame)
    }

    fn listen(self: &Arc<Self>, number: usize, mut source: Box<dyn SoundSource>, format: SoundFormat, lost: &'static str, send: mpsc::Sender<Given>) -> Option<Box<dyn SoundSource>> {
        let shared = self.clone();
        let mut has_failed = false;
        let hear = move |heard: Heard| match heard {
            Heard::Piece(piece) => {
                // Nothing to keep in step with until the picture has started.
                let start = *shared.start.lock().unwrap();
                if let Some(start) = start.filter(|_| !shared.pause.is_paused()) {
                    let _ = send.send(Given::Sound(number, piece.to_vec(), shared.pause.active(start)));
                }
            }
            Heard::Stopped(reason) => {
                if !shared.stop.load(Ordering::Relaxed) && !std::mem::replace(&mut has_failed, true) {
                    (shared.report)(Event::Log("recording.audio-write", reason));
                    (shared.report)(Event::Lost(lost));
                }
            }
        };
        match source.start(format, Box::new(hear)) {
            Ok(()) => {
                self.heard.fetch_add(1, Ordering::Relaxed);
                Some(source)
            }
            Err(error) => {
                (self.report)(Event::Log("recording.audio-start", &error.to_string()));
                (self.report)(Event::Lost(lost));
                None
            }
        }
    }
}

/// One FFmpeg that gets pictures and sound.
struct Encoding {
    stream: StreamWriter<ChildStdin>,
    fps: i32,
    bytes: usize,
    /// The picture that it begins with, and when that is.
    first: i64,
    begins: Duration,
    sounds: Vec<InStep>,
}

impl Encoding {
    fn new(shared: &Shared, input: ChildStdin, first: i64) -> std::io::Result<Self> {
        let (size, fps) = (nv12::even(shared.options.size), shared.options.fps);
        let stream = StreamWriter::new(input, size, fps, &shared.sounds)?;
        let begins = Duration::from_secs_f64(first as f64 / f64::from(fps));
        Ok(Self { stream, fps, bytes: nv12::length(size), first, begins, sounds: shared.sounds.iter().map(|format| InStep::new(*format)).collect() })
    }

    fn time(&self, frame: i64) -> Duration {
        Duration::from_secs_f64((frame - self.first).max(0) as f64 / f64::from(self.fps))
    }

    fn picture(&mut self, pixels: &[u32], frame: i64) -> std::io::Result<()> {
        let time = self.time(frame);
        // FFmpeg keeps pictures until it has the sound that belongs to them.
        for number in 0..self.sounds.len() {
            let silence = self.sounds[number].silence(time);
            self.silence(number, silence)?;
        }
        self.stream.picture(&crate::bytes(pixels)[..self.bytes], time)
    }

    fn sound(&mut self, number: usize, piece: &[u8], recorded: Duration) -> std::io::Result<()> {
        let recorded = recorded.saturating_sub(self.begins);
        // What was heard before the first picture.
        let piece = &piece[self.sounds[number].too_early(piece.len(), recorded)..];
        let missing = self.sounds[number].missing(piece.len(), recorded);
        self.silence(number, missing)?;
        self.samples(number, piece)
    }

    fn silence(&mut self, number: usize, mut bytes: u64) -> std::io::Result<()> {
        let silence = [0; 1 << 14];
        while bytes > 0 {
            let part = bytes.min(silence.len() as u64);
            self.samples(number, &silence[..part as usize])?;
            bytes -= part;
        }
        Ok(())
    }

    fn samples(&mut self, number: usize, samples: &[u8]) -> std::io::Result<()> {
        self.stream.sound(number, samples, self.sounds[number].time())?;
        self.sounds[number].written += samples.len() as u64;
        Ok(())
    }

    /// Sound and picture end together.
    fn end(mut self, recorded: Duration) -> std::io::Result<()> {
        let recorded = recorded.saturating_sub(self.begins);
        for number in 0..self.sounds.len() {
            let rest = self.sounds[number].rest(recorded);
            self.silence(number, rest)?;
        }
        Ok(())
    }
}

/// FFmpeg repeats the last picture by itself until the next one, so one that is the same only costs time. It still gets
/// one a few times a second, or a crash during a quiet moment would cost more of the recording.
fn needs_sending(pixels: &[u32], frame: i64, sent: &[u32], sent_frame: i64, fps: i32) -> bool {
    is_due(frame, sent_frame, fps) || pixels != sent
}

fn is_due(frame: i64, sent_frame: i64, fps: i32) -> bool {
    frame - sent_frame >= i64::from((fps / 4).max(1))
}

/// The frame that belongs to a moment. Every frame is used at most once.
fn frame_number(recorded: Duration, previous: i64, fps: i32) -> i64 {
    (previous + 1).max((recorded.as_secs_f64() * f64::from(fps)) as i64)
}

fn expected_frames(recorded: Duration, fps: i32) -> i64 {
    ((recorded.as_secs_f64() * f64::from(fps.clamp(1, 240))).ceil() as i64).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_belongs_to_the_moment_it_was_taken() {
        // Woke up early: still the next one. The encoder was behind: skip what was missed.
        for (ms, previous, expected) in [(0.0, -1, 0), (16.7, 0, 1), (10.0, 0, 1), (1000.0, 3, 60)] {
            assert_eq!(frame_number(Duration::from_secs_f64(ms / 1000.0), previous, 60), expected);
        }
        assert_eq!(expected_frames(Duration::ZERO, 60), 1);
        assert_eq!(expected_frames(Duration::from_millis(1001), 60), 61);
    }

    #[test]
    fn only_changed_pictures_are_sent_and_now_and_then_the_same_one() {
        let (same, other) = ([1, 2], [1, 3]);
        assert!(!needs_sending(&same, 11, &same, 10, 60));
        assert!(needs_sending(&other, 11, &same, 10, 60));
        assert!(needs_sending(&same, 25, &same, 10, 60));
        assert!(needs_sending(&same, 2, &same, 1, 1));
    }
}
