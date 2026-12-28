//! Playing with audio queues, and reading files with what macOS has for that.

use super::kit::url;
use objc2_audio_toolbox::*;
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioStreamBasicDescription};
use objc2_core_foundation::CFURL;
use oddsnap_sounds::sound::RATE;
use oddsnap_sounds::{is_silent, Error, Result, Sound, System};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut, NonNull};
use std::time::{Duration, Instant};

/// The clock is ahead of the sound, most of all with Bluetooth.
const LATE: Duration = Duration::from_millis(400);
const LOOK_AGAIN: Duration = Duration::from_millis(10);

pub struct SystemSounds;

/// Whole numbers of 16 bits, left and right taking turns.
pub fn format(rate: u32, channels: u16) -> AudioStreamBasicDescription {
    /// "lpcm"
    const PLAIN: u32 = 0x6C70_636D;
    /// With a sign, and without gaps.
    const WHOLE: u32 = 4 | 8;
    let block = u32::from(channels) * 2;
    AudioStreamBasicDescription {
        mSampleRate: rate.into(),
        mFormatID: PLAIN,
        mFormatFlags: WHOLE,
        mBytesPerPacket: block,
        mFramesPerPacket: 1,
        mBytesPerFrame: block,
        mChannelsPerFrame: channels.into(),
        mBitsPerChannel: 16,
        mReserved: 0,
    }
}

/// Stops at once and is gone when it is dropped.
pub struct Queue(pub AudioQueueRef);

impl Drop for Queue {
    fn drop(&mut self) {
        // SAFETY: made once and gone once. After this macOS calls nothing for it any more.
        unsafe { AudioQueueDispose(self.0, true) };
    }
}

impl System for SystemSounds {
    fn play(&self, sound: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()> {
        unsafe extern "C-unwind" fn played(_: *mut c_void, _: AudioQueueRef, _: AudioQueueBufferRef) {}
        if is_silent() || sound.samples.is_empty() {
            return Ok(());
        }
        let bytes = size_of_val(&sound.samples[..]);
        let format = format(sound.rate, sound.channels);
        // SAFETY: the buffer is as large as what is copied into it, and macOS frees it with the queue.
        let _queue = unsafe {
            let mut queue = null_mut();
            if AudioQueueNewOutput(NonNull::from(&format), Some(played), null_mut(), None, None, 0, NonNull::from(&mut queue)) != 0 {
                // No speakers: nothing the user has to know.
                return Ok(());
            }
            let queue = Queue(queue);
            let mut buffer: AudioQueueBufferRef = null_mut();
            if AudioQueueAllocateBuffer(queue.0, bytes as u32, NonNull::from(&mut buffer)) != 0 {
                return Err(Error::new("macOS has no room for this sound."));
            }
            sound.samples.as_ptr().copy_to_nonoverlapping((*buffer).mAudioData.as_ptr().cast(), sound.samples.len());
            (*buffer).mAudioDataByteSize = bytes as u32;
            if AudioQueueEnqueueBuffer(queue.0, buffer, 0, null()) != 0 || AudioQueueStart(queue.0, null()) != 0 {
                return Ok(());
            }
            queue
        };
        let (since, end) = (Instant::now(), sound.length() + LATE);
        while since.elapsed() < end && !is_silent() && !enough(since.elapsed()) {
            std::thread::sleep(LOOK_AGAIN);
        }
        Ok(())
    }

    fn read(&self, path: &Path, longest: Duration) -> Result<Sound> {
        let url = url(path).map_err(Error::new)?;
        read(url.as_ref(), longest).map_err(|code| Error::new(format!("macOS cannot read this sound ({code}).")))
    }
}

struct File(ExtAudioFileRef);

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: opened once and closed once.
        unsafe { ExtAudioFileDispose(self.0) };
    }
}

fn checked(code: i32) -> std::result::Result<(), i32> {
    if code == 0 { Ok(()) } else { Err(code) }
}

fn read(url: &CFURL, longest: Duration) -> std::result::Result<Sound, i32> {
    const FRAMES: usize = 1 << 13;
    // SAFETY: every place that macOS writes to is there and as large as it is told.
    unsafe {
        let mut file = null_mut();
        checked(ExtAudioFileOpenURL(url, NonNull::from(&mut file)))?;
        let file = File(file);
        let mut own = std::mem::zeroed::<AudioStreamBasicDescription>();
        let mut size = size_of::<AudioStreamBasicDescription>() as u32;
        checked(ExtAudioFileGetProperty(file.0, kExtAudioFileProperty_FileDataFormat, NonNull::from(&mut size), NonNull::from(&mut own).cast()))?;
        let channels = own.mChannelsPerFrame.clamp(1, 2) as u16;
        // It puts what is needed between the file and this: a decoder, and one that changes the rate.
        let wanted = format(RATE, channels);
        checked(ExtAudioFileSetProperty(file.0, kExtAudioFileProperty_ClientDataFormat, size, NonNull::from(&wanted).cast()))?;
        let most = (longest.as_secs_f64() * f64::from(RATE) * f64::from(channels)) as usize;
        let (mut samples, mut piece) = (Vec::new(), vec![0i16; FRAMES * usize::from(channels)]);
        while samples.len() < most {
            let mut frames = FRAMES as u32;
            let buffer = AudioBuffer { mNumberChannels: channels.into(), mDataByteSize: size_of_val(&piece[..]) as u32, mData: piece.as_mut_ptr().cast() };
            let mut list = AudioBufferList { mNumberBuffers: 1, mBuffers: [buffer] };
            checked(ExtAudioFileRead(file.0, NonNull::from(&mut frames), NonNull::from(&mut list)))?;
            if frames == 0 {
                break;
            }
            samples.extend_from_slice(&piece[..frames as usize * usize::from(channels)]);
        }
        Ok(Sound { rate: RATE, channels, samples })
    }
}
