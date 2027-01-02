//! What speakers play and microphones hear.

use crate::sound::SoundFormat;
use crate::source::{Heard, SoundSource};
use crate::{Error, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

/// In units of 100 nanoseconds.
const BUFFER: i64 = 100 * 10_000;
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// Until it is dropped, COM works on this thread.
struct Com(bool);

impl Com {
    fn new() -> Self {
        // SAFETY: undone on the same thread, and only when it worked.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: as above.
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

pub fn microphones() -> Vec<Device> {
    devices(eCapture).unwrap_or_default()
}

pub fn speakers() -> Vec<Device> {
    devices(eRender).unwrap_or_default()
}

fn devices(flow: EDataFlow) -> Result<Vec<Device>> {
    let _com = Com::new();
    // SAFETY: plain calls, and the text is copied before it is freed.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = all.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let id_of = |device: &IMMDevice| {
            let text = device.GetId()?;
            let id = text.to_string();
            CoTaskMemFree(Some(text.0.cast()));
            Ok::<_, windows::core::Error>(id.ok())
        };
        let role = if flow == eRender { eMultimedia } else { eConsole };
        let usual = all.GetDefaultAudioEndpoint(flow, role).ok().and_then(|device| id_of(&device).ok().flatten());
        let mut found = Vec::new();
        for i in 0..list.GetCount()? {
            let device = list.Item(i)?;
            let id = id_of(&device)?;
            let name = device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
            found.extend(id.map(|id| Device { id, name }));
        }
        // It is the one that is recorded when none is chosen, or when the chosen one is gone. The settings show the first then.
        found.sort_by_key(|device| Some(&device.id) != usual.as_ref());
        Ok(found)
    }
}

/// Listens on a thread of its own.
pub struct Listener {
    /// None for the usual device, which is also taken when this one is not plugged in.
    device: Option<String>,
    speakers: bool,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn microphone(device: Option<String>) -> Self {
        Self::new(device, false)
    }

    /// Hears what is played, without playing anything itself.
    pub fn desktop(device: Option<String>) -> Self {
        Self::new(device, true)
    }

    fn new(device: Option<String>, speakers: bool) -> Self {
        Self { device, speakers, stop: Arc::default(), thread: None }
    }
}

impl SoundSource for Listener {
    fn start(&mut self, format: SoundFormat, mut hear: Box<dyn FnMut(Heard) + Send>) -> Result<()> {
        self.stop();
        self.stop = Arc::default();
        let (device, speakers, stop) = (self.device.clone(), self.speakers, self.stop.clone());
        let (ready, is_ready) = mpsc::sync_channel(1);
        self.thread = Some(std::thread::Builder::new().name("RecordingSound".into()).spawn(move || {
            let _com = Com::new();
            let (client, capture) = match open(device.as_deref(), speakers, format) {
                Ok(both) => both,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            let _ = ready.send(Ok(()));
            if let Err(error) = listen(&capture, format, &stop, &mut hear) {
                hear(Heard::Stopped(&error.to_string()));
            }
            // SAFETY: a plain call. It fails when the device is gone, and then there is nothing to stop.
            let _ = unsafe { client.Stop() };
        })?);
        is_ready.recv().unwrap_or_else(|_| Err(Error::new("The audio device stopped.")))
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

fn open(device: Option<&str>, speakers: bool, format: SoundFormat) -> Result<(IAudioClient, IAudioCaptureClient)> {
    // SAFETY: plain calls, with a description of the sound that lives long enough.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let chosen = device.and_then(|id| all.GetDevice(&HSTRING::from(id)).ok());
        let device = match chosen.filter(|device| device.GetState().is_ok_and(|state| state == DEVICE_STATE_ACTIVE)) {
            Some(device) => device,
            None if speakers => all.GetDefaultAudioEndpoint(eRender, eMultimedia)?,
            None => all.GetDefaultAudioEndpoint(eCapture, eConsole)?,
        };
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let wanted = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: format.channels as _,
            nSamplesPerSec: format.rate as _,
            nAvgBytesPerSec: format.bytes_per_second(),
            nBlockAlign: format.block() as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        // Windows changes the sound of the device to what is wanted here.
        let mut flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if speakers {
            flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
        }
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &wanted, None)?;
        let capture = client.GetService()?;
        client.Start()?;
        Ok((client, capture))
    }
}

fn listen(capture: &IAudioCaptureClient, format: SoundFormat, stop: &AtomicBool, hear: &mut dyn FnMut(Heard)) -> Result<()> {
    let mut silence = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        // SAFETY: the data is only used until it is given back.
        while unsafe { capture.GetNextPacketSize() }? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }?;
            let length = frames as usize * format.block() as usize;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                silence.resize(length, 0);
                hear(Heard::Piece(&silence));
            } else {
                hear(Heard::Piece(unsafe { std::slice::from_raw_parts(data, length) }));
            }
            unsafe { capture.ReleaseBuffer(frames) }?;
        }
        std::thread::sleep(LOOK_AGAIN);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a PC with speakers. Plays and keeps nothing.
    #[test]
    #[ignore]
    fn speakers_can_be_heard() {
        println!("{} speakers, {} microphones", speakers().len(), microphones().len());
        assert!(speakers().iter().all(|device| !device.id.is_empty() && !device.name.is_empty()));
        let mut listener = Listener::desktop(Some("not there".into()));
        let (send, receive) = mpsc::channel();
        let hear = move |heard: Heard| {
            let _ = send.send(match heard {
                Heard::Piece(piece) => piece.len(),
                Heard::Stopped(why) => panic!("{why}"),
            });
        };
        listener.start(crate::sound::DESKTOP, Box::new(hear)).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        listener.stop();
        // Windows sends nothing at all while nothing is played.
        println!("{} bytes", receive.try_iter().inspect(|length| assert_eq!(length % 4, 0)).sum::<usize>());
    }
}
