//! Reads a monitor straight from the graphics card. That is faster than copying the screen, and also has fullscreen
//! games that copying misses. Only the few calls that are needed are declared here.

use super::picture::make_rows;
use super::screen::solid;
use super::white;
use oddsnap_core::light::{Mapper, Turn};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HMONITOR;

// Without this 32-bit Windows is asked for a name with the size of the arguments in it, which it does not have.
#[cfg_attr(target_arch = "x86", link(name = "d3d11", kind = "raw-dylib", import_name_type = "undecorated"))]
#[cfg_attr(not(target_arch = "x86"), link(name = "d3d11", kind = "raw-dylib"))]
extern "system" {
    fn D3D11CreateDevice(
        adapter: *mut c_void, driver: i32, software: *mut c_void, flags: u32, levels: *const i32, level_count: u32,
        sdk: u32, device: *mut *mut c_void, level: *mut i32, context: *mut *mut c_void,
    ) -> HRESULT;
}

const DXGI_DEVICE: GUID = GUID::from_u128(0x54ec77fa_1377_44e6_8c32_88fd5f44c84c);
const DXGI_OUTPUT_1: GUID = GUID::from_u128(0x00cddea8_939b_4b83_a340_a685226666cc);
const DXGI_OUTPUT_6: GUID = GUID::from_u128(0x068346e8_aaec_4b84_add7_137f513f77a1);
const DXGI_OUTPUT_5: GUID = GUID::from_u128(0x80a07424_ab52_42eb_833c_0c42fd282d98);
const DXGI_FACTORY_1: GUID = GUID::from_u128(0x770aae78_f26f_4dba_a829_253c83d1b387);
const TEXTURE_2D: GUID = GUID::from_u128(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c);

const HARDWARE: i32 = 1;
const SDK_VERSION: u32 = 7;
/// Windows needs this to give a window alone.
const SHARES_BGRA: u32 = 0x20;
const BGRA: u32 = 87;
const READABLE: u32 = 3;
const CPU_READ: u32 = 0x20000;
const MAP_READ: u32 = 1;
/// Four numbers with 16 bits.
const LIGHT: u32 = 10;
/// All others have more range or more colors than a picture, and are changed first.
const ORDINARY_COLORS: u32 = 0;
/// After this it is faster to copy the screen.
const PATIENCE: Duration = Duration::from_millis(60);
/// A copy of the screen has wrong colors with HDR, so that is worth more time.
const PATIENCE_WITH_HDR: Duration = Duration::from_millis(180);
const TIMED_OUT: HRESULT = 0x887A_0027_u32 as HRESULT;

#[repr(C)]
#[derive(Clone, Copy)]
struct OutputInfo {
    name: [u16; 32],
    place: RECT,
    attached: i32,
    rotation: i32,
    monitor: HMONITOR,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OutputInfo1 {
    info: OutputInfo,
    bits_per_color: u32,
    color_space: u32,
    luminance_and_primaries: [f32; 11],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameInfo {
    last_present: i64,
    last_pointer: i64,
    frames: u32,
    flags: [i32; 2],
    pointer: [i32; 3],
    metadata: u32,
    shape: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TextureInfo {
    width: u32,
    height: u32,
    mips: u32,
    array: u32,
    format: u32,
    samples: u32,
    quality: u32,
    usage: u32,
    bind: u32,
    cpu: u32,
    misc: u32,
}

#[repr(C)]
struct Mapped {
    data: *const u8,
    row: u32,
    depth: u32,
}

/// The method in this slot of the object's table, with the object already filled in.
macro_rules! call {
    ($object:expr, $slot:literal, fn($($arg:ident: $type:ty),*) -> $result:ty) => {{
        let this = $object.0;
        let method: unsafe extern "system" fn(*mut c_void, $($type),*) -> $result =
            std::mem::transmute(*(*(this as *const *const *const c_void)).add($slot));
        move |$($arg: $type),*| method(this, $($arg),*)
    }};
}

/// Holds one reference to a COM object.
struct Com(*mut c_void);

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: every Com holds a reference of its own, and slot 2 of every COM object is Release.
        unsafe { call!(self, 2, fn() -> u32)() };
    }
}

unsafe fn made(result: HRESULT, object: *mut c_void) -> Option<Com> {
    // Only made when there is one: dropping it calls into it.
    if result >= 0 && !object.is_null() { Some(Com(object)) } else { None }
}

impl Com {
    unsafe fn cast(&self, id: &GUID) -> Option<Com> {
        let mut other = null_mut();
        let result = call!(self, 0, fn(id: *const GUID, to: *mut *mut c_void) -> HRESULT)(id, &mut other);
        made(result, other)
    }
}

pub struct GraphicsCard {
    device: Com,
    context: Com,
    /// Kept for the next picture, as long as that has the same size.
    readable: Option<(Com, [u32; 3])>,
    /// Kept because white seldom changes.
    mapper: Option<Mapper>,
    /// For a test: reads every monitor as if it had HDR.
    pub treat_as_hdr: bool,
}

// SAFETY: these objects belong to no thread, and only one at a time can use a card.
unsafe impl Send for GraphicsCard {}

/// How a monitor has to be read.
struct Output {
    duplication: Com,
    turn: Turn,
    /// How bright white is, on one with HDR.
    white: Option<f32>,
}

impl GraphicsCard {
    pub fn new() -> Option<Self> {
        let (mut device, mut context) = (null_mut(), null_mut());
        // SAFETY: both are valid places for the results.
        unsafe {
            let result = D3D11CreateDevice(
                null_mut(), HARDWARE, null_mut(), SHARES_BGRA, null(), 0, SDK_VERSION, &mut device, null_mut(), &mut context,
            );
            let (device, context) = (made(result, device), made(result, context));
            Some(Self { device: device?, context: context?, readable: None, mapper: None, treat_as_hdr: false })
        }
    }

