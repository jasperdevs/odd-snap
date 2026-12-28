//! Draws the mouse pointer into a capture, for those who want it there.

use super::picture::Picture;
use super::registry::setting;
use super::wide;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Those of Windows itself. Only these are made larger when the user wants a large pointer.
/// With the names that the registry has for their files.
const OF_WINDOWS: [(u16, &str); 14] = [
    (32512, "Arrow"), (32513, "IBeam"), (32514, "Wait"), (32515, "Crosshair"), (32516, "UpArrow"), (32642, "SizeNWSE"), (32643, "SizeNESW"),
    (32644, "SizeWE"), (32645, "SizeNS"), (32646, "SizeAll"), (32648, "No"), (32649, "Hand"), (32650, "AppStarting"), (32651, "Help"),
];
const FOLDER: &str = r"Control Panel\Cursors";

/// What is on the screen now, as large as it is there.
pub struct Shown {
    pointer: HCURSOR,
    /// What programs get, which stays the same while a larger one is loaded each time.
    handed: HCURSOR,
    /// It was loaded here, and is freed at the end.
    is_own: bool,
    /// On the screen.
    pub place: Rect,
}

impl Shown {
    /// The same number as long as it looks the same and stays where it is.
    pub fn look(&self) -> u64 {
        let mut look = DefaultHasher::new();
        (self.handed as usize, self.place.x, self.place.y, self.place.w, self.place.h).hash(&mut look);
        look.finish()
    }

    /// `area` is what the picture shows of the screen.
    pub fn draw(&self, pixels: &mut [u32], area: Rect) {
        let place = Rect::new(self.place.x - area.x, self.place.y - area.y, self.place.w, self.place.h);
        // SAFETY: the pointer lives as long as this, and the picture is as large as `area`.
        unsafe { draw_at(pixels, area, self.pointer, place) };
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        if self.is_own {
            // SAFETY: it was loaded for this.
            unsafe { DestroyCursor(self.pointer) };
        }
    }
}

/// None while no pointer is seen.
pub fn find() -> Option<Shown> {
    // SAFETY: every handle that is made here is freed by who gets it.
    unsafe {
        let mut now: CURSORINFO = std::mem::zeroed();
        now.cbSize = size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut now) == 0 || now.flags & CURSOR_SHOWING == 0 || now.hCursor.is_null() {
            return None;
        }
        let (w, h, tip_x, tip_y) = measure(now.hCursor)?;
        let name = OF_WINDOWS.iter().find(|(id, _)| LoadCursorW(null_mut(), *id as usize as _) == now.hCursor).map(|(_, name)| *name);
        let scale = if name.is_some() { scale(&now) } else { 1.0 };
        let large = |n: i32| (f64::from(n) * scale.max(1.0)).round() as i32;
        let (w, h, mut tip_x, mut tip_y) = (large(w), large(h), large(tip_x), large(tip_y));
        // Its file has a sharper one of that size. Without one it is stretched.
        let sharp = name.filter(|_| scale > 1.0).and_then(|name| load_large(name, w, h));
        if let Some((_, x, y)) = sharp {
            (tip_x, tip_y) = (x, y);
        }
        let place = Rect::new(now.ptScreenPos.x - tip_x, now.ptScreenPos.y - tip_y, w, h);
        Some(Shown { pointer: sharp.map_or(now.hCursor, |(pointer, ..)| pointer), handed: now.hCursor, is_own: sharp.is_some(), place })
    }
}

/// `area` is what the picture shows of the screen.
pub fn draw(pixels: &mut [u32], area: Rect) {
    if let Some(shown) = find() {
        shown.draw(pixels, area);
    }
}

/// The pointer alone, not multiplied, and where its corner is on the screen.
pub fn picture() -> Option<(Image, Point)> {
    let shown = find()?;
    let (w, h) = (shown.place.w, shown.place.h);
    let on = |color: u32| {
        let mut pixels = vec![color; w as usize * h as usize];
        // SAFETY: as above.
        unsafe { draw_at(&mut pixels, Rect::new(0, 0, w, h), shown.pointer, Rect::new(0, 0, w, h)) };
        pixels
    };
    // Windows only draws it on something. The difference between two says how solid it is.
    let pixels = on(0xFF00_0000).into_iter().zip(on(0xFFFF_FFFF)).map(|(black, white)| alone(black, white)).collect();
    Some((Image { pixels, width: w, height: h }, Point { x: shown.place.x, y: shown.place.y }))
}

