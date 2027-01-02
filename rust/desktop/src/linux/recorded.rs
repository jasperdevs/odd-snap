//! Pictures and sound for recordings.

use super::portal::Screencast;
use super::pulse::{self, Direction, Format, Stream};
use super::{bus, is_wayland, kde, own_folder, portal, programs, screen, x};
use crate::plain::gstreamer;
use crate::recorded::Device;
use oddsnap_core::geometry::Rect;
use oddsnap_recording::camera::{device_input, FfmpegCamera};
use oddsnap_recording::ffmpeg::Finder;
use oddsnap_recording::sound::SoundFormat;
use oddsnap_recording::source::{FrameSource, Heard, OpenCamera, OpenFrames, SoundSource};
use oddsnap_recording::{Error, Report, Result};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the user allowed before the recording starts, or why not.
static SHARED: Mutex<Option<std::result::Result<Screencast, String>>> = Mutex::new(None);

fn shared() -> Option<std::result::Result<Screencast, String>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn permission_file() -> PathBuf {
    own_folder().join("screencast-permission")
}

fn gstreamer_program() -> Option<PathBuf> {
    programs::find("gst-launch-1.0")
}

fn ask(pointer: bool) -> std::result::Result<Screencast, String> {
    if gstreamer_program().is_none() {
        return Err("Recording on Wayland needs GStreamer. Install the packages gstreamer1.0-tools and gstreamer1.0-pipewire with the software manager of your system and try again.".into());
    }
    if bus::session().is_none() {
        return Err("Recording needs the desktop portal of your system.".into());
    }
    let known = std::fs::read_to_string(permission_file()).ok();
    let (cast, next) = portal::open_screencast(pointer, known).ok_or("The desktop did not let OddSnap record the screen.")?;
    if let Some(next) = next {
        let written = std::fs::create_dir_all(own_folder()).and_then(|()| std::fs::write(permission_file(), next));
        if let Err(error) = written {
            super::log("permission to record", error);
        }
    }
    Ok(cast)
}

pub fn prepare(pointer: bool) -> std::result::Result<(), String> {
    cancel();
    if is_wayland() && (!kde::gives_pictures() || gstreamer_program().is_some()) {
        let answer = ask(pointer);
        // KDE has another way.
        let problem = answer.as_ref().err().filter(|_| !kde::gives_pictures()).cloned();
        if let Some(problem) = problem {
            return Err(problem);
        }
        *SHARED.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
    }
    Ok(())
}

pub fn cancel() {
    drop(shared());
}

pub fn screen(area: Rect, pointer: bool, _compatible: bool, _report: Report) -> (OpenFrames, bool) {
    if !is_wayland() {
        return (Box::new(move || Ok(Box::new(ScreenOfX { area }))), false);
    }
    (Box::new(move || open_wayland(area, pointer)), true)
}

struct ScreenOfX {
    area: Rect,
}

impl FrameSource for ScreenOfX {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        screen::read_screen(self.area, pixels).map_err(Error::new)
    }
}

fn open_wayland(area: Rect, pointer: bool) -> Result<Box<dyn FrameSource>> {
    let has_pictures = kde::gives_pictures();
    let of_kde = || has_pictures.then(|| PicturesOfKde::open(area, pointer)).flatten();
    if gstreamer_program().is_none() {
        if let Some(pictures) = of_kde() {
            return Ok(Box::new(pictures));
        }
    }
    let cast = shared().unwrap_or_else(|| ask(pointer)).map_err(Error::new)?;
    // KDE has another way, so it does not have to wait that long.
    let patience = Duration::from_secs(if has_pictures { 3 } else { 8 });
    match PipeWire::open(cast, area, patience) {
        Ok(stream) => Ok(Box::new(stream)),
        Err(problem) => match of_kde() {
            Some(pictures) => {
                super::log("recording", problem);
                Ok(Box::new(pictures))
            }
            None => Err(Error::new(problem)),
        },
    }
}

/// One picture after another, for a KDE without GStreamer.
struct PicturesOfKde {
    area: Rect,
    pointer: bool,
}

impl PicturesOfKde {
    fn open(area: Rect, pointer: bool) -> Option<Self> {
        kde::picture(area, pointer).map(|_| Self { area, pointer })
    }
}

