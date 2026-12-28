//! Text and pictures from the clipboard.

use oddsnap_core::image::Image;
use oddsnap_pictures::open;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;

/// Closes it on every way out.
struct Open;

impl Open {
    fn new(owner: HWND) -> Option<Self> {
        // Another app can have it open for a moment.
        let is_open = (0..10).any(|i| {
            std::thread::sleep(Duration::from_millis(if i == 0 { 0 } else { 15 }));
            // SAFETY: closed in drop.
            unsafe { OpenClipboard(owner) != 0 }
        });
        is_open.then_some(Self)
    }

    fn bytes(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: Windows says how large the memory is, and it belongs to the clipboard, which is open.
        unsafe {
            let memory = GetClipboardData(format);
            if memory.is_null() {
                return None;
            }
            let from = GlobalLock(memory);
            if from.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(from as *const u8, GlobalSize(memory)).to_vec();
            GlobalUnlock(memory);
            Some(bytes)
        }
    }

    /// The first copied file that is a picture.
    fn picture_file(&self) -> Option<PathBuf> {
        // SAFETY: the list belongs to the clipboard, which is open.
        let list = unsafe { GetClipboardData(CF_HDROP) };
        if list.is_null() { None } else { files_of(list).into_iter().find(|path| open::is_picture(path)) }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened in new.
        unsafe { CloseClipboard() };
    }
}

/// The files in a list that Windows made, from the clipboard or after a drop.
pub fn files_of(list: *mut std::ffi::c_void) -> Vec<PathBuf> {
    // SAFETY: Windows gets the real length of the text.
    unsafe {
        let count = DragQueryFileW(list, u32::MAX, null_mut(), 0);
        let name = |i| {
            let mut name = vec![0u16; DragQueryFileW(list, i, null_mut(), 0) as usize + 1];
            let length = DragQueryFileW(list, i, name.as_mut_ptr(), name.len() as u32) as usize;
            PathBuf::from(String::from_utf16_lossy(&name[..length]))
        };
        (0..count).map(name).collect()
    }
}

pub fn text(owner: HWND) -> Option<String> {
    let bytes = Open::new(owner)?.bytes(CF_UNICODETEXT)?;
    let letters: Vec<u16> = bytes.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]])).take_while(|letter| *letter != 0).collect();
    Some(String::from_utf16_lossy(&letters))
}

/// Whether `picture` is likely to give one. Copies nothing, so it is quick enough for a menu.
pub fn has_picture() -> bool {
    // SAFETY: only asks, and the text lives as long as the call.
    let has = |format| unsafe { IsClipboardFormatAvailable(format) } != 0;
    // SAFETY: as above.
    let png = unsafe { RegisterClipboardFormatW(crate::wide("PNG").as_ptr()) };
    has(png) || has(CF_DIB) || (has(CF_HDROP) && Open::new(null_mut()).is_some_and(|clipboard| clipboard.picture_file().is_some()))
}

/// The copied picture, or picture file. The error is for the log.
pub fn picture(owner: HWND) -> Result<Option<Image>, String> {
    let (file, dib) = {
        let Some(clipboard) = Open::new(owner) else { return Err("the clipboard is busy".into()) };
        // As a PNG first: it is the only one that keeps see-through parts.
        // SAFETY: the text lives as long as the call.
        if let Some(png) = clipboard.bytes(unsafe { RegisterClipboardFormatW(crate::wide("PNG").as_ptr()) }) {
            if let Ok(picture) = open::read(&png) {
                return Ok(Some(picture));
            }
        }
        let file = clipboard.picture_file();
        let dib = if file.is_none() { clipboard.bytes(CF_DIB) } else { None };
        (file, dib)
    };
    match (file, dib) {
        (Some(file), _) => open::file(&file).map(Some),
        (None, Some(dib)) => open::read(&bitmap_file(&dib).ok_or("the copied picture is broken")?).map(Some),
        (None, None) => Ok(None),
    }
}

/// What the clipboard has is a file without the start that says where the pixels are.
fn bitmap_file(dib: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (header, bits, packing, colors) = (number(0)?, number(12)? >> 16, number(16)?, number(32)?);
    if header < 40 {
        return None;
    }
    // Which bits are which color comes after a header that has no place for it.
    let masks = match packing {
        3 if header == 40 => 12,
        6 if header == 40 => 16,
        _ => 0,
    };
    let colors = if colors == 0 && bits <= 8 { 1 << bits } else { colors.min(256) };
    let start = 14 + header.checked_add(masks + colors * 4)?;
    let mut file = b"BM".to_vec();
    for n in [dib.len() as u32 + 14, 0, start] {
        file.extend(n.to_le_bytes());
    }
    file.extend(dib);
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_picture_is_read_again() {
        let picture = Image { pixels: vec![0xFF10_2030, 0xFF40_5060, 0xFF70_8090, 0xFFA0_B0C0, 0xFF00_0000, 0xFFFF_FFFF], width: 3, height: 2 };
        assert_eq!(open::read(&bitmap_file(&picture.dib()).unwrap()).unwrap(), picture);
        assert_eq!(bitmap_file(&[1, 2, 3]), None);
    }

    #[test]
    fn colors_and_masks_come_before_the_pixels() {
        let dib = |bits: u32, packing: u32| {
            let numbers = [40, 1, 1, bits << 16 | 1, packing, 0, 0, 0, 0, 0u32];
            bitmap_file(&numbers.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>()).unwrap()
        };
        let start = |file: Vec<u8>| u32::from_le_bytes(file[10..14].try_into().unwrap());
        assert_eq!([start(dib(32, 0)), start(dib(32, 3)), start(dib(8, 0)), start(dib(1, 0))], [54, 66, 54 + 1024, 62]);
    }
}
