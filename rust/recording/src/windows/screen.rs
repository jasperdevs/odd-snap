//! Pictures of a part of the screen. Windows hands over each new one as it is drawn, which is much faster than copying
//! the screen. Where that does not work, the screen is copied.

use super::converted::Converting;
use super::on_card::Normal;
use crate::source::{ConvertedFrames, FrameSource, OpenFrames};
use crate::{Error, Report, Result, Size};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::light::Mapper;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{factory, IInspectable, Interface, HSTRING};
use windows::Foundation::Metadata::ApiInformation;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess, GraphicsCaptureAccessKind, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

const FIRST_PICTURE: Duration = Duration::from_millis(500);
/// Monitors come and go, and HDR is switched on and off, while a recording runs.
const REFRESH: Duration = Duration::from_secs(1);

/// Tells how bright white is on a monitor with HDR, in multiples of 80 nits, from its name in Windows.
pub type White = fn(&[u16; 32]) -> f32;

pub struct Screen {
    pub(super) area: Rect,
    /// Only copies the screen, for PCs where anything else goes wrong.
    compatible: bool,
    white: White,
    pub(super) report: Report,
    card: Option<Rc<Card>>,
    monitors: Vec<Reader>,
    refreshed: Option<Instant>,
    /// Why the last monitor could not be read. It is tried every second, and said once.
    told: String,
    copy: Option<Copied>,
    /// Pictures stay on the graphics card until they are asked for.
    pub(super) converting: Option<Converting>,
    #[cfg(test)]
    pub(super) made_up: Option<tests::MadeUp>,
    /// Something changed while no picture was taken.
    pub(super) is_unseen: bool,
    _pixels: super::RealPixels,
    _awake: Awake,
}

/// For a recording of this part of the screen.
pub fn open(area: Rect, compatible: bool, white: White, report: Report) -> OpenFrames {
    Box::new(move || {
        let mut screen = Screen::new(area, compatible, white, report);
        screen.refresh();
        Ok(Box::new(screen))
    })
}

/// Whether the graphics card can convert pictures of this part of the screen: it is on one monitor, which can be read
/// without copying the screen, and has even sides.
pub fn can_convert(area: Rect, compatible: bool) -> bool {
    let _pixels = super::RealPixels::new();
    !compatible && crate::nv12::is_even(Size::new(area.w, area.h)) && is_on_one(&find_monitors(area).unwrap_or_default(), area)
}

fn is_on_one(monitors: &[Monitor], area: Rect) -> bool {
    matches!(monitors, [monitor] if monitor.place.intersect(area) == area && (!monitor.is_hdr || GraphicsCaptureSession::IsSupported().unwrap_or(false)))
}

impl FrameSource for Screen {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        let covered = self.update();
        self.copy(covered, pixels)
    }

    fn keep_up(&mut self) {
        self.update();
        // Whoever only wants what changed did not see it.
        self.is_unseen |= self.monitors.iter().any(|monitor| monitor.has_changed);
    }

    fn converted(&mut self) -> Option<&mut dyn ConvertedFrames> {
        if self.converting.is_none() {
            self.prepare_to_convert();
        }
        Some(self)
    }
}

impl Screen {
    pub(super) fn new(area: Rect, compatible: bool, white: White, report: Report) -> Self {
        Self {
            area,
            compatible,
            white,
            report,
            is_unseen: false,
            card: None,
            monitors: Vec::new(),
            refreshed: None,
            told: String::new(),
            copy: None,
            converting: None,
            #[cfg(test)]
            made_up: None,
            _pixels: super::RealPixels::new(),
            _awake: Awake::new(),
        }
    }

