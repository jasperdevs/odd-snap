use crate::screen::header;
use oddsnap_core::geometry::Rect;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_DIB: u32 = 8;
const START: usize = size_of::<BITMAPINFOHEADER>();

/// A picture as every app can paste it: the header, then the rows from the bottom up.
pub fn as_dib(pixels: &[u32], width: i32, area: Rect) -> Vec<u8> {
    let mut dib = Vec::with_capacity(START + area.w as usize * area.h as usize * 4);
    let head = header(area.w, area.h);
    // SAFETY: the header is plain numbers without gaps.
    dib.extend_from_slice(unsafe { std::slice::from_raw_parts(&head as *const _ as *const u8, START) });
    for y in (area.y..area.bottom()).rev() {
        let start = y as usize * width as usize;
        for pixel in &pixels[start + area.x as usize..start + area.right() as usize] {
            dib.extend_from_slice(&pixel.to_le_bytes());
        }
    }
    dib
}

pub fn copy(owner: HWND, dib: &[u8]) -> bool {
    // SAFETY: the memory is as large as what is written, and belongs to Windows once it took it.
    unsafe {
        if OpenClipboard(owner) == 0 {
            return false;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, dib.len());
        let to = if memory.is_null() { null_mut() } else { GlobalLock(memory) };
        let mut copied = false;
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(dib.as_ptr(), to as *mut u8, dib.len());
            GlobalUnlock(memory);
            copied = !SetClipboardData(CF_DIB, memory).is_null();
        }
        if !copied && !memory.is_null() {
            GlobalFree(memory);
        }
        CloseClipboard();
        copied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_rows_of_the_area_from_the_bottom_up() {
        let pixels: Vec<u32> = (0..12).collect(); // 4 wide, 3 high
        let dib = as_dib(&pixels, 4, Rect::new(1, 1, 2, 2));
        let numbers: Vec<u32> = dib[START..].chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(numbers, [9, 10, 5, 6]);
        assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()), 2);
    }
}
