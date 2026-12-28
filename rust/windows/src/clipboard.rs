use oddsnap_core::image::Image;
use std::time::Duration;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

/// As a picture that every app can paste, and as PNG for those that also want what is transparent.
pub fn copy(owner: HWND, image: &Image) -> bool {
    let (dib, png) = (image.dib(), image.png());
    fill(owner, || {
        let copied = put(CF_DIB, &dib);
        if let Some(png) = &png {
            // SAFETY: the text lives as long as the call.
            put(unsafe { RegisterClipboardFormatW(crate::wide("PNG").as_ptr()) }, png);
        }
        copied
    })
}

pub fn copy_text(owner: HWND, text: &str) -> bool {
    let bytes: Vec<u8> = crate::wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    fill(owner, || put(CF_UNICODETEXT, &bytes))
}

fn fill(owner: HWND, put_all: impl FnOnce() -> bool) -> bool {
    // SAFETY: the clipboard is closed again on every way out.
    unsafe {
        // Another app can have it open for a moment.
        if !(0..10).any(|i| {
            std::thread::sleep(Duration::from_millis(if i == 0 { 0 } else { 15 }));
            OpenClipboard(owner) != 0
        }) {
            return false;
        }
        EmptyClipboard();
        let copied = put_all();
        CloseClipboard();
        copied
    }
}

/// Only while the clipboard is open.
fn put(format: u32, bytes: &[u8]) -> bool {
    // SAFETY: the memory is as large as what is written.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if memory.is_null() {
            return false;
        }
        let to = GlobalLock(memory);
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to as *mut u8, bytes.len());
            GlobalUnlock(memory);
            // From here on it belongs to Windows.
            if !SetClipboardData(format, memory).is_null() {
                return true;
            }
        }
        GlobalFree(memory);
        false
    }
}