    /// Looks for new pictures. Whether the monitors show all of the area: otherwise it has to be copied.
    pub(super) fn update(&mut self) -> bool {
        if self.refreshed.is_none_or(|last| last.elapsed() >= REFRESH) || self.card.as_ref().is_some_and(|card| card.is_lost()) {
            self.refresh();
        }
        let mut covered = 0;
        for monitor in &mut self.monitors {
            monitor.has_changed = false;
            if let Err(error) = monitor.update(self.card.as_deref(), Duration::ZERO) {
                // Locked, another mode, or a secure dialog. An old picture is never kept.
                (self.report)(crate::Event::Log("capture.stream", &error.to_string()));
                monitor.lose();
            }
            if monitor.has_picture {
                covered += monitor.part.w as usize * monitor.part.h as usize;
            }
        }
        covered == self.area.w as usize * self.area.h as usize
    }

    /// Whether `update` found another picture than the one before.
    pub(super) fn has_changed(&self) -> bool {
        self.monitors.iter().any(|monitor| monitor.has_changed)
    }

    /// The picture of the whole area, if there is one on the graphics card. `update` changes it.
    pub(super) fn picture_on_card(&self) -> Option<(Rc<Card>, ID3D11Texture2D)> {
        let [monitor] = &self.monitors[..] else { return None };
        let kept = monitor.kept.as_ref().filter(|_| monitor.has_picture && monitor.part == self.area)?;
        Some((self.card.clone()?, kept.picture.clone()))
    }

    pub(super) fn keep_on_card(&mut self) {
        let Some(card) = &self.card else { return };
        for monitor in self.monitors.iter_mut().filter(|monitor| monitor.kept.is_none()) {
            if let Err(error) = monitor.keep_on_card(card) {
                (self.report)(crate::Event::Log("recording.convert", &error.to_string()));
            }
        }
    }

    pub(super) fn copy(&mut self, covered: bool, pixels: &mut [u32]) -> Result<()> {
        if covered {
            for monitor in &mut self.monitors {
                if let Some(card) = &self.card {
                    monitor.read_kept(card)?;
                }
                monitor.copy_to(pixels, self.area);
            }
            return Ok(());
        }
        #[cfg(test)]
        if self.made_up.is_some() {
            pixels.fill(0xFF00_0000);
            return Ok(());
        }
        if self.copy.is_none() {
            self.copy = Some(Copied::new(Size::new(self.area.w, self.area.h))?);
        }
        self.copy.as_ref().map_or(Ok(()), |copy| copy.take(self.area, pixels))
    }

    pub(super) fn refresh(&mut self) {
        self.refreshed = Some(Instant::now());
        if self.compatible {
            return;
        }
        if self.card.as_ref().is_some_and(|card| card.is_lost()) {
            // The driver was updated or crashed. This one never gives another picture, but a new one does.
            self.monitors.clear();
            self.card = None;
        }
        #[cfg(not(test))]
        let found = find_monitors(self.area).unwrap_or_default();
        #[cfg(test)]
        let found = self.made_up.as_ref().map_or_else(|| find_monitors(self.area).unwrap_or_default(), |made_up| vec![made_up.monitor()]);
        self.monitors.retain(|reader| found.contains(&reader.monitor));
        for monitor in found {
            let white = (self.white)(&monitor.name);
            if let Some(known) = self.monitors.iter_mut().find(|reader| reader.monitor == monitor) {
                known.set_white(white);
                continue;
            }
            let part = monitor.place.intersect(self.area);
            let mut start = || -> Result<Reader> {
                if self.card.is_none() {
                    #[cfg(test)]
                    let kind = if self.made_up.is_some() { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE };
                    #[cfg(not(test))]
                    let kind = D3D_DRIVER_TYPE_HARDWARE;
                    self.card = Some(Rc::new(Card::new(kind)?));
                }
                let card = self.card.as_ref().unwrap();
                #[cfg(test)]
                if let Some(made_up) = &self.made_up {
                    return Reader::with(card, monitor, part, white, Stream::MadeUp(made_up.next.clone()));
                }
                Reader::new(card, monitor, part, white)
            };
            match start() {
                Ok(reader) => self.monitors.push(reader),
                Err(error) => {
                    let why = error.to_string();
                    if self.told != why {
                        (self.report)(crate::Event::Log("capture.stream", &why));
                        self.told = why;
                    }
                }
            }
        }
        if self.converting.is_some() {
            self.keep_on_card();
        }
    }
}

