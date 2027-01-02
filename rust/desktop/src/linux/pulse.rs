//! Sound through PulseAudio, which PipeWire also speaks. Its library is only loaded when there is something to hear.

use super::programs;
use crate::recorded::Device;
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::null;
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub enum Direction {
    Play = 1,
    Record = 2,
}

#[derive(Clone, Copy)]
pub struct Format {
    pub rate: u32,
    pub channels: u16,
}

#[repr(C)]
struct Sample {
    format: c_int,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct Buffering {
    most: u32,
    target: u32,
    before: u32,
    least: u32,
    piece: u32,
}

type Raw = *mut c_void;
type Open = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Sample, *const c_void, *const Buffering, *mut c_int) -> Raw;
type Move = unsafe extern "C" fn(Raw, *mut c_void, usize, *mut c_int) -> c_int;
type Do = unsafe extern "C" fn(Raw, *mut c_int) -> c_int;

struct Calls {
    open: Open,
    read: Move,
    write: Move,
    drain: Do,
    clear: Do,
    latency: unsafe extern "C" fn(Raw, *mut c_int) -> u64,
    free: unsafe extern "C" fn(Raw),
    explain: unsafe extern "C" fn(c_int) -> *const c_char,
    _libraries: [Library; 2],
}

fn calls() -> Result<&'static Calls, String> {
    static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
    // SAFETY: the calls have these types in every version of the library, which stays loaded.
    let load = || unsafe {
        let simple = Library::new("libpulse-simple.so.0").ok()?;
        let whole = Library::new("libpulse.so.0").ok()?;
        Some(Calls {
            open: *simple.get(b"pa_simple_new").ok()?,
            read: *simple.get(b"pa_simple_read").ok()?,
            write: *simple.get(b"pa_simple_write").ok()?,
            drain: *simple.get(b"pa_simple_drain").ok()?,
            clear: *simple.get(b"pa_simple_flush").ok()?,
            latency: *simple.get(b"pa_simple_get_latency").ok()?,
            free: *simple.get(b"pa_simple_free").ok()?,
            explain: *whole.get(b"pa_strerror").ok()?,
            _libraries: [simple, whole],
        })
    };
    CALLS.get_or_init(load).as_ref().ok_or_else(|| "Sound needs the library libpulse, which is not installed.".into())
}

pub struct Stream {
    calls: &'static Calls,
    raw: Raw,
}

// SAFETY: one thread at a time may use it, whichever that is.
unsafe impl Send for Stream {}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: nobody has it any more.
        unsafe { (self.calls.free)(self.raw) };
    }
}

impl Stream {
    pub fn open(direction: Direction, format: Format, device: Option<&str>) -> Result<Self, String> {
        let calls = calls()?;
        const SMALLEST_FIRST: c_int = 3; // 16 bits
        const USUAL: u32 = u32::MAX;
        let sample = Sample { format: SMALLEST_FIRST, rate: format.rate, channels: format.channels as u8 };
        let delay = format.rate * u32::from(format.channels) * 2 / 25;
        let buffering = match direction {
            // It begins with the first 10 ms. Usually it waits for the whole target, and a shorter sound would never begin.
            Direction::Play => Buffering { most: USUAL, target: delay * 3, before: delay / 4, least: USUAL, piece: USUAL },
            Direction::Record => Buffering { most: USUAL, target: USUAL, before: USUAL, least: USUAL, piece: delay / 2 },
        };
        let purpose = if direction == Direction::Play { c"Sounds" } else { c"Recording" };
        let device = device.map(CString::new).transpose().map_err(|error| error.to_string())?;
        let mut error = 0;
        // SAFETY: everything it reads is alive until it is back.
        let raw = unsafe {
            let device = device.as_ref().map_or(null(), |device| device.as_ptr());
            (calls.open)(null(), c"OddSnap".as_ptr(), direction as c_int, device, purpose.as_ptr(), &sample, null(), &buffering, &mut error)
        };
        if raw.is_null() { Err(explain(calls, error)) } else { Ok(Self { calls, raw }) }
    }

    /// Waits until all of it is there.
    pub fn read(&mut self, piece: &mut [u8]) -> Result<(), String> {
        let mut error = 0;
        // SAFETY: the piece is as long as said.
        let done = unsafe { (self.calls.read)(self.raw, piece.as_mut_ptr().cast(), piece.len(), &mut error) };
        if done < 0 { Err(explain(self.calls, error)) } else { Ok(()) }
    }

    pub fn write(&mut self, piece: &[u8]) -> Result<(), String> {
        let mut error = 0;
        // SAFETY: as above, and it only reads from it.
        let done = unsafe { (self.calls.write)(self.raw, piece.as_ptr().cast_mut().cast(), piece.len(), &mut error) };
        if done < 0 { Err(explain(self.calls, error)) } else { Ok(()) }
    }

    /// How long until what was written last is heard.
    pub fn delay(&mut self) -> Duration {
        let mut error = 0;
        // SAFETY: the stream is open.
        let delay = unsafe { (self.calls.latency)(self.raw, &mut error) };
        if error == 0 { Duration::from_micros(delay) } else { Duration::ZERO }
    }

    /// Forgets what was not heard yet.
    pub fn clear(&mut self) {
        // SAFETY: the stream is open.
        unsafe { (self.calls.clear)(self.raw, &mut 0) };
    }

    /// Waits until everything was heard.
    pub fn drain(&mut self) {
        // SAFETY: the stream is open.
        unsafe { (self.calls.drain)(self.raw, &mut 0) };
    }
}

fn explain(calls: &Calls, error: c_int) -> String {
    // SAFETY: its texts are always there.
    let text = unsafe { (calls.explain)(error) };
    if text.is_null() {
        return format!("PulseAudio error {error}.");
    }
    // SAFETY: as above.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// The library has no simple way to ask for these. The tool that comes with it has.
pub fn devices(inputs: bool) -> Vec<Device> {
    let Some(pactl) = programs::find("pactl") else { return Vec::new() };
    let ask = |what: &[&str]| programs::run(&pactl, what, Duration::from_secs(3)).filter(|said| said.is_good).map(|said| said.text).unwrap_or_default();
    let list = ask(&["-f", "json", "list", if inputs { "sources" } else { "sinks" }]);
    let usual = ask(&[if inputs { "get-default-source" } else { "get-default-sink" }]);
    crate::plain::pulse_devices::read(&list, usual.trim(), inputs)
        .into_iter()
        .map(|(id, name)| Device { id, name })
        .collect()
}