impl FrameSource for PicturesOfKde {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        let picture = kde::picture(self.area, self.pointer).ok_or_else(|| Error::new("The screen could not be read."))?;
        pixels.copy_from_slice(&picture.pixels);
        Ok(())
    }
}

#[derive(Default)]
struct Newest {
    /// None until the first one is there.
    picture: Option<Vec<u8>>,
    has_ended: bool,
}

/// The screen of a Wayland desktop. GStreamer, which GNOME and KDE record the screen with themselves, reads it from
/// PipeWire and passes on the pictures as plain pixels.
struct PipeWire {
    process: Child,
    newest: Arc<(Mutex<Newest>, Condvar)>,
    area: Rect,
    visible: Rect,
    _cast: Screencast,
}

impl Drop for PipeWire {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl PipeWire {
    fn open(cast: Screencast, area: Rect, patience: Duration) -> std::result::Result<Self, String> {
        let program = gstreamer_program().ok_or("Recording on Wayland needs GStreamer.")?;
        let monitors = x::any().map(|x| x.monitor_areas()).unwrap_or_default();
        let Some(parts) = gstreamer::parts(&cast.monitors, area, &monitors) else {
            let _ = std::fs::remove_file(permission_file()); // so that it asks again
            return Err("The desktop shares another monitor than the one you selected. Try again, and choose this one too when it asks.".into());
        };
        let (visible, corners) = (gstreamer::visible(&parts), gstreamer::corners(&parts));
        // The program gets the connection to PipeWire as an open file. Copies made by dup stay open in it.
        // SAFETY: the file is open, and the copy is ours.
        let copy = unsafe {
            let copy = libc::dup(cast.remote.as_raw_fd());
            if copy < 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            OwnedFd::from_raw_fd(copy)
        };
        let mut command = Command::new(program);
        command.args(gstreamer::steps(copy.as_raw_fd(), &parts)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut process = command.spawn().map_err(|error| error.to_string())?;
        drop(copy);
        let newest: Arc<(Mutex<Newest>, Condvar)> = Arc::default();
        let (output, errors) = (process.stdout.take(), process.stderr.take());
        let stream = Self { process, newest: newest.clone(), area, visible, _cast: cast };
        let problems = Arc::new(Mutex::new(String::new()));
        if let Some(mut errors) = errors {
            let problems = problems.clone();
            std::thread::spawn(move || {
                let mut piece = [0; 1024];
                while let Some(length) = errors.read(&mut piece).ok().filter(|length| *length > 0) {
                    problems.lock().unwrap_or_else(PoisonError::into_inner).push_str(&String::from_utf8_lossy(&piece[..length]));
                }
            });
        }
        if let Some(mut output) = output {
            let size = visible.w as usize * visible.h as usize * 4;
            std::thread::spawn(move || {
                let mut next = vec![0; size];
                while output.read_exact(&mut next).is_ok() {
                    if gstreamer::has_all(&next, &corners) {
                        let old = newest.0.lock().unwrap_or_else(PoisonError::into_inner).picture.replace(next);
                        next = old.unwrap_or_else(|| vec![0; size]);
                        newest.1.notify_all();
                    }
                }
                newest.0.lock().unwrap_or_else(PoisonError::into_inner).has_ended = true;
                newest.1.notify_all();
            });
        }
        let end = Instant::now() + patience;
        let mut state = stream.newest.0.lock().unwrap_or_else(PoisonError::into_inner);
        while state.picture.is_none() && !state.has_ended && Instant::now() < end {
            state = stream.newest.1.wait_timeout(state, end.saturating_duration_since(Instant::now())).unwrap_or_else(PoisonError::into_inner).0;
        }
        let works = state.picture.is_some() && !state.has_ended;
        drop(state);
        if works {
            return Ok(stream);
        }
        drop(stream);
        let problems = problems.lock().unwrap_or_else(PoisonError::into_inner);
        Err(format!("The screen could not be recorded. {}", problems.trim()).trim_end().to_owned())
    }
}

impl FrameSource for PipeWire {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        let state = self.newest.0.lock().unwrap_or_else(PoisonError::into_inner);
        if state.has_ended {
            return Err(Error::new("The desktop stopped sharing the screen."));
        }
        let Some(picture) = &state.picture else { return Ok(()) };
        let start = ((self.visible.y - self.area.y) * self.area.w + self.visible.x - self.area.x) as usize;
        let (wide, width) = (self.area.w as usize, self.visible.w as usize);
        if self.visible != self.area {
            pixels.fill(0xFF00_0000);
        }
        for (to, from) in pixels[start..].chunks_mut(wide).zip(picture.chunks_exact(width * 4)) {
            for (to, from) in to.iter_mut().zip(from.chunks_exact(4)) {
                *to = u32::from_le_bytes([from[0], from[1], from[2], 255]);
            }
        }
        Ok(())
    }
}

pub fn microphones() -> Vec<Device> {
    pulse::devices(true)
}

pub fn speakers() -> Vec<Device> {
    pulse::devices(false)
}

pub fn microphone(device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(Listener { device, hears: Arc::default() })
}

pub fn desktop_sound(device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(Listener { device: Some(device.unwrap_or("@DEFAULT_MONITOR@".into())), hears: Arc::default() })
}

type Hear = Box<dyn FnMut(Heard) + Send>;

const SOUND_OPENS: Duration = Duration::from_secs(4);

struct Listener {
    device: Option<String>,
    /// Empty once it stopped.
    hears: Arc<Mutex<Option<Hear>>>,
}

impl SoundSource for Listener {
    fn start(&mut self, format: SoundFormat, hear: Hear) -> Result<()> {
        self.stop();
        let about = Format { rate: format.rate, channels: format.channels };
        let device = self.device.clone();
        self.hears = Arc::new(Mutex::new(Some(hear)));
        let hears = self.hears.clone();
        let (opened, is_open) = mpsc::sync_channel(1);
        // Nobody waits for it at the end: a speaker that plays nothing can have nothing to read for a long time.
        std::thread::Builder::new().name("sound".into()).spawn(move || {
            let mut stream = match Stream::open(Direction::Record, about, device.as_deref()) {
                Ok(stream) => stream,
                Err(why) => {
                    let _ = opened.send(Err(why));
                    return;
                }
            };
            let _ = opened.send(Ok(()));
            let mut piece = vec![0; (format.bytes_per_second() / 50 / format.block() * format.block()) as usize];
            loop {
                let read = stream.read(&mut piece);
                let mut hears = hears.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(hear) = hears.as_mut() else { return };
                match read {
                    Ok(()) => hear(Heard::Piece(&piece)),
                    Err(why) => {
                        hear(Heard::Stopped(&why));
                        return;
                    }
                }
            }
        })?;
        // A sound server that hangs answers after half a minute, and a recording that is stopped would wait for it.
        let result = is_open.recv_timeout(SOUND_OPENS).unwrap_or_else(|_| Err("The sound server does not answer.".into()));
        if result.is_err() {
            self.stop();
        }
        result.map_err(Error::new)
    }

