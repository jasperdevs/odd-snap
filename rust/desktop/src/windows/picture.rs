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

    /// Has the memory of it ready on several threads, so whoever fills it does not wait for that. Reads only.
    pub fn get_ready(&self) {
        let (data, length) = (self.data as usize, self.len());
        in_parts(length, |from, to| {
            for at in (from..to).step_by(PAGE) {
                // SAFETY: inside of the bitmap, which lives until all threads are done. What is there does not matter.
                unsafe { std::hint::black_box((data as *const u32).add(at).read_volatile()) };
            }
        });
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

/// Pixels in 4 KB, which Windows gives all at once.
const PAGE: usize = 1024;
/// Below this one thread is faster.
const SMALL: usize = 1 << 18;

fn threads(length: usize) -> usize {
    let all = std::thread::available_parallelism().map_or(1, usize::from);
    if length < SMALL { 1 } else { (all / 2).clamp(1, 6) }
}

/// From where to where, for each thread.
fn in_parts(length: usize, act: impl Fn(usize, usize) + Sync) {
    let part = length.div_ceil(threads(length)).max(1);
    std::thread::scope(|scope| {
        for from in (part..length).step_by(part) {
            let act = &act;
            scope.spawn(move || act(from, (from + part).min(length)));
        }
        act(0, part.min(length));
    });
}

/// A new picture, made by several threads. Most of the time goes into the memory being new. `fill` gets a row and its
/// number.
pub fn make_rows(width: usize, height: usize, fill: impl Fn(usize, &mut [u32]) + Sync) -> Vec<u32> {
    let mut pixels = vec![0; width * height];
    if pixels.is_empty() {
        return pixels;
    }
    let rows = height.div_ceil(threads(pixels.len()));
    std::thread::scope(|scope| {
        let mut parts = pixels.chunks_mut(rows * width).enumerate();
        let first = parts.next();
        let fill = &fill;
        let all = move |(i, part): (usize, &mut [u32])| part.chunks_mut(width).enumerate().for_each(|(y, row)| fill(i * rows + y, row));
        for part in parts {
            scope.spawn(move || all(part));
        }
        first.into_iter().for_each(all);
    });
    pixels
}

/// Shows a part of a picture in a window without a copy of it in between. `size` is that of the picture.
pub fn show(pixels: &[u32], size: (i32, i32), window: HDC, part: Rect) {
    let part = part.intersect(Rect::new(0, 0, size.0, size.1));
    if part.is_empty() {
        return;
    }
    let rows = &pixels[part.y as usize * size.0 as usize..][..part.h as usize * size.0 as usize];
    // SAFETY: the header says how many rows there are, and nothing keeps them.
    unsafe {
        let info = BITMAPINFO { bmiHeader: header(size.0, -part.h), ..std::mem::zeroed() };
        SetDIBitsToDevice(window, part.x, part.y, part.w as u32, part.h as u32, part.x, 0, 0, part.h as u32, rows.as_ptr().cast(), &info, DIB_RGB_COLORS);
    }
}

// SAFETY: another thread can only ask for the memory. What draws with the DC is on the thread that has the picture.
unsafe impl Sync for Picture {}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_several_threads_is_whole() {
        for (w, h) in [(0, 5), (7, 3), (1000, 701), (2560, 1440)] {
            let made = make_rows(w, h, |y, row| row.iter_mut().enumerate().for_each(|(x, pixel)| *pixel = (y * w + x) as u32));
            assert!(made.iter().enumerate().all(|(i, pixel)| *pixel == i as u32) && made.len() == w * h);
        }
    }

    #[test]
    fn a_part_is_shown_in_its_place() {
        let (w, h) = (40, 30);
        let pixels: Vec<u32> = (0..w * h).map(|i| i as u32 * 7).collect();
        for part in [Rect::new(0, 0, w, h), Rect::new(5, 7, 11, 13), Rect::new(30, 20, 50, 50), Rect::new(-5, -5, 8, 8), Rect::EMPTY] {
            let (mut direct, mut copied) = (Picture::new(w, h).unwrap(), Picture::new(w, h).unwrap());
            show(&pixels, (w, h), direct.dc, part);
            copied.take(&pixels, part);
            assert_eq!(direct.pixels_mut(), copied.pixels_mut(), "{part:?}");
        }
    }
}