/// Keeps the PC and its screen on, as a video player does.
struct Awake;

impl Awake {
    fn new() -> Self {
        // SAFETY: belongs to this thread, and is undone there.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        Self
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Monitor {
    handle: HMONITOR,
    name: [u16; 32],
    place: Rect,
    /// Or more colors than a normal picture.
    is_hdr: bool,
    is_turned: bool,
}

fn find_monitors(area: Rect) -> Result<Vec<Monitor>> {
    let mut found = Vec::new();
    // SAFETY: plain calls. Asking for one more than there is gives an error, which ends the lists.
    unsafe {
        // A new one each time, because it only knows what was there when it was made.
        let all: IDXGIFactory1 = CreateDXGIFactory1()?;
        for card in (0..).map_while(|i| all.EnumAdapters1(i).ok()) {
            for output in (0..).map_while(|i| card.EnumOutputs(i).ok()) {
                let info = output.GetDesc()?;
                let place = info.DesktopCoordinates;
                let place = Rect::new(place.left, place.top, place.right - place.left, place.bottom - place.top);
                if !info.AttachedToDesktop.as_bool() || place.intersect(area).is_empty() {
                    continue;
                }
                let color = output.cast::<IDXGIOutput6>().and_then(|output| output.GetDesc1()).map(|info| info.ColorSpace);
                found.push(Monitor {
                    handle: info.Monitor,
                    name: info.DeviceName,
                    place,
                    is_hdr: color.is_ok_and(|color| color != DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709),
                    is_turned: !matches!(info.Rotation, DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED),
                });
            }
        }
    }
    Ok(found)
}

pub(super) struct Card {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}

impl Card {
    pub fn new(kind: D3D_DRIVER_TYPE) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
        // SAFETY: both are valid places for the results.
        unsafe {
            D3D11CreateDevice(
                None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&levels), D3D11_SDK_VERSION,
                Some(&mut device), None, Some(&mut context),
            )?;
        }
        let (Some(device), Some(context)) = (device, context) else { return Err(Error::new("The graphics card gave no device.")) };
        // Windows also draws with this device, on a thread of its own.
        // SAFETY: a plain call.
        let _ = unsafe { context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
        Ok(Self { device, context })
    }

    fn is_lost(&self) -> bool {
        // SAFETY: a plain call.
        unsafe { self.device.GetDeviceRemovedReason() }.is_err()
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // Asked to first, the driver frees the memory it read pictures into. Otherwise it keeps that.
        // SAFETY: plain calls.
        unsafe {
            self.context.ClearState();
            self.context.Flush();
            if let Ok(device) = self.device.cast::<IDXGIDevice3>() {
                device.Trim();
            }
        }
    }
}

enum Stream {
    Service(Service),
    /// Desktop duplication, and what it is made from after it was lost.
    Copies(IDXGIOutput1, Option<IDXGIOutputDuplication>),
    #[cfg(test)]
    MadeUp(tests::Next),
}

/// The picture on the graphics card, for one that is not read at once.
struct Kept {
    picture: ID3D11Texture2D,
    readable: ID3D11Texture2D,
    /// For a monitor with HDR.
    normal: Option<Normal>,
    /// The pixels are of an older one.
    is_newer: bool,
}

/// One monitor. Windows only sends a picture when something changed, so the last one is kept.
struct Reader {
    monitor: Monitor,
    part: Rect,
    stream: Stream,
    readable: ID3D11Texture2D,
    mapper: Option<Mapper>,
    pixels: Vec<u32>,
    has_picture: bool,
    has_changed: bool,
    kept: Option<Kept>,
}

impl Reader {
    fn new(card: &Card, monitor: Monitor, part: Rect, white: f32) -> Result<Self> {
        // On Windows 10, and where it is not allowed to leave it out, this service draws a yellow border around the monitor, so there it is only used for HDR.
        let service = GraphicsCaptureSession::IsSupported().unwrap_or(false) && (monitor.is_hdr || Service::can_hide_border());
        let stream = if service {
            Stream::Service(Service::new(&card.device, Of::Monitor(monitor.handle), monitor.is_hdr)?)
        } else if monitor.is_hdr || monitor.is_turned {
            return Err(Error::new("This monitor can only be copied."));
        } else {
            Stream::Copies(find_output(card, monitor.handle)?, None)
        };
        Self::with(card, monitor, part, white, stream)
    }

