use oddsnap_core::image::Image;
use std::cell::Cell;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const CF_UNICODETEXT: u32 = 13;
/// Of larger ones a PNG takes too long, and what can be seen is in the other format too.
const MOST_PNG_PIXELS: usize = 12_000_000;

/// Or why it is not copied, in English.
pub type Copied = Result<(), &'static str>;
const BUSY: &str = "Windows clipboard is busy or unavailable. Try again in a moment.";
const GONE: &str = "The file is no longer on disk.";

thread_local! {
    static FAILED: Cell<Option<fn()>> = const { Cell::new(None) };
}

/// Calls this each time that Windows does not let anything be copied.
pub fn when_busy(failed: fn()) {
    FAILED.set(Some(failed));
}

/// As a picture that every app can paste, and as PNG for those that also want what is transparent.
/// With `path` it can be pasted as that file too.
pub fn copy(owner: HWND, image: &Image, path: Option<&Path>) -> Copied {
    let (dib, png) = (image.dib(), has_png(image.pixels.len()).then(|| image.png()).flatten());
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

fn has_png(pixels: usize) -> bool {
    pixels <= MOST_PNG_PIXELS
}

pub fn copy_text(owner: HWND, text: &str) -> Copied {
    let bytes: Vec<u8> = crate::wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    fill(owner, || put(CF_UNICODETEXT, &bytes))
}

/// As a file that can be pasted into a folder or a chat.
pub fn copy_file(owner: HWND, path: &Path) -> Copied {
    if !path.is_file() {
        return Err(GONE);
    }
    let bytes = file_list(path);
    fill(owner, || put(CF_HDROP, &bytes))
}

/// How long the header is, a place, and that the names have two bytes for each letter. The list ends with a second zero.
fn file_list(path: &Path) -> Vec<u8> {
    let header = [20u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes);
    header.chain(path.as_os_str().encode_wide().chain([0, 0]).flat_map(u16::to_le_bytes)).collect()
}

fn fill(owner: HWND, put_all: impl FnOnce() -> bool) -> Copied {
    if is_filled(owner, put_all) {
        return Ok(());
    }
    if let Some(failed) = FAILED.get() {
        failed();
    }
    Err(BUSY)
}

fn is_filled(owner: HWND, put_all: impl FnOnce() -> bool) -> bool {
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

    #[test]
    fn a_missing_file_is_told_before_anything_is_copied() {
        assert_eq!(copy_file(std::ptr::null_mut(), Path::new("C:\\this is\\not there.mp4")), Err("The file is no longer on disk."));
    }

    #[test]
    fn very_large_pictures_have_no_png() {
        assert!(has_png(4000 * 3000) && !has_png(4000 * 3001));
    }
}
