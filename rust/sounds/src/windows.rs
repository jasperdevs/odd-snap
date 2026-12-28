//! Playing with the sound calls of Windows, and reading files with Media Foundation.

use crate::sound::RATE;
use crate::{is_silent, Error, Result, Sound, System};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

/// The clock is ahead of the sound, most of all with Bluetooth.
const LATE: Duration = Duration::from_millis(400);
const LOOK_AGAIN: Duration = Duration::from_millis(10);

pub struct Windows;

/// Windows reads the sound from memory while it plays, so it is stopped before that memory goes.
struct Playing {
    _file: Vec<u8>,
}

impl Drop for Playing {
    fn drop(&mut self) {
        // SAFETY: without a sound it only stops the one that plays, and returns after that.
        let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0)) };
    }
}

impl System for Windows {
    fn play(&self, sound: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()> {
        // The tests of this package never reach the speakers, whatever they call.
        if cfg!(test) || is_silent() {
            return Ok(());
        }
        let file = sound.to_wav();
        let start = PCWSTR(file.as_ptr().cast());
        let _playing = Playing { _file: file };
        // SAFETY: a whole WAV file, which stays where it is until `_playing` is dropped.
        if !unsafe { PlaySoundW(start, None, SND_ASYNC | SND_NODEFAULT | SND_MEMORY) }.as_bool() {
            // No speakers: nothing the user has to know.
            return Ok(());
        }
        let (since, end) = (Instant::now(), sound.length() + LATE);
        while since.elapsed() < end && !enough(since.elapsed()) {
            std::thread::sleep(LOOK_AGAIN);
        }
        Ok(())
    }

    fn read(&self, path: &Path, longest: Duration) -> Result<Sound> {
        let _media = Media::new()?;
        read(path, longest).map_err(|error| Error::new(error.to_string()))
    }
}

/// Until it is dropped, COM and Media Foundation work on this thread.
struct Media {
    com: bool,
}

impl Media {
    fn new() -> Result<Self> {
        // SAFETY: undone on the same thread, and only when it worked.
        let media = Self { com: unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok() };
        // SAFETY: a plain call. Windows counts how often it is started and stopped.
        if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) } {
            if media.com {
                // SAFETY: as above.
                unsafe { CoUninitialize() };
            }
            std::mem::forget(media);
            return Err(Error::new(error.to_string()));
        }
        Ok(media)
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        // SAFETY: both were started by `new`.
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

fn read(path: &Path, longest: Duration) -> windows::core::Result<Sound> {
    const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    // SAFETY: the objects are used on this thread only, and the samples are copied while their memory is locked.
    unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path), None)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(AUDIO, true)?;
        let channels = reader.GetNativeMediaType(AUDIO, 0)?.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.clamp(1, 2);

        // It puts what is needed between the file and this: a decoder, and one that changes the rate.
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        for (what, number) in [
            (&MF_MT_AUDIO_NUM_CHANNELS, channels),
            (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE),
            (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16),
            (&MF_MT_AUDIO_BLOCK_ALIGNMENT, channels * 2),
            (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, channels * 2 * RATE),
        ] {
            wanted.SetUINT32(what, number)?;
        }
        reader.SetCurrentMediaType(AUDIO, None, &wanted)?;

        let most = (longest.as_secs_f64() * f64::from(RATE * channels)) as usize;
        let mut samples: Vec<i16> = Vec::new();
        while samples.len() < most {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(AUDIO, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut start, mut length) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut start, None, Some(&mut length))?;
                let bytes = if length == 0 { &[] } else { std::slice::from_raw_parts(start, length as usize) };
                samples.extend(bytes.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])));
                buffer.Unlock()?;
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 {
                break;
            }
        }
        Ok(Sound { rate: RATE, channels: channels as u16, samples })
    }
}