    fn with(card: &Card, monitor: Monitor, part: Rect, white: f32, stream: Stream) -> Result<Self> {
        let format = if monitor.is_hdr { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM };
        let readable = card.readable(format, Size::new(part.w, part.h))?;
        let mapper = monitor.is_hdr.then(|| Mapper::new(white));
        let pixels = vec![0; part.w as usize * part.h as usize];
        let mut reader = Self { monitor, part, stream, readable, mapper, pixels, has_picture: false, has_changed: false, kept: None };
        reader.update(Some(card), FIRST_PICTURE)?;
        Ok(reader)
    }

    /// From now on pictures stay on the graphics card until they are asked for.
    fn keep_on_card(&mut self, card: &Rc<Card>) -> Result<()> {
        let size = Size::new(self.part.w, self.part.h);
        let normal = self.monitor.is_hdr.then(|| Normal::new(card)).transpose()?;
        let target = if normal.is_some() { D3D11_BIND_RENDER_TARGET } else { D3D11_BIND_FLAG(0) };
        let picture = card.texture(DXGI_FORMAT_B8G8R8A8_UNORM, size, D3D11_BIND_SHADER_RESOURCE | target)?;
        // SAFETY: the pixels are exactly one picture of this size.
        unsafe { card.context.UpdateSubresource(&picture, 0, None, self.pixels.as_ptr().cast(), size.w as u32 * 4, 0) };
        self.kept = Some(Kept { picture, readable: card.readable(DXGI_FORMAT_B8G8R8A8_UNORM, size)?, normal, is_newer: false });
        Ok(())
    }

    fn read_kept(&mut self, card: &Card) -> Result<()> {
        let Some(kept) = self.kept.as_mut().filter(|kept| kept.is_newer && self.has_picture) else { return Ok(()) };
        // SAFETY: both have the same size and kind.
        unsafe { card.context.CopyResource(&kept.readable, &kept.picture) };
        if let Some(memory) = card.map(&kept.readable, true)? {
            memory.copy_rows(crate::bytes_mut(&mut self.pixels), self.part.w as usize * 4);
        }
        kept.is_newer = false;
        Ok(())
    }

    fn set_white(&mut self, white: f32) {
        if self.mapper.as_ref().is_some_and(|mapper| mapper.white() != white) {
            self.mapper = Some(Mapper::new(white));
        }
    }

    fn lose(&mut self) {
        self.has_picture = false;
        if let Stream::Copies(_, copies) = &mut self.stream {
            *copies = None;
        }
    }

