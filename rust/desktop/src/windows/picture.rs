//! Pixels that Windows can draw into a window.

use oddsnap_core::geometry::Rect;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;

pub struct Picture {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    data: *mut u32,
    pub width: i32,
    pub height: i32,
}

impl Picture {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        // SAFETY: what gets made is freed in drop, or here if only a part of it could be made.
        unsafe {
            let info = BITMAPINFO { bmiHeader: header(width, -height), ..std::mem::zeroed() };
            let dc = CreateCompatibleDC(null_mut());
            let mut data = null_mut();
            let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            if dc.is_null() || bitmap.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self { dc, bitmap, before: SelectObject(dc, bitmap), data: data as *mut u32, width, height })
        }
    }

    fn len(&self) -> usize {
        self.width as usize * self.height as usize
    }

    /// For a menu or a cursor. Windows does not draw one that is still in use here, so nothing can be drawn with `dc`
    /// after this.
    pub fn bitmap(&self) -> HBITMAP {
        // SAFETY: both were made in new.
        unsafe { SelectObject(self.dc, self.before) };
        self.bitmap
    }

    pub fn pixels(&self) -> &[u32] {
        // SAFETY: Windows made this many pixels, and they live as long as the bitmap.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.data, self.len())
        }
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        // SAFETY: Windows made this many pixels, they live as long as the bitmap, and nobody else has them.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.data, self.len())
        }
    }

    /// Only this part of a picture of the same size.
    pub fn take(&mut self, from: &[u32], part: Rect) {
        let part = part.intersect(Rect::new(0, 0, self.width, self.height));
        let (stride, to) = (self.width as usize, self.pixels_mut());
        for y in part.y..part.bottom() {
            let row = y as usize * stride + part.x as usize..y as usize * stride + part.right() as usize;
            to[row.clone()].copy_from_slice(&from[row]);
        }
    }

    pub fn show(&self, window: HDC, part: Rect) {
        // SAFETY: both DCs are valid for the length of the call.
        unsafe { BitBlt(window, part.x, part.y, part.w, part.h, self.dc, part.x, part.y, SRCCOPY) };
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: all three were made in new.
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// 32 bits per pixel. With a negative height the first row is the top one.
fn header(width: i32, height: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: width as u32 * height.unsigned_abs() * 4,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    }
}