    fn stop(&mut self) {
        self.hears.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn cameras() -> Result<Vec<Device>> {
    let Ok(folder) = std::fs::read_dir("/sys/class/video4linux") else { return Ok(Vec::new()) };
    let mut all: Vec<PathBuf> = folder.flatten().map(|entry| entry.path()).collect();
    all.sort();
    // One camera can have several of these. Only the first gives pictures.
    let is_first = |folder: &PathBuf| std::fs::read_to_string(folder.join("index")).map_or(true, |index| index.trim() == "0");
    let one = |folder: PathBuf| {
        let id = format!("/dev/{}", folder.file_name()?.to_string_lossy());
        let name = std::fs::read_to_string(folder.join("name")).map_or_else(|_| id.clone(), |name| name.trim().to_owned());
        Some(Device { id, name })
    };
    Ok(all.into_iter().filter(is_first).filter_map(one).collect())
}

pub fn camera(device: Option<String>) -> OpenCamera {
    Box::new(move || {
        let all = cameras()?;
        // The chosen one can be unplugged.
        let chosen = all.iter().find(|camera| Some(&camera.id) == device.as_ref()).or(all.first());
        let chosen = chosen.ok_or_else(|| Error::new("No camera was found."))?;
        let ffmpeg = Finder::new(vec![own_folder()]).find().ok_or_else(|| Error::new("This needs FFmpeg."))?;
        Ok(Box::new(FfmpegCamera::start(&ffmpeg, device_input(&chosen.id, false))?))
    })
}