    fn update(&mut self, card: Option<&Card>, wait: Duration) -> Result<()> {
        let Some(card) = card else { return Ok(()) };
        match &mut self.stream {
            #[cfg(test)]
            Stream::MadeUp(next) => next.clone()(card).map_or(Ok(()), |texture| self.read(card, &texture)),
            Stream::Service(service) => {
                if let Some(frame) = service.newest(wait) {
                    // SAFETY: the texture is only used until the frame is closed.
                    let result = unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface::<ID3D11Texture2D>() }
                        .map_err(Error::from)
                        .and_then(|texture| self.read(card, &texture));
                    frame.Close()?;
                    result?;
                }
                Ok(())
            }
            Stream::Copies(output, copies) => {
                // SAFETY: plain calls, and every frame is given back.
                unsafe {
                    let copies = match copies {
                        Some(copies) => copies.clone(),
                        None => copies.insert(output.DuplicateOutput(&card.device)?).clone(),
                    };
                    let (mut info, mut picture) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
                    match copies.AcquireNextFrame(wait.as_millis() as u32, &mut info, &mut picture) {
                        Err(error) if error.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(()), // nothing changed
                        result => result?,
                    }
                    // Without this, only the pointer moved, or it is the very first one.
                    let is_new = info.LastPresentTime != 0;
                    let result = match picture {
                        Some(picture) if is_new || !self.has_picture => {
                            let result = picture.cast::<ID3D11Texture2D>().map_err(Error::from).and_then(|texture| self.read(card, &texture));
                            // The very first one can be empty. Until something changes the screen is copied then.
                            if !is_new && self.kept.is_none() && is_black(&self.pixels) {
                                self.has_picture = false;
                            }
                            result
                        }
                        _ => Ok(()),
                    };
                    copies.ReleaseFrame()?;
                    result
                }
            }
        }
    }

    fn read(&mut self, card: &Card, frame: &ID3D11Texture2D) -> Result<()> {
        let (place, part) = (self.monitor.place, self.part);
        let (x, y) = ((part.x - place.x) as u32, (part.y - place.y) as u32);
        let (w, h) = (part.w as usize, part.h as usize);
        // SAFETY: the part lies inside the picture, and the memory is read while it is mapped, row by row as it says.
        unsafe {
            let mut description = D3D11_TEXTURE2D_DESC::default();
            frame.GetDesc(&mut description);
            // Windows describes some monitors with another scale in other pixels. Copying the screen handles those.
            if (description.Width, description.Height) != (place.w as u32, place.h as u32) {
                return Ok(());
            }
            self.has_changed = true;
            if let Some(kept) = &mut self.kept {
                kept.is_newer = true;
                if let (Some(normal), Some(mapper)) = (&kept.normal, &self.mapper) {
                    normal.paint(frame, (x as i32, y as i32), mapper.white(), &kept.picture, Size::new(part.w, part.h))?;
                } else {
                    let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w as u32, bottom: y + h as u32, back: 1 };
                    card.context.CopySubresourceRegion(&kept.picture, 0, 0, 0, 0, frame, 0, Some(&part));
                }
                self.has_picture = true;
                return Ok(());
            }
            let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w as u32, bottom: y + h as u32, back: 1 };
            card.context.CopySubresourceRegion(&self.readable, 0, 0, 0, 0, frame, 0, Some(&part));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            card.context.Map(&self.readable, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let bytes = if self.mapper.is_some() { 8 } else { 4 };
            let memory = std::slice::from_raw_parts(map.pData.cast::<u8>(), map.RowPitch as usize * (h - 1) + w * bytes);
            copy_rows(memory, map.RowPitch as usize, &mut self.pixels, w, self.mapper.as_ref());
            card.context.Unmap(&self.readable, 0);
        }
        self.has_picture = true;
        Ok(())
    }

    fn copy_to(&self, pixels: &mut [u32], area: Rect) {
        let (x, y) = ((self.part.x - area.x) as usize, (self.part.y - area.y) as usize);
        for (row, from) in self.pixels.chunks_exact(self.part.w as usize).enumerate() {
            pixels[(y + row) * area.w as usize + x..][..from.len()].copy_from_slice(from);
        }
    }
}

/// HDR takes much longer to turn into normal colors, so several threads do that.
fn copy_rows(memory: &[u8], pitch: usize, pixels: &mut [u32], width: usize, mapper: Option<&Mapper>) {
    let Some(mapper) = mapper else {
        for (from, to) in memory.chunks(pitch).zip(pixels.chunks_exact_mut(width)) {
            crate::bytes_mut(to).copy_from_slice(&from[..width * 4]);
        }
        return;
    };
    let rows = (pixels.len() / width).div_ceil(4).max(1);
    std::thread::scope(|scope| {
        for (memory, pixels) in memory.chunks(pitch * rows).zip(pixels.chunks_mut(width * rows)) {
            scope.spawn(move || {
                for (from, to) in memory.chunks(pitch).zip(pixels.chunks_exact_mut(width)) {
                    for (from, to) in from.chunks_exact(8).zip(to) {
                        *to = mapper.map([0, 2, 4, 6].map(|i| u16::from_le_bytes([from[i], from[i + 1]])));
                    }
                }
            });
        }
    });
}

