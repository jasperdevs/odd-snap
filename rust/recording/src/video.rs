//! Records MP4, WebM and MKV: pictures go to FFmpeg while they are taken, and the sound is joined at the end.

use crate::camera::{Camera, CameraOptions};
use crate::clock::{Clock, Pause};
use crate::ffmpeg::{self, Args, Running, Said};
use crate::matroska::TimedFrameWriter;
use crate::sound::{RecordedSound, SoundFormat, DESKTOP, MICROPHONE};
use crate::source::{ConvertedFrames, FrameSource, Heard, OpenFrames, Preview, SoundSource, Sources};
use crate::{beside, delete, encode, is_filled, nv12, Error, Event, Format, Report, Result, Size};
use oddsnap_core::image::Image;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Sound is kept as WAV until the end, and that ends at 4 GB: a little over six hours.
pub const LONGEST: Duration = Duration::from_secs(6 * 60 * 60);
/// How much longer or shorter a video may be before it is repaired.
const TOLERANCE: f64 = 0.35;
const PREVIEW: i32 = 640;
const BUFFERS: usize = 5;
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
#[derive(Default)]
struct Buffers {
    free: Mutex<Vec<Vec<u32>>>,
    returned: Condvar,
}

impl Buffers {
    /// Waits for the encoder when that is behind. None when the recording stops.
    fn take(&self, stop: &AtomicBool) -> Option<Vec<u32>> {
        let mut free = self.free.lock().unwrap();
        while !stop.load(Ordering::Relaxed) {
            if let Some(buffer) = free.pop() {
                return Some(buffer);
            }
            free = self.returned.wait_timeout(free, Duration::from_millis(20)).unwrap().0;
        }
        None
    }

    /// Waits as long as it takes: the encoder gives every one back, also after it failed.
    fn take_at_the_end(&self) -> Vec<u32> {
        let mut free = self.returned.wait_while(self.free.lock().unwrap(), |free| free.is_empty()).unwrap();
        free.pop().unwrap_or_default()
    }

    fn take_if_free(&self) -> Option<Vec<u32>> {
        self.free.lock().unwrap().pop()
    }