    /// None if it cannot be read this way: then it has to be copied from the screen.
    pub fn read(&mut self, monitor: HMONITOR, width: u32, height: u32) -> Option<Vec<u32>> {
        self.read_within(monitor, width, height, PATIENCE)
    }

    /// The same, for who can wait only so long. With HDR it takes what it takes.
    pub fn read_within(&mut self, monitor: HMONITOR, width: u32, height: u32, patience: Duration) -> Option<Vec<u32>> {
        // SAFETY: the slots and types are those of dxgi.h, dxgi1_2.h, dxgi1_6.h and d3d11.h.
        unsafe {
            let start = Instant::now();
            let mut output = self.output(monitor)?;
            let patience = if output.white.is_some() { PATIENCE_WITH_HDR } else { patience };
            // The first one can be only the pointer that moved, without a picture. That is common while a video or a
            // game draws straight to the screen: Windows first has to go back to composing the desktop.
            while let Some(left) = patience.checked_sub(start.elapsed()).filter(|left| left.as_millis() > 0) {
                let (mut frame, mut resource): (FrameInfo, _) = (std::mem::zeroed(), null_mut());
                let result = call!(output.duplication, 8, fn(wait: u32, info: *mut FrameInfo, to: *mut *mut c_void) -> HRESULT)(
                    left.as_millis() as u32, &mut frame, &mut resource,
                );
                let Some(resource) = made(result, resource) else {
                    if result == TIMED_OUT {
                        return None;
                    }
                    // Lost, as when a game goes to another mode. A new one works, once the old one is gone.
                    drop(output);
                    std::thread::sleep(Duration::from_millis(5));
                    output = self.output(monitor)?;
                    continue;
                };
                let pixels = (frame.last_present != 0).then(|| self.copy(&resource, width, height, &output));
                drop(resource);
                call!(output.duplication, 14, fn() -> HRESULT)();
                if let Some(pixels) = pixels {
                    return pixels;
                }
            }
            None
        }
    }

    /// A window alone, without the rest of the screen.
    pub fn read_window(&self, window: windows_sys::Win32::Foundation::HWND) -> Result<oddsnap_core::image::Image, String> {
        // SAFETY: the device lives as long as this does, and was made to share BGRA.
        unsafe { oddsnap_recording::windows::screen::read_window(window, self.device.0) }.map_err(|why| why.to_string())
    }

    /// Whether the card was removed or started again, after which nothing works with it any more.
    pub fn is_gone(&self) -> bool {
        // SAFETY: GetDeviceRemovedReason of d3d11.h.
        unsafe { call!(self.device, 39, fn() -> HRESULT)() != 0 || self.knows_old_monitors() == Some(true) }
    }

    /// Windows never updates what it once told about the monitors. After HDR is turned on it still says it is off.
    unsafe fn knows_old_monitors(&self) -> Option<bool> {
        let mut factory = null_mut();
        let result = call!(self.adapter()?, 6, fn(id: *const GUID, to: *mut *mut c_void) -> HRESULT)(&DXGI_FACTORY_1, &mut factory);
        Some(call!(made(result, factory)?, 13, fn() -> i32)() == 0)
    }

    unsafe fn adapter(&self) -> Option<Com> {
        let mut adapter = null_mut();
        let dxgi = self.device.cast(&DXGI_DEVICE)?;
        let result = call!(dxgi, 7, fn(to: *mut *mut c_void) -> HRESULT)(&mut adapter);
        made(result, adapter)
    }

