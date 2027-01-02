use super::capture::{content, parts, Stream};
use super::kit::{data_folder, guarded, locked};
use super::rules::names;
use super::sounds::{format, Queue};
use crate::recorded::Device;
use objc2::rc::autoreleasepool;
use objc2_audio_toolbox::*;
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioBuffer, AudioStreamPacketDescription, AudioTimeStamp};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_media::{CMBlockBuffer, CMSampleBuffer};
use objc2_core_video::*;
use oddsnap_core::geometry::Rect;
use oddsnap_recording::camera::{device_input, FfmpegCamera};
use oddsnap_recording::ffmpeg::Finder;
use oddsnap_recording::sound::SoundFormat;
use oddsnap_recording::source::{FrameSource, Heard, OpenCamera, OpenFrames, SoundSource};
use oddsnap_recording::{Error, Report, Result};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The user allowed all of it when they allowed captures.
pub fn prepare(_pointer: bool) -> std::result::Result<(), String> {
    Ok(())
}

pub fn cancel() {}

// Pictures

const FIRST_PICTURE: Duration = Duration::from_secs(3);

struct Screen {
    newest: Arc<Mutex<Vec<u32>>>,
    /// One for every monitor that shows some of the area.
    streams: Vec<Stream>,
}

impl FrameSource for Screen {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        if let Some(why) = self.streams.iter().find_map(Stream::why_stopped) {
            return Err(Error::new(why));
        }
        let newest = locked(&self.newest);
        let length = pixels.len().min(newest.len());
        pixels[..length].copy_from_slice(&newest[..length]);
        Ok(())
    }
}

pub fn screen(area: Rect, pointer: bool, _compatible: bool, _report: Report) -> (OpenFrames, bool) {
    let open = move || -> Result<Box<dyn FrameSource>> {
        let newest = Arc::new(Mutex::new(vec![0xFF00_0000; area.w as usize * area.h as usize]));
        let (tell, told) = sync_channel(16);
        let parts = autoreleasepool(|_| content().map(|content| parts(&content, area))).map_err(Error::new)?;
        let mut streams = Vec::new();
        for part in &parts {
            let (to, newest, tell, is_first) = (part.to, newest.clone(), tell.clone(), AtomicBool::new(true));
            let received = move |sample: &CMSampleBuffer| {
                // Without a picture it only says that nothing has changed.
                // SAFETY: a plain question.
                if let Some(picture) = unsafe { sample.image_buffer() } {
                    copy(&picture, &mut locked(&newest), area.w, to);
                    if is_first.swap(false, Ordering::SeqCst) {
                        let _ = tell.try_send(());
                    }
                }
            };
            streams.push(autoreleasepool(|_| Stream::of_screen(part, pointer, Box::new(received))).map_err(Error::new)?);
        }
        // Or the recording would begin black. After this long it does begin.
        let end = Instant::now() + FIRST_PICTURE;
        for _ in &streams {
            let _ = told.recv_timeout(end.saturating_duration_since(Instant::now()));
        }
        Ok(Box::new(Screen { newest, streams }))
    };
    (Box::new(open), true)
}

fn copy(picture: &CVPixelBuffer, to: &mut [u32], width: i32, place: Rect) {
    const READ: CVPixelBufferLockFlags = CVPixelBufferLockFlags::ReadOnly;
    // SAFETY: the memory is there while it is locked, and only the rows and columns that it has are read.
    unsafe {
        if CVPixelBufferLockBaseAddress(picture, READ) != 0 {
            return;
        }
        let from = CVPixelBufferGetBaseAddress(picture).cast::<u8>();
        let row = CVPixelBufferGetBytesPerRow(picture);
        let columns = (place.w as usize).min(CVPixelBufferGetWidth(picture));
        for y in 0..(place.h as usize).min(CVPixelBufferGetHeight(picture)) {
            if from.is_null() {
                break;
            }
            let start = (place.y as usize + y) * width as usize + place.x as usize;
            let read = std::slice::from_raw_parts(from.add(y * row).cast::<u32>(), columns);
            for (to, from) in to[start..].iter_mut().zip(read) {
                *to = from | 0xFF00_0000;
            }
        }
        CVPixelBufferUnlockBaseAddress(picture, READ);
    }
}

// Sound

/// Nothing comes for this long only when the device is gone.
const SOUND_PATIENCE: Duration = Duration::from_secs(3);

type Hear = Box<dyn FnMut(Heard) + Send>;

/// Gives on what comes, until nobody sends any more. macOS must not wait for a disk.
fn pass_on(pieces: Receiver<Vec<u8>>, mut hear: Hear, stopped: &'static str) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("RecordingSound".into()).spawn(move || loop {
        match pieces.recv_timeout(SOUND_PATIENCE) {
            Ok(piece) => hear(Heard::Piece(&piece)),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                hear(Heard::Stopped(stopped));
                break;
            }
        }
    })
}