fn find_output(card: &Card, monitor: HMONITOR) -> Result<IDXGIOutput1> {
    // SAFETY: plain calls, as in `find_monitors`.
    unsafe {
        let adapter = card.device.cast::<IDXGIDevice>()?.GetAdapter()?;
        for output in (0..).map_while(|i| adapter.EnumOutputs(i).ok()) {
            if output.GetDesc()?.Monitor == monitor {
                return Ok(output.cast()?);
            }
        }
    }
    Err(Error::new("The monitor is not on the graphics card used for recording."))
}

/// One picture of a whole monitor, for one that cannot be read in a faster way. `area` is all of it.
pub fn read_monitor(area: Rect, only_hdr: bool, white: White) -> Result<Vec<u32>> {
    let _pixels = super::RealPixels::new();
    let monitor = find_monitors(area)?.into_iter().find(|monitor| monitor.place == area && (monitor.is_hdr || !only_hdr));
    let monitor = monitor.ok_or_else(|| Error::new("There is no such monitor."))?;
    let reader = Reader::new(&Card::new(D3D_DRIVER_TYPE_HARDWARE)?, monitor, area, white(&monitor.name))?;
    if reader.has_picture { Ok(reader.pixels) } else { Err(Error::new("The monitor gave no picture.")) }
}

fn is_black(pixels: &[u32]) -> bool {
    pixels.iter().all(|pixel| pixel & 0xFF_FFFF == 0)
}

enum Of {
    Monitor(HMONITOR),
    Window(HWND),
}

/// Whether Windows can give a window alone. On Windows 10 it always draws a border around it. On Windows 11 only where
/// `can_hide_border` is false, and then for a moment and not in the picture, which is better than wrong corners.
pub fn can_read_windows() -> bool {
    GraphicsCaptureSession::IsSupported().unwrap_or(false) && Service::has("IsBorderRequired")
}

/// A window without what is behind it, with colors that are multiplied by how solid they are.
///
/// # Safety
/// `device` has to be a living Direct3D 11 device that can share pictures with BGRA. Making one takes longer than the
/// rest of this, so the caller lends its own.
pub unsafe fn read_window(window: *mut std::ffi::c_void, device: *mut std::ffi::c_void) -> Result<Image> {
    let device = ID3D11Device::from_raw_borrowed(&device).ok_or_else(|| Error::new("There is no graphics card."))?;
    let context = device.GetImmediateContext()?;
    // Windows also draws with this device, on a thread of its own.
    let _ = context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    let service = Service::new(device, Of::Window(HWND(window)), false)?;
    let frame = service.newest(Duration::from_millis(400)).ok_or_else(|| Error::new("The window gave no picture."))?;
    // SAFETY: the texture is only used until the frame is closed, and the memory only while it is mapped.
    let picture = unsafe {
        let texture: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let mut description = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut description);
        let (w, h) = (description.Width as usize, description.Height as usize);
        description.Usage = D3D11_USAGE_STAGING;
        description.BindFlags = 0;
        description.MiscFlags = 0;
        description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut readable = None;
        device.CreateTexture2D(&description, None, Some(&mut readable))?;
        let readable = readable.ok_or_else(|| Error::new("The graphics card gave no memory."))?;
        context.CopyResource(&readable, &texture);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&readable, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let memory = std::slice::from_raw_parts(map.pData.cast::<u8>(), map.RowPitch as usize * (h - 1) + w * 4);
        let mut pixels = vec![0; w * h];
        copy_rows(memory, map.RowPitch as usize, &mut pixels, w, None);
        context.Unmap(&readable, 0);
        Image { pixels, width: w as i32, height: h as i32 }
    };
    frame.Close()?;
    Ok(picture)
}