    unsafe fn output(&self, monitor: HMONITOR) -> Option<Output> {
        let adapter = self.adapter()?;
        for i in 0.. {
            let mut output = null_mut();
            let result = call!(adapter, 7, fn(i: u32, to: *mut *mut c_void) -> HRESULT)(i, &mut output);
            let output = made(result, output)?;
            let mut info: OutputInfo = std::mem::zeroed();
            call!(output, 7, fn(to: *mut OutputInfo) -> HRESULT)(&mut info);
            if info.monitor != monitor {
                continue;
            }
            let mut more: OutputInfo1 = std::mem::zeroed();
            if let Some(output) = output.cast(&DXGI_OUTPUT_6) {
                call!(output, 27, fn(to: *mut OutputInfo1) -> HRESULT)(&mut more);
            }
            let is_hdr = self.treat_as_hdr || more.color_space != ORDINARY_COLORS;
            let mut duplication = null_mut();
            // A new one always starts with a whole picture, also when nothing on the screen moves.
            let result = if is_hdr {
                call!(output.cast(&DXGI_OUTPUT_5)?, 26, fn(device: *mut c_void, flags: u32, count: u32, formats: *const u32, to: *mut *mut c_void) -> HRESULT)(
                    self.device.0, 0, 1, &LIGHT, &mut duplication,
                )
            } else {
                call!(output.cast(&DXGI_OUTPUT_1)?, 22, fn(device: *mut c_void, to: *mut *mut c_void) -> HRESULT)(self.device.0, &mut duplication)
            };
            let turn = match info.rotation {
                2 => Turn::Quarter,
                3 => Turn::Half,
                4 => Turn::ThreeQuarters,
                _ => Turn::No,
            };
            let white = is_hdr.then(|| if self.treat_as_hdr { 1.0 } else { white::level(&info.name) });
            return Some(Output { duplication: made(result, duplication)?, turn, white });
        }
        None
    }

    unsafe fn copy(&mut self, resource: &Com, width: u32, height: u32, output: &Output) -> Option<Vec<u32>> {
        let texture = resource.cast(&TEXTURE_2D)?;
        let mut info = TextureInfo::default();
        call!(texture, 10, fn(to: *mut TextureInfo) -> ())(&mut info);
        let (width, height) = if output.turn.is_sideways() { (height, width) } else { (width, height) };
        if (info.width, info.height, info.format) != (width, height, if output.white.is_some() { LIGHT } else { BGRA }) {
            return None;
        }
        let kind = [width, height, info.format];
        if self.readable.as_ref().is_none_or(|(_, have)| *have != kind) {
            let wanted = TextureInfo { mips: 1, array: 1, samples: 1, quality: 0, usage: READABLE, bind: 0, cpu: CPU_READ, misc: 0, ..info };
            let mut readable = null_mut();
            let result = call!(self.device, 5, fn(info: *const TextureInfo, data: *const c_void, to: *mut *mut c_void) -> HRESULT)(
                &wanted, null(), &mut readable,
            );
            self.readable = Some((made(result, readable)?, kind));
        }
        let readable = &self.readable.as_ref()?.0;
        call!(self.context, 47, fn(to: *mut c_void, from: *mut c_void) -> ())(readable.0, texture.0);
        let mut mapped = Mapped { data: null(), row: 0, depth: 0 };
        let result = call!(self.context, 14, fn(what: *mut c_void, part: u32, how: u32, flags: u32, to: *mut Mapped) -> HRESULT)(
            readable.0, 0, MAP_READ, 0, &mut mapped,
        );
        if result < 0 {
            return None;
        }
        if let Some(white) = output.white.filter(|white| self.mapper.as_ref().is_none_or(|mapper| mapper.white() != *white)) {
            self.mapper = Some(Mapper::new(white));
        }
        let mapper = self.mapper.as_ref().filter(|_| output.white.is_some());
        let (data, stride) = (mapped.data as usize, mapped.row as usize);
        let pixels = make_rows(width as usize, height as usize, |y, to| {
            let row = (data + y * stride) as *const u8;
            // The memory is there until Unmap, and each row has `width` pixels of this kind.
            match mapper {
                Some(mapper) => {
                    let row = std::slice::from_raw_parts(row as *const [u16; 4], to.len());
                    to.iter_mut().zip(row).for_each(|(to, pixel)| *to = mapper.map(*pixel));
                }
                None => solid(std::slice::from_raw_parts(row as *const u32, to.len()), to),
            }
        });
        call!(self.context, 15, fn(what: *mut c_void, part: u32) -> ())(readable.0, 0);
        Some(output.turn.upright(pixels, width as usize, height as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_call_gives_nothing_and_does_not_crash() {
        // SAFETY: there is no object to call into.
        unsafe {
            assert!(made(-1, null_mut()).is_none());
            assert!(made(0, null_mut()).is_none());
        }
        // A monitor that does not exist cannot be read, and the card still works afterwards.
        if let Some(mut card) = GraphicsCard::new() {
            assert!(card.read(null_mut(), 10, 10).is_none());
            assert!(!card.is_gone());
        }
    }
}
