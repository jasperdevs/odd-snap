//! The clipboard of Windows.

use super::events;
use super::surface::files_of;
use oddsnap_core::image::Image;
use oddsnap_pictures::open;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const CF_UNICODETEXT: u32 = 13;
/// Of larger ones a PNG takes too long, and what can be seen is in the other format too.
const MOST_PNG_PIXELS: usize = 12_000_000;

/// As a picture that every app can paste, and as PNG for those that also want what is transparent.
/// With `path` it can be pasted as that file too.
pub fn copy(image: &Image, path: Option<&Path>) -> bool {
    let (dib, png) = (image.dib(), has_png(image.pixels.len()).then(|| image.png()).flatten());
    fill(|| {
        let copied = put(CF_DIB, &dib);
        if let Some(png) = &png {
            // SAFETY: the text lives as long as the call.
            put(unsafe { RegisterClipboardFormatW(super::wide("PNG").as_ptr()) }, png);
        }
        if let Some(path) = path {
            put(CF_HDROP, &file_list(path));
        }
        copied
    })
}

/// Whether the last thing that was copied is from here.
pub fn is_own() -> bool {
    // SAFETY: only asks.
    let owner = unsafe { GetClipboardOwner() };
    !owner.is_null() && owner == events::window()
}

fn has_png(pixels: usize) -> bool {
    pixels <= MOST_PNG_PIXELS
}

pub fn copy_text(text: &str) -> bool {
    let bytes: Vec<u8> = super::wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
    fill(|| put(CF_UNICODETEXT, &bytes))
}

/// As a file that can be pasted into a folder or a chat.
pub fn copy_file(path: &Path) -> bool {
    let bytes = file_list(path);
    fill(|| put(CF_HDROP, &bytes))
}

/// How long the header is, a place, and that the names have two bytes for each letter. The list ends with a second zero.
fn file_list(path: &Path) -> Vec<u8> {
    let header = [20u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes);
    header.chain(path.as_os_str().encode_wide().chain([0, 0]).flat_map(u16::to_le_bytes)).collect()
}

/// Another app can have it open, mostly for a moment. A copy that is lost is worse than waiting three seconds.
fn opens() -> bool {
    (0..38).any(|i| {
        std::thread::sleep(Duration::from_millis(match i {
            0 => 0,
            1..10 => 15,
            _ => 100,
        }));
        // SAFETY: whoever asks closes it.
        unsafe { OpenClipboard(events::window()) != 0 }
    })
}

fn fill(put_all: impl FnOnce() -> bool) -> bool {
    // SAFETY: the clipboard is closed again on every way out.
    unsafe {
        if !opens() {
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

/// Closes it on every way out.
struct Open;

impl Open {
    fn new() -> Option<Self> {
        opens().then_some(Self)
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

pub fn text() -> Option<String> {
    let bytes = Open::new()?.bytes(CF_UNICODETEXT)?;
    let letters: Vec<u16> = bytes.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]])).take_while(|letter| *letter != 0).collect();
    Some(String::from_utf16_lossy(&letters))
}

/// Whether `picture` is likely to give one. Copies nothing, so it is quick enough for a menu.
pub fn has_picture() -> bool {
    // SAFETY: only asks, and the text lives as long as the call.
    let has = |format| unsafe { IsClipboardFormatAvailable(format) } != 0;
    // SAFETY: as above.
    let png = unsafe { RegisterClipboardFormatW(super::wide("PNG").as_ptr()) };
    has(png) || has(CF_DIB) || (has(CF_HDROP) && Open::new().is_some_and(|clipboard| clipboard.picture_file().is_some()))
}

/// The copied picture, or picture file. The error is for the log.
pub fn picture() -> Result<Option<Image>, String> {
    let (file, dib) = {
        let Some(clipboard) = Open::new() else { return Err(crate::clipboard::BUSY.into()) };
        // As a PNG first: it is the only one that keeps see-through parts.
        // SAFETY: the text lives as long as the call.
        if let Some(png) = clipboard.bytes(unsafe { RegisterClipboardFormatW(super::wide("PNG").as_ptr()) }) {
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
        (None, Some(dib)) => open::read(&bitmap_file(&dib).ok_or("the copied picture is broken")?).map(visible).map(Some),
        (None, None) => Ok(None),
    }
}

/// Some programs leave the place for "see-through" empty, and then all of the picture would be.
fn visible(mut picture: Image) -> Image {
    if picture.pixels.iter().all(|pixel| pixel >> 24 == 0) {
        picture.pixels.iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
    }
    picture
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
    let start = header.checked_add(14 + masks + colors * 4)?;
    // One that says it is much larger than what is there would take all the memory before it turns out to be broken.
    let (wide, high) = (u64::from((number(4)? as i32).unsigned_abs()), u64::from((number(8)? as i32).unsigned_abs()));
    let needs = (wide * u64::from(bits)).div_ceil(32).checked_mul(4 * high)?;
    if matches!(packing, 0 | 3 | 6) && needs / 2 > dib.len() as u64 {
        return None;
    }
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
    fn a_file_is_a_list_with_one_name() {
        let bytes = file_list(Path::new("C:\\a\\\u{e4}.mp4"));
        assert_eq!((bytes[0], bytes[16], bytes.len()), (20, 1, 20 + (10 + 2) * 2));
        assert_eq!((bytes[20], &bytes[bytes.len() - 4..]), (b'C', &[0u8; 4][..]));
    }

    #[test]
    fn very_large_pictures_have_no_png() {
        assert!(has_png(4000 * 3000) && !has_png(4000 * 3001));
    }

    #[test]
    fn a_picture_that_only_forgot_to_say_so_is_not_see_through() {
        // A header with a place for it, which says 0 everywhere.
        let (mut dib, colors) = (vec![0; 124], [0x0010_2030_u32, 0x0040_5060]);
        for (at, number) in [(0, 124_u32), (4, 2), (8, 1), (12, 1 | 32 << 16), (16, 3), (40, 0xFF_0000), (44, 0xFF00), (48, 0xFF), (52, 0xFF00_0000)] {
            dib[at..at + 4].copy_from_slice(&number.to_le_bytes());
        }
        dib.extend(colors.iter().flat_map(|color| color.to_le_bytes()));
        let picture = visible(open::read(&bitmap_file(&dib).unwrap()).unwrap());
        assert_eq!(picture.pixels, [0xFF10_2030, 0xFF40_5060]);
        let half = Image { pixels: vec![0, 0x8012_3456], width: 2, height: 1 };
        assert_eq!(visible(half.clone()), half);
    }

    #[test]
    fn a_damaged_copied_picture_is_refused() {
        let whole = Image { pixels: (0..600).map(|i: u32| i.wrapping_mul(2_654_435_761)).collect(), width: 30, height: 20 }.dib();
        let mut dice = 1_u64;
        let mut roll = |most: usize| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) as usize % most
        };
        for _ in 0..2000 {
            let mut dib = whole.clone();
            for _ in 0..=roll(4) {
                // Mostly in the header.
                let end = if roll(4) == 0 { dib.len() } else { 44 };
                let at = roll(end);
                let any = roll(256) as u8;
                dib[at] = [0, 1, 0x7F, 0x80, 0xFF, any][roll(6)];
            }
            if roll(4) == 0 {
                let length = roll(dib.len());
                dib.truncate(length);
            }
            // Read or not, but it does not end here.
            if let Some(Ok(picture)) = bitmap_file(&dib).map(|file| open::read(&file)) {
                assert_eq!(picture.pixels.len(), picture.width as usize * picture.height as usize);
            }
        }
    }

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