/// The color of a pixel that looks like this on black and on white.
fn alone(on_black: u32, on_white: u32) -> u32 {
    let part = |color: u32, i: u32| (color >> (8 * i) & 255) as i32;
    let solid = (0..3).map(|i| 255 - (part(on_white, i) - part(on_black, i))).max().unwrap_or(0);
    // Parts of old pointers turn the color below around, which one picture cannot say.
    if solid > 255 {
        return 0xFF00_0000;
    }
    if solid <= 0 {
        return 0;
    }
    (0..3).fold((solid as u32) << 24, |all, i| all | ((part(on_black, i) * 255 / solid).clamp(0, 255) as u32) << (8 * i))
}

unsafe fn draw_at(pixels: &mut [u32], area: Rect, pointer: HCURSOR, place: Rect) {
    let part = place.intersect(Rect::new(0, 0, area.w, area.h));
    let Some(mut picture) = Picture::new(part.w, part.h) else { return };
    let rows = |y: i32| ((part.y + y) * area.w + part.x) as usize;
    for y in 0..part.h {
        picture.pixels_mut()[(y * part.w) as usize..][..part.w as usize].copy_from_slice(&pixels[rows(y)..][..part.w as usize]);
    }
    DrawIconEx(picture.dc, place.x - part.x, place.y - part.y, pointer, place.w, place.h, 0, null_mut(), DI_NORMAL);
    for y in 0..part.h {
        let row = &picture.pixels()[(y * part.w) as usize..][..part.w as usize];
        for (to, from) in pixels[rows(y)..].iter_mut().zip(row) {
            *to = from | 0xFF00_0000;
        }
    }
}

/// From the file of the theme, with the place that points. The caller frees it.
unsafe fn load_large(name: &str, w: i32, h: i32) -> Option<(HCURSOR, i32, i32)> {
    let (key, name) = (wide(FOLDER), wide(name));
    let mut file = [0u16; 1024];
    let mut size = size_of_val(&file) as u32;
    // Windows also fills in names like %SystemRoot%.
    if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), file.as_mut_ptr() as _, &mut size) != 0 || file[0] == 0 {
        return None;
    }
    let pointer = LoadImageW(null_mut(), file.as_ptr(), IMAGE_CURSOR, w, h, LR_LOADFROMFILE);
    if pointer.is_null() {
        return None;
    }
    match measure(pointer) {
        Some((wide, high, x, y)) if (wide, high) == (w, h) => Some((pointer, x, y)),
        _ => {
            DestroyCursor(pointer);
            None
        }
    }
}

unsafe fn measure(pointer: HCURSOR) -> Option<(i32, i32, i32, i32)> {
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(pointer, &mut info) == 0 {
        return None;
    }
    let mut bitmap: BITMAP = std::mem::zeroed();
    let has_color = !info.hbmColor.is_null();
    let found = GetObjectW(if has_color { info.hbmColor } else { info.hbmMask }, size_of::<BITMAP>() as i32, &mut bitmap as *mut BITMAP as _);
    DeleteObject(info.hbmMask);
    DeleteObject(info.hbmColor);
    // Without colors there are two pictures above each other.
    let height = if has_color { bitmap.bmHeight } else { bitmap.bmHeight / 2 };
    (found != 0).then_some((bitmap.bmWidth, height, info.xHotspot as i32, info.yHotspot as i32))
}

/// How much larger than what programs get the pointer is on the screen.
unsafe fn scale(now: &CURSORINFO) -> f64 {
    let chosen = setting::<4>(FOLDER, "CursorBaseSize").map_or(32, u32::from_le_bytes).clamp(32, 256);
    let (mut dpi, mut same) = (96, 96);
    GetDpiForMonitor(MonitorFromPoint(now.ptScreenPos, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    let (there, handed) = (GetSystemMetricsForDpi(SM_CXCURSOR, dpi), GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForSystem()).max(1));
    f64::from(chosen) / 32.0 * f64::from(there) / f64::from(handed)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The arrow of Windows with its corner here.
    pub fn arrow(x: i32, y: i32) -> Shown {
        // SAFETY: Windows keeps its own pointers.
        let pointer = unsafe { LoadCursorW(null_mut(), 32512usize as _) };
        Shown { pointer, handed: pointer, is_own: false, place: Rect::new(x, y, 32, 32) }
    }

    #[test]
    fn the_color_of_a_pointer_without_what_is_below() {
        assert_eq!(alone(0xFF00_0000, 0xFFFF_FFFF), 0);
        assert_eq!(alone(0xFF20_4060, 0xFF20_4060), 0xFF20_4060);
        // Half white, and a part that turns colors around.
        assert_eq!(alone(0xFF80_8080, 0xFFFF_FFFF), 0x80FF_FFFF);
        assert_eq!(alone(0xFFFF_FFFF, 0xFF00_0000), 0xFF00_0000);
    }
}