/// In this order: first nothing more comes, then nobody waits for it.
struct Running<S> {
    source: Option<S>,
    thread: Option<JoinHandle<()>>,
}

impl<S> Drop for Running<S> {
    fn drop(&mut self) {
        self.source = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Desktop(Option<Running<Stream>>);

impl SoundSource for Desktop {
    fn start(&mut self, format: SoundFormat, hear: Hear) -> Result<()> {
        let (send, pieces) = channel();
        let send = Mutex::new(send);
        let received = move |sample: &CMSampleBuffer| {
            if let Some(piece) = samples_of(sample, format.channels) {
                let _ = locked(&send).send(piece);
            }
        };
        let source = autoreleasepool(|_| Stream::of_sound(format.rate, Box::new(received))).map_err(Error::new)?;
        self.0 = Some(Running { source: Some(source), thread: Some(pass_on(pieces, hear, "The sound of the Mac stopped.")?) });
        Ok(())
    }

    fn stop(&mut self) {
        self.0 = None;
    }
}

/// Left and right each on their own.
#[repr(C)]
struct TwoBuffers {
    count: u32,
    buffers: [AudioBuffer; 2],
}

fn samples_of(sample: &CMSampleBuffer, channels: u16) -> Option<Vec<u8>> {
    let nothing = || AudioBuffer { mNumberChannels: 0, mDataByteSize: 0, mData: null_mut() };
    let mut both = TwoBuffers { count: 0, buffers: [nothing(), nothing()] };
    let mut memory: *mut CMBlockBuffer = null_mut();
    // SAFETY: there is room for two, and what they point to is there as long as `memory` is kept.
    unsafe {
        let done = sample.audio_buffer_list_with_retained_block_buffer(null_mut(), (&raw mut both).cast(), size_of::<TwoBuffers>(), None, None, 0, &mut memory);
        let _memory = CFRetained::from_raw(NonNull::new(memory)?);
        let read = |buffer: &AudioBuffer| {
            let length = buffer.mDataByteSize as usize / size_of::<f32>();
            if buffer.mData.is_null() { &[][..] } else { std::slice::from_raw_parts(buffer.mData.cast::<f32>(), length) }
        };
        let left = read(&both.buffers[0]);
        let right = if both.count > 1 { read(&both.buffers[1]) } else { left };
        (done == 0 && !left.is_empty()).then(|| names::samples(left, right, channels))
    }
}

pub fn desktop_sound(_device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(Desktop(None))
}

/// The queue first: after that macOS calls nothing for it any more, and what it calls with can go.
struct Input {
    queue: Option<Queue>,
    send: *mut Sender<Vec<u8>>,
}
// SAFETY: it is only stopped, which every thread may do.
unsafe impl Send for Input {}

impl Drop for Input {
    fn drop(&mut self) {
        self.queue = None;
        // SAFETY: made by `Box::into_raw`, and nobody else has it now.
        drop(unsafe { Box::from_raw(self.send) });
    }
}

struct Microphone {
    device: Option<String>,
    running: Option<Running<Input>>,
}

/// Parts of a second in each of so many buffers, so there is always one to fill.
const BUFFERS: u32 = 4;
const PARTS: u32 = 50;

unsafe extern "C-unwind" fn heard(send: *mut c_void, queue: AudioQueueRef, buffer: AudioQueueBufferRef, _: NonNull<AudioTimeStamp>, _: u32, _: *const AudioStreamPacketDescription) {
    guarded((), || {
        let sound = &*buffer;
        let piece = std::slice::from_raw_parts(sound.mAudioData.as_ptr().cast::<u8>(), sound.mAudioDataByteSize as usize);
        let _ = (*send.cast::<Sender<Vec<u8>>>()).send(piece.to_vec());
    });
    AudioQueueEnqueueBuffer(queue, buffer, 0, null());
}

impl SoundSource for Microphone {
    fn start(&mut self, wanted: SoundFormat, hear: Hear) -> Result<()> {
        let checked = |code: i32| if code == 0 { Ok(()) } else { Err(Error::new(format!("The microphone could not be used ({code})."))) };
        let (send, pieces) = channel();
        let mut input = Input { queue: None, send: Box::into_raw(Box::new(send)) };
        let format = format(wanted.rate, wanted.channels);
        // SAFETY: what macOS calls with stays until the queue is gone, and every place that it writes to is there.
        unsafe {
            let mut queue = null_mut();
            checked(AudioQueueNewInput(NonNull::from(&format), Some(heard), input.send.cast(), None, None, 0, NonNull::from(&mut queue)))?;
            input.queue = Some(Queue(queue));
            if let Some(device) = &self.device {
                let name = CFString::from_str(device);
                let name: *const CFString = &*name;
                checked(AudioQueueSetProperty(queue, kAudioQueueProperty_CurrentDevice, NonNull::from(&name).cast(), size_of::<*const CFString>() as u32))?;
            }
            for _ in 0..BUFFERS {
                let mut buffer = null_mut();
                checked(AudioQueueAllocateBuffer(queue, wanted.bytes_per_second() / PARTS, NonNull::from(&mut buffer)))?;
                checked(AudioQueueEnqueueBuffer(queue, buffer, 0, null()))?;
            }
            checked(AudioQueueStart(queue, null()))?;
        }
        self.running = Some(Running { source: Some(input), thread: Some(pass_on(pieces, hear, "The microphone stopped.")?) });
        Ok(())
    }

    fn stop(&mut self) {
        self.running = None;
    }
}

pub fn microphone(device: Option<String>) -> Box<dyn SoundSource> {
    Box::new(Microphone { device, running: None })
}

/// "dev#", "stm#", "lnam", "uid ", and for everything or only for what comes in.
const DEVICES: u32 = 0x6465_7623;
const STREAMS: u32 = 0x7374_6D23;
const NAME: u32 = 0x6C6E_616D;
/// `dIn `
const USUAL_INPUT: u32 = 0x6449_6E20;
const ID: u32 = 0x7569_6420;
const GLOBAL: u32 = 0x676C_6F62;
const INPUT: u32 = 0x696E_7074;
const SYSTEM: u32 = 1;

fn address(what: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: what, mScope: scope, mElement: 0 }
}

fn size_of_property(object: u32, address: &AudioObjectPropertyAddress) -> u32 {
    let mut size = 0;
    // SAFETY: only a question, with a place for the answer.
    let done = unsafe { AudioObjectGetPropertyDataSize(object, NonNull::from(address), 0, null(), NonNull::from(&mut size)) };
    if done == 0 { size } else { 0 }
}

fn text_of(device: u32, what: u32) -> Option<String> {
    let mut text: *mut CFString = null_mut();
    let mut size = size_of::<*mut CFString>() as u32;
    // SAFETY: there is room for a text, which belongs to who asked.
    unsafe {
        let done = AudioObjectGetPropertyData(device, NonNull::from(&address(what, GLOBAL)), 0, null(), NonNull::from(&mut size), NonNull::from(&mut text).cast());
        NonNull::new(text).filter(|_| done == 0).map(|text| CFRetained::from_raw(text).to_string())
    }
}

pub fn microphones() -> Vec<Device> {
    let all = address(DEVICES, GLOBAL);
    let mut size = size_of_property(SYSTEM, &all);
    let mut devices = vec![0u32; size as usize / size_of::<u32>()];
    if devices.is_empty() {
        return Vec::new();
    }
    // SAFETY: there is as much room as it is told.
    if unsafe { AudioObjectGetPropertyData(SYSTEM, NonNull::from(&all), 0, null(), NonNull::from(&mut size), NonNull::from(&mut devices[..]).cast()) } != 0 {
        return Vec::new();
    }
    devices.truncate(size as usize / size_of::<u32>());
    // The settings show the first one when none is chosen.
    let (mut usual, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: there is room for the number of a device.
    unsafe { AudioObjectGetPropertyData(SYSTEM, NonNull::from(&address(USUAL_INPUT, GLOBAL)), 0, null(), NonNull::from(&mut size), NonNull::from(&mut usual).cast()) };
    devices.sort_by_key(|device| *device != usual);
    let hears = |device: &u32| size_of_property(*device, &address(STREAMS, INPUT)) > 0;
    devices.into_iter().filter(hears).filter_map(|device| {
        let id = text_of(device, ID)?;
        Some(Device { name: text_of(device, NAME).unwrap_or_else(|| id.clone()), id })
    }).collect()
}

/// macOS only gives all sound together.
pub fn speakers() -> Vec<Device> {
    Vec::new()
}

// Camera

fn ffmpeg() -> Result<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|own| Some(own.parent()?.to_owned()));
    let own = beside.into_iter().chain([data_folder()]).collect();
    Finder::new(own).find().ok_or_else(|| Error::new("Video recording needs FFmpeg"))
}

pub fn cameras() -> Result<Vec<Device>> {
    // It always ends with an error, because nothing is read.
    let said = std::process::Command::new(ffmpeg()?).args(["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""]).stdin(std::process::Stdio::null()).output()?;
    let found = names::cameras(&String::from_utf8_lossy(&said.stderr));
    Ok(found.into_iter().map(|name| Device { id: name.clone(), name }).collect())
}

pub fn camera(device: Option<String>) -> OpenCamera {
    Box::new(move || {
        let known = cameras()?;
        // One that was unplugged is not worth losing the recording for.
        let chosen = known.iter().find(|camera| Some(&camera.id) == device.as_ref()).or(known.first());
        let name = &chosen.ok_or_else(|| Error::new("No camera was found."))?.id;
        Ok(Box::new(FfmpegCamera::start(&ffmpeg()?, device_input(name, true))?))
    })
}