/// The capture service of Windows. It always has the current picture, also when a video draws straight to the screen.
struct Service {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    arrived: Arc<(Mutex<bool>, Condvar)>,
}

impl Service {
    fn has(property: &str) -> bool {
        let session = HSTRING::from("Windows.Graphics.Capture.GraphicsCaptureSession");
        ApiInformation::IsPropertyPresent(&session, &HSTRING::from(property)).unwrap_or(false)
    }

    /// Windows 11 can leave it out, for a program that asked for that before and unless "Screenshot borders" is off in the
    /// privacy settings. It does not say so later: it takes the order and draws the border all the same.
    fn can_hide_border() -> bool {
        static ANSWER: OnceLock<bool> = OnceLock::new();
        *ANSWER.get_or_init(|| {
            if !Self::has("IsBorderRequired") {
                return false;
            }
            let (tell, answer) = mpsc::channel();
            // Elsewhere, so that a Windows that never answers holds nothing up.
            std::thread::spawn(move || {
                let answer = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless).and_then(|asked| asked.join());
                let _ = tell.send(answer.is_ok_and(|answer| answer == AppCapabilityAccessStatus::Allowed));
            });
            answer.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
        })
    }

    fn new(device: &ID3D11Device, of: Of, hdr: bool) -> Result<Self> {
        // SAFETY: plain calls with objects that are alive.
        let (device, item) = unsafe {
            let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            let items = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = match of {
                Of::Monitor(monitor) => items.CreateForMonitor(monitor)?,
                Of::Window(window) => items.CreateForWindow(window)?,
            };
            (device, item)
        };
        let format = if hdr { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, format, 2, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        let arrived = Arc::new((Mutex::new(false), Condvar::new()));
        let service = Self { device, pool, session, arrived };
        let tell = service.arrived.clone();
        service.pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
            *tell.0.lock().unwrap() = true;
            tell.1.notify_all();
            Ok(())
        }))?;
        // The pointer is drawn by OddSnap when it is wanted.
        if Self::has("IsCursorCaptureEnabled") {
            service.session.SetIsCursorCaptureEnabled(false)?;
        }
        if Self::can_hide_border() {
            let _ = service.session.SetIsBorderRequired(false);
        }
        service.session.StartCapture()?;
        Ok(service)
    }

    /// Waits only for the first one.
    fn newest(&self, wait: Duration) -> Option<Direct3D11CaptureFrame> {
        if !wait.is_zero() {
            let _ = self.arrived.1.wait_timeout_while(self.arrived.0.lock().unwrap(), wait, |arrived| !*arrived).unwrap();
        }
        let mut newest: Option<Direct3D11CaptureFrame> = None;
        while let Ok(frame) = self.pool.TryGetNextFrame() {
            if let Some(old) = newest.replace(frame) {
                let _ = old.Close();
            }
        }
        newest
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
        let _ = self.device.Close();
    }
}

/// Copies the screen the usual way. Slower, but it works everywhere.
struct Copied {
    size: Size,
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u32,
}