    fn give(&self, buffer: Vec<u32>) {
        self.free.lock().unwrap().push(buffer);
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

struct Shared {
    options: VideoOptions,
    /// The pictures already have the colors of the video.
    nv12: bool,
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

struct Track {
    source: Box<dyn SoundSource>,
    file: Arc<Mutex<Option<RecordedSound<std::io::BufWriter<std::fs::File>>>>>,
    path: PathBuf,
}

pub struct VideoRecorder {
    shared: Arc<Shared>,
    ffmpeg: PathBuf,
    path: PathBuf,
    created: Duration,
    process: Running,
    said: Said,
    capturing: Option<JoinHandle<()>>,
    sound: Option<JoinHandle<Vec<Track>>>,
    /// Desktop first.
    sounds: Vec<PathBuf>,
}

impl VideoRecorder {
    pub fn start(ffmpeg: &Path, path: &Path, mut options: VideoOptions, sources: Sources, clock: Arc<dyn Clock>, report: Report) -> Result<Self> {
        if options.size.is_empty() {
            return Err(Error::new("There is nothing to record."));
        }
        options.fps = options.fps.clamp(5, 60);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let output = encode::output_size(options.size, options.max_height);
        // Scaling, cutting off a line and drawing the camera all need the original colors.
        let nv12 = sources.converts && output == options.size && nv12::is_even(options.size) && sources.camera.is_none();
        let args = encode::recording(options.format, options.fps, options.size, output, nv12, path);
        let mut process =
            Running::new(ffmpeg::command(ffmpeg).args(args.0).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?);
        let said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
        let input = process.0.stdin.take().ok_or_else(|| Error::new("FFmpeg did not start."))?;

        let shared = Arc::new(Shared {
            pause: Pause::new(clock.clone()),
            stop: AtomicBool::new(false),
            buffers: Buffers::default(),
            start: Mutex::new(None),
            recorded: Mutex::new(Duration::ZERO),
            first: Mutex::new(None),
            camera: Mutex::new(None),
            failure: Mutex::new(None),
            taken: AtomicU32::new(0),
            dropped: AtomicU32::new(0),
            report,
            options,
            nv12,
            clock,
        });
        *shared.buffers.free.lock().unwrap() = vec![Vec::new(); BUFFERS];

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

        let created = shared.clock.now();
        let (ready, is_ready) = mpsc::sync_channel(1);
        let capturing = {
            let shared = shared.clone();
            std::thread::Builder::new().name("VideoCapture".into()).spawn(move || shared.capture(sources.frames, camera_options, input, ready))?
        };
        // Reading an HDR monitor takes a moment to start. Sound that did not wait would run ahead of the picture.
        let _ = is_ready.recv_timeout(Duration::from_secs(2));
        let mut sounds = Vec::new();
        let mut wanted = Vec::new();
        for (source, format, name, lost) in
            [(sources.desktop, DESKTOP, "_desktop", DESKTOP_LOST), (sources.microphone, MICROPHONE, "_mic", MICROPHONE_LOST)]
        {
            if let Some(source) = source {
                let path = beside(path, name, "wav");
                sounds.push(path.clone());
                wanted.push((source, format, path, lost));
            }
        }
        let sound = (!wanted.is_empty()).then(|| {
            let shared = shared.clone();
            std::thread::spawn(move || {
                shared.clock.sleep(shared.options.warm_up);
                wanted.into_iter().filter_map(|(source, format, path, lost)| shared.listen(source, format, path, lost)).collect()
            })
        });
        Ok(Self { shared, ffmpeg: ffmpeg.to_owned(), path: path.to_owned(), created, process, said, capturing: Some(capturing), sound, sounds })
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
        let written = self.process.wait_while_working(|_| capturing.as_ref().is_none_or(JoinHandle::is_finished), IDLE);
        if !written || !self.process.wait_for_exit() {
            self.process.kill();
            return Err(Error::new(format!("Video encoding timed out. {}", self.said.now())));
        }
        if let Some(thread) = capturing {
            let _ = thread.join();
        }

        let (code, said) = (self.process.code(), self.said.finish());
        // It can also fail to open the screen at the very end.
        let failure = self.shared.failure.lock().unwrap().take();
        if let Some(failure) = failure {
            self.discard();
            return Err(failure);
        }
        let ended_early = code != 0;
        if ended_early {
            // What was written until then can still be played.
            if !self.is_playable(&self.path) {
                self.delete_if_empty();
                return Err(Error::new(format!("Video encoding failed (exit code {code}). {said}")));
            }
            self.log("recording.ended-early", &format!("FFmpeg exit={code}. {said}"));
        }
        if !is_filled(&self.path) {
            self.delete_if_empty();
            return Err(Error::new(format!("Video encoding failed — no output file produced. {said}")));
        }

        let has_sound = self.join_sound();
        if !has_sound {
            self.finish_mp4();
        }
        if !ended_early {
            self.repair(has_sound);
        }
        let frames = expected_frames(self.length(), self.shared.options.fps);
        let (taken, dropped) = (self.shared.taken.load(Ordering::Relaxed), self.shared.dropped.load(Ordering::Relaxed));
        self.log(
            "recording.stats",
            &format!("duration={:.3}s encodedFrames={frames} capturedFrames={taken} droppedFrames={dropped}", self.length().as_secs_f64()),
        );
        let first = self.shared.first.lock().unwrap().take();
        Ok(Video { path: self.path.clone(), first, ended_early })
    }

    /// After a failure. One that has more than its beginning is left, for another program may be able to repair it.
    fn delete_if_empty(&self) {
        const BEGINNING: u64 = 4096;
        if std::fs::metadata(&self.path).is_ok_and(|file| file.len() <= BEGINNING) {
            delete(&self.path, "empty video", &self.shared.report);
        }
    }

    /// Stops without a file.
    pub fn discard(mut self) {
        self.stop_sources();
        self.process.kill();
        self.join_pictures();
        delete(&self.path, "discarded video", &self.shared.report);
        // The sound is deleted by drop.
    }

    fn stop_sources(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        for mut track in self.sound.take().and_then(|thread| thread.join().ok()).unwrap_or_default() {
            track.source.stop();
            if let Some(Err(error)) = track.file.lock().unwrap().take().map(RecordedSound::finish) {
                self.log("recording.audio-write", &format!("{}: {error}", track.path.display()));
            }
        }
    }

    /// Only once nothing takes pictures any more, or the last one is without the camera.
    fn join_pictures(&mut self) {
        if let Some(thread) = self.capturing.take() {
            let _ = thread.join();
        }
        *self.shared.camera.lock().unwrap() = None;
    }

    fn log(&self, name: &'static str, text: &str) {
        (self.shared.report)(Event::Log(name, text));
    }

    fn is_playable(&self, path: &Path) -> bool {
        is_filled(path) && ffmpeg::duration(&self.ffmpeg, path).is_some_and(|length| length.as_secs_f64() > 0.1)
    }

    fn length(&self) -> Duration {
        let recorded = *self.shared.recorded.lock().unwrap();
        if recorded.is_zero() { Duration::from_millis(100) } else { recorded }
    }

    /// Runs FFmpeg and puts what it made in the place of the video.
    fn replace(&self, name: &'static str, args: Args, made: &Path, is_good: impl Fn(&Path) -> bool) -> bool {
        let result = ffmpeg::run(&self.ffmpeg, &args, None).and_then(|result| {
            if !result.is_good() || !is_good(made) {
                return Err(Error::new(format!("FFmpeg exit={} timed out={}. {}", result.code, result.timed_out, result.said)));
            }
            Ok(oddsnap_core::patient::rename(made, &self.path)?)
        });
        if let Err(error) = &result {
            self.log(name, &error.to_string());
            delete(made, "unfinished video", &self.shared.report);
        }
        result.is_ok()
    }

    /// Joining the sound also makes the usual layout, which some players and editors need.
    fn finish_mp4(&self) {
        if self.shared.options.format != Format::Mp4 {
            return;
        }
        let made = beside(&self.path, "_finished", "mp4");
        let args = Args::new("-y -i").one(&self.path).words("-map 0:v -c copy -movflags +faststart").one(&made);
        // If this fails, the recording itself is complete and plays.
        self.replace("recording.finish-mp4", args, &made, |made| self.is_playable(made));
    }

    fn join_sound(&mut self) -> bool {
        // 44 bytes is a file without any sound in the format most programs write.
        let sounds: Vec<_> =
            self.sounds.iter().filter(|path| std::fs::metadata(path).is_ok_and(|file| file.len() > 44)).cloned().collect();
        if sounds.is_empty() {
            return false;
        }
        let ending = self.path.extension().unwrap_or_default().to_string_lossy().into_owned();
        let made = beside(&self.path, "_muxed", &ending);
        let args = encode::join(&self.path, &sounds, &made, encode::sound_codec(self.shared.options.format), self.length());
        if self.replace("recording.mux-audio", args, &made, is_filled) {
            return true;
        }
        // The only copy of the sound now, so it stays next to the video.
        let has_desktop = beside(&self.path, "_desktop", "wav") == self.sounds[0];
        self.sounds.clear();
        (self.shared.report)(Event::Lost(if has_desktop { DESKTOP_LOST } else { MICROPHONE_LOST }));
        false
    }

    fn repair(&self, has_sound: bool) {
        let wanted = self.length();
        let Some(actual) = ffmpeg::duration(&self.ffmpeg, &self.path).filter(|_| wanted.as_secs_f64() > 0.1) else { return };
        if (actual.as_secs_f64() - wanted.as_secs_f64()).abs() <= TOLERANCE {
            return;
        }
        self.log("recording.duration-mismatch", &format!("Expected about {wanted:.3?} but encoded {actual:.3?}."));
        let options = &self.shared.options;
        let ending = self.path.extension().unwrap_or_default().to_string_lossy().into_owned();
        let made = beside(&self.path, "_repaired", &ending);
        let codec = encode::finished_codec(options.format, options.fps, encode::output_size(options.size, options.max_height));
        let args = encode::repair(&self.path, &made, &codec, options.format, wanted, actual, has_sound);
        self.replace("recording.duration-repair", args, &made, is_filled);
    }
}

impl Drop for VideoRecorder {
    fn drop(&mut self) {
        self.stop_sources();
        // Killing it also frees a thread that waits for it.
        self.process.kill();
        self.join_pictures();
        for path in &self.sounds {
            delete(path, "recorded sound", &self.shared.report);
        }
    }
}

impl Shared {
    fn capture(&self, open: OpenFrames, camera: Option<CameraOptions>, input: ChildStdin, ready: mpsc::SyncSender<()>) {
        let frames = open().and_then(|mut frames| match self.nv12 && frames.converted().is_none() {
            true => Err(Error::new("The screen gave pictures of another kind.")),
            false => Ok(frames),
        });
        let _ = ready.send(());
        match frames {
            Ok(mut frames) => {
                self.clock.sleep(self.options.warm_up);
                let (send, receive) = mpsc::channel();
                std::thread::scope(|scope| {
                    scope.spawn(|| self.encode(input, receive));
                    if !self.nv12 {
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

    fn take_frames(&self, mut frames: Box<dyn FrameSource>, camera: Option<CameraOptions>, send: mpsc::Sender<(Vec<u32>, i64)>) {
        let VideoOptions { size, fps, longest, .. } = self.options;
        let start = self.pause.start();
        *self.start.lock().unwrap() = Some(start);
        let mut frame = -1;
        // Who stops at once still gets one picture. Without any there would be no video.
        let never = AtomicBool::new(false);
        while frame < 0 || !self.stop.load(Ordering::Relaxed) && self.pause.active(start) < longest {
            self.pause.wait_until(start, Duration::from_secs_f64((frame + 1) as f64 / f64::from(fps)), &self.stop, &mut || frames.keep_up());
            let Some(mut pixels) = self.buffers.take(if frame < 0 { &never } else { &self.stop }) else { break };
            pixels.resize(size.pixels(), 0);
            frame = frame_number(self.pause.active(start), frame, fps);
            if frames.take(&mut pixels).is_err() {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                self.buffers.give(pixels);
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
            let _ = send.send((pixels, frame));
        }
        // Before the channel closes: the last picture lasts until then.
        *self.recorded.lock().unwrap() = self.pause.active(start);
        // Its light goes out now, not when the file is ready.
        *self.camera.lock().unwrap() = None;
    }

    /// As `take_frames`, for pictures that are read a moment after they were taken.
    fn take_converted(&self, frames: &mut dyn ConvertedFrames, send: mpsc::Sender<(Vec<u32>, i64)>) {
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
    fn hand_over(&self, frames: &mut dyn ConvertedFrames, wait: Wait, send: &mpsc::Sender<(Vec<u32>, i64)>) -> bool {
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
            Some(frame) => _ = send.send((pixels, frame)),
            None => self.buffers.give(pixels),
        }
        frame.is_some()
    }

    /// Next to the taking of pictures, so neither waits for the other.
    fn encode(&self, input: ChildStdin, frames: mpsc::Receiver<(Vec<u32>, i64)>) {
        if let Err(error) = self.write_frames(input, &frames) {
            // FFmpeg is gone, for example because the disk is full. Nothing more would be kept, so the recording stops.
            (self.report)(Event::Log("recording.encoder-write", &error.to_string()));
            self.stop.store(true, Ordering::Relaxed);
            for (pixels, _) in frames {
                self.buffers.give(pixels);
            }
        }
    }

    fn write_frames(&self, input: impl Write, frames: &mpsc::Receiver<(Vec<u32>, i64)>) -> std::io::Result<()> {
        let fps = self.options.fps;
        let at = |frame: i64| Duration::from_secs_f64(frame as f64 / f64::from(fps));
        let mut writer = TimedFrameWriter::new(input, self.options.size, fps, self.nv12)?;
        let length = if self.nv12 { nv12::length(self.options.size) } else { self.options.size.pixels() * 4 };
        let mut last: Option<(Vec<u32>, i64)> = None;
        for (pixels, frame) in frames {
            if last.as_ref().is_some_and(|(sent, sent_frame)| !needs_sending(&pixels, frame, sent, *sent_frame, fps)) {
                self.buffers.give(pixels);
                continue;
            }
            writer.write(&crate::bytes(&pixels)[..length], at(frame))?;
            if let Some((sent, _)) = last.replace((pixels, frame)) {
                self.buffers.give(sent);
            }
        }
        if let Some((pixels, frame)) = last {
            let end = expected_frames(*self.recorded.lock().unwrap(), fps) - 1;
            if end > frame {
                writer.write(&crate::bytes(&pixels)[..length], at(end))?;
            }
        }
        Ok(())
    }

    fn listen(self: &Arc<Self>, mut source: Box<dyn SoundSource>, format: SoundFormat, path: PathBuf, lost: &'static str) -> Option<Track> {
        if self.stop.load(Ordering::Relaxed) {
            return None;
        }
        let mut begin = || {
            let file = Arc::new(Mutex::new(Some(RecordedSound::create(&path, format)?)));
            let (shared, to) = (self.clone(), file.clone());
            let mut has_failed = false;
            let hear = move |heard: Heard| {
                let result = match heard {
                    Heard::Piece(piece) => {
                        // Nothing to keep in step with until the picture has started.
                        let start = *shared.start.lock().unwrap();
                        let Some(start) = start.filter(|_| !shared.pause.is_paused()) else { return };
                        let recorded = shared.pause.active(start);
                        to.lock().unwrap().as_mut().map_or(Ok(()), |file| file.write(piece, recorded)).map_err(|error| error.to_string())
                    }
                    Heard::Stopped(_) if shared.stop.load(Ordering::Relaxed) => Ok(()),
                    Heard::Stopped(reason) => Err(reason.to_owned()),
                };
                if let (Err(reason), false) = (result, has_failed) {
                    has_failed = true;
                    (shared.report)(Event::Log("recording.audio-write", &reason));
                    (shared.report)(Event::Lost(lost));
                }
            };
            source.start(format, Box::new(hear))?;
            Ok::<_, Error>(file)
        };
        match begin() {
            Ok(file) => Some(Track { source, file, path }),
            Err(error) => {
                (self.report)(Event::Log("recording.audio-start", &error.to_string()));
                (self.report)(Event::Lost(lost));
                delete(&path, "sound that did not start", &self.report);
                None
            }
        }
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
