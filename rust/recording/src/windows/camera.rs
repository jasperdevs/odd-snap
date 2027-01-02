//! Reads a camera with the part of Windows that shares it with other apps.

use crate::camera::{Camera, FIRST_PICTURE};
use crate::windows::sound::Device;
use crate::{Error, Result, Size};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING};
use windows::Devices::Enumeration::{DeviceClass, DeviceInformation};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Capture::Frames::{
    MediaFrameArrivedEventArgs, MediaFrameReader, MediaFrameReaderAcquisitionMode, MediaFrameReaderStartStatus, MediaFrameSourceKind,
};
use windows::Media::Capture::{
    MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference, MediaCaptureSharingMode, MediaStreamType,
    StreamingCaptureMode,
};
use windows::Media::MediaProperties::MediaEncodingSubtypes;
use windows::Win32::System::WinRT::IMemoryBufferByteAccess;

pub fn cameras() -> Result<Vec<Device>> {
    let mut found = Vec::new();
    for device in DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture)?.join()? {
        if device.IsEnabled()? {
            found.push(Device { id: device.Id()?.to_string(), name: device.Name()?.to_string() });
        }
    }
    Ok(found)
}

type Newest = Arc<Mutex<(Vec<u32>, Size)>>;

pub struct WindowsCamera {
    capture: MediaCapture,
    reader: MediaFrameReader,
    arrived: i64,
    newest: Newest,
}

// SAFETY: Windows allows both of these objects to be used from any thread.
unsafe impl Send for WindowsCamera {}

impl WindowsCamera {
    /// Takes the first camera when none was chosen. This can take a few seconds.
    pub fn open(device: Option<&str>) -> Result<Self> {
        let id = match device {
            Some(id) => id.to_owned(),
            None => cameras()?.into_iter().next().ok_or_else(|| Error::new("No camera was found."))?.id,
        };
        let settings = MediaCaptureInitializationSettings::new()?;
        settings.SetVideoDeviceId(&HSTRING::from(id))?;
        settings.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
        settings.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
        settings.SetSharingMode(MediaCaptureSharingMode::SharedReadOnly)?;
        let capture = MediaCapture::new()?;
        capture.InitializeWithSettingsAsync(&settings)?.join()?;

        let mut chosen = None;
        for pair in capture.FrameSources()? {
            let source = pair.Value()?;
            let info = source.Info()?;
            if info.SourceKind()? == MediaFrameSourceKind::Color {
                let is_best = info.MediaStreamType()? == MediaStreamType::VideoRecord;
                if chosen.is_none() || is_best {
                    chosen = Some(source);
                }
                if is_best {
                    break;
                }
            }
        }
        let source = chosen.ok_or_else(|| Error::new("The camera has no color video stream."))?;
        // In the colors of a recording, so nothing has to be changed afterwards.
        let reader = capture.CreateFrameReaderWithSubtypeAsync(&source, &MediaEncodingSubtypes::Bgra8()?)?.join()?;
        reader.SetAcquisitionMode(MediaFrameReaderAcquisitionMode::Realtime)?;
        let newest = Newest::default();
        let to = newest.clone();
        let arrived = reader.FrameArrived(&TypedEventHandler::<MediaFrameReader, MediaFrameArrivedEventArgs>::new(move |reader, _| {
            if let Some(reader) = &*reader {
                // One bad picture does not matter. The next one comes soon.
                let _ = keep(reader, &to);
            }
            Ok(())
        }))?;
        let camera = Self { capture, reader, arrived, newest };
        match camera.reader.StartAsync()?.join()? {
            MediaFrameReaderStartStatus::Success => {}
            status => return Err(Error::new(format!("The camera could not start ({}).", status.0))),
        }
        // Windows also says yes for one that then never gives a picture.
        let end = Instant::now() + FIRST_PICTURE;
        while camera.newest.lock().unwrap().1.is_empty() {
            if Instant::now() > end {
                return Err(Error::new("The camera gave no picture."));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(camera)
    }
}

fn keep(reader: &MediaFrameReader, newest: &Newest) -> Result<()> {
    let frame = reader.TryAcquireLatestFrame()?;
    let mut bitmap = frame.VideoMediaFrame()?.SoftwareBitmap()?;
    if bitmap.BitmapPixelFormat()? != BitmapPixelFormat::Bgra8 {
        bitmap = SoftwareBitmap::ConvertWithAlpha(&bitmap, BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore)?;
    }
    let size = Size::new(bitmap.PixelWidth()?, bitmap.PixelHeight()?);
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::Read)?;
    let layout = buffer.GetPlaneDescription(0)?;
    let memory = buffer.CreateReference()?;
    let (mut data, mut length) = (std::ptr::null_mut(), 0);
    // SAFETY: the memory is there until the reference is closed below.
    let bytes = unsafe {
        memory.cast::<IMemoryBufferByteAccess>()?.GetBuffer(&mut data, &mut length)?;
        std::slice::from_raw_parts(data, length as usize)
    };
    {
        let mut newest = newest.lock().unwrap();
        newest.0.resize(size.pixels(), 0);
        newest.1 = size;
        let row = size.w as usize * 4;
        for (y, to) in crate::bytes_mut(&mut newest.0).chunks_exact_mut(row.max(1)).enumerate() {
            let start = layout.StartIndex as usize + y * layout.Stride as usize;
            to.copy_from_slice(bytes.get(start..start + row).ok_or_else(|| Error::new("The picture is not complete."))?);
        }
    }
    memory.Close()?;
    buffer.Close()?;
    bitmap.Close()?;
    Ok(frame.Close()?)
}

impl Camera for WindowsCamera {
    fn look(&self, see: &mut dyn FnMut(&[u32], Size)) {
        let newest = self.newest.lock().unwrap();
        if !newest.1.is_empty() {
            see(&newest.0, newest.1);
        }
    }
}

impl Drop for WindowsCamera {
    fn drop(&mut self) {
        let _ = self.reader.RemoveFrameArrived(self.arrived);
        let _ = self.reader.StopAsync().and_then(|stopping| stopping.join());
        let _ = self.reader.Close();
        // Turns off its light.
        let _ = self.capture.Close();
    }
}