impl Copied {
    fn new(size: Size) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.w,
                biHeight: -size.h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        // SAFETY: everything is freed by drop.
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let context = CreateCompatibleDC(None);
            let before = SelectObject(context, bitmap.into());
            Ok(Self { size, context, bitmap, before, pixels: pixels.cast() })
        }
    }

    fn take(&self, area: Rect, pixels: &mut [u32]) -> Result<()> {
        // SAFETY: the bitmap has exactly this many pixels, and Windows is done with them after the flush.
        unsafe {
            let screen = GetDC(None);
            let copied = BitBlt(self.context, 0, 0, area.w, area.h, Some(screen), area.x, area.y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(None, screen);
            copied?;
            let _ = GdiFlush();
            pixels.copy_from_slice(std::slice::from_raw_parts(self.pixels, self.size.pixels()));
        }
        Ok(())
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        // SAFETY: made by `new`, and nothing uses them any more.
        unsafe {
            SelectObject(self.context, self.before);
            let _ = DeleteDC(self.context);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub type Next = Rc<dyn Fn(&Card) -> Option<ID3D11Texture2D>>;

    /// A monitor whose pictures a test makes, on a graphics card that is only in memory.
    #[derive(Clone)]
    pub struct MadeUp {
        pub place: Rect,
        pub is_hdr: bool,
        /// None when it is still the same.
        pub next: Next,
    }

    impl MadeUp {
        pub(super) fn monitor(&self) -> Monitor {
            Monitor { handle: HMONITOR::default(), name: [0; 32], place: self.place, is_hdr: self.is_hdr, is_turned: false }
        }
    }

    #[test]
    fn only_an_area_on_one_monitor_is_converted_on_the_card() {
        let monitor = |x| MadeUp { place: Rect::new(x, 0, 100, 80), is_hdr: false, next: Rc::new(|_| None) }.monitor();
        let area = Rect::new(10, 10, 50, 50);
        assert!(is_on_one(&[monitor(0)], area));
        assert!(!is_on_one(&[monitor(20)], area)); // a part of it is on none
        assert!(!is_on_one(&[monitor(0), monitor(50)], area) && !is_on_one(&[], area));
        for (area, compatible) in [(Rect::new(0, 0, 51, 50), false), (Rect::new(0, 0, 50, 51), false), (Rect::new(0, 0, 50, 50), true)] {
            assert!(!can_convert(area, compatible));
        }
    }

    #[test]
    fn rows_are_read_without_what_is_between_them() {
        let memory: Vec<u8> = (0..44).collect(); // 3 rows of 2 pixels, 16 bytes apart
        let mut pixels = [0; 6];
        copy_rows(&memory[..40], 16, &mut pixels, 2, None);
        assert_eq!(pixels.map(|pixel| pixel as u8), [0, 4, 16, 20, 32, 36]);
        // Half, one and no light, in rows of 2 pixels.
        let mut light = [0; 24 * 5];
        for row in 0..5 {
            light[row * 24..][..6].copy_from_slice(&[0x00, 0x3C, 0x00, 0x3C, 0x00, 0x3C]);
        }
        let mut pixels = [7; 10];
        copy_rows(&light[..24 * 4 + 16], 24, &mut pixels, 2, Some(&Mapper::new(1.0)));
        assert_eq!(pixels, [0xFFFF_FFFF, 0xFF00_0000].repeat(5)[..]);
    }

    /// Needs a PC with a screen. Looks at a small part of it a few times, and keeps nothing.
    #[test]
    #[ignore]
    fn the_screen_can_be_read() {
        let area = Rect::new(40, 40, 64, 48);
        for compatible in [true, false] {
            let report: Report = Arc::new(|event| println!("{event:?}"));
            let mut screen = open(area, compatible, |_| 1.0, report)().unwrap();
            let mut pixels = vec![1; 64 * 48];
            for _ in 0..3 {
                screen.take(&mut pixels).unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(pixels.iter().any(|pixel| *pixel != 1));
        }
        let mut wanted = Vec::new();
        let _pixels = crate::windows::RealPixels::new();
        for monitor in find_monitors(Rect::new(-20000, -20000, 40000, 40000)).unwrap() {
            let card = Card::new(D3D_DRIVER_TYPE_HARDWARE).unwrap();
            let reader = Reader::new(&card, monitor, monitor.place, 1.0).unwrap();
            println!("{:?} hdr={} service={}", monitor.place, monitor.is_hdr, matches!(reader.stream, Stream::Service(_)));
            // The other way may have none until something changes.
            wanted.push(reader.has_picture || matches!(reader.stream, Stream::Copies(..)));
        }
        assert!(!wanted.is_empty() && wanted.iter().all(|has| *has));
    }
}
