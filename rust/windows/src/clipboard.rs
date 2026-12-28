use oddsnap_core::image::Image;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const CF_UNICODETEXT: u32 = 13;

/// As a picture that every app can paste, and as PNG for those that also want what is transparent.
/// With `path` it can be pasted as that file too.
pub fn copy(owner: HWND, image: &Image, path: Option<&Path>) -> bool {
    let (dib, png) = (image.dib(), image.png());
    fill(owner, || {
        let copied = put(CF_DIB, &dib);
        if let Some(png) = &png {
            // SAFETY: the text lives as long as the call.
            put(unsafe { RegisterClipboardFormatW(crate::wide("PNG").as_ptr()) }, png);
        }
        if let Some(path) = path {
            put(CF_HDROP, &file_list(path));
        }
        copied
    })
}

pub fn copy_text(owner: HWND, text: &str) -> bool {
    let bytes: Vec<u8> = crate::wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    fill(owner, || put(CF_UNICODETEXT, &bytes))
}

/// As a file that can be pasted into a folder or a chat.
pub fn copy_file(owner: HWND, path: &Path) -> bool {
    let bytes = file_list(path);
    fill(owner, || put(CF_HDROP, &bytes))
}

/// How long the header is, a place, and that the names have two bytes for each letter. The list ends with a second zero.
fn file_list(path: &Path) -> Vec<u8> {
    let header = [20u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes);
    header.chain(path.as_os_str().encode_wide().chain([0, 0]).flat_map(u16::to_le_bytes)).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_a_list_with_one_name() {
        let bytes = file_list(Path::new("C:\\a\\\u{e4}.mp4"));
        assert_eq!((bytes[0], bytes[16], bytes.len()), (20, 1, 20 + (10 + 2) * 2));
        assert_eq!((bytes[20], &bytes[bytes.len() - 4..]), (b'C', &[0u8; 4][..]));
    }
}
