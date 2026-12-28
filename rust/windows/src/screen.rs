//! The monitor under the pointer, and a picture of it.

use crate::graphics_card::GraphicsCard;
use crate::{pane_window, pointer, white};
use oddsnap_core::canvas::make_opaque;
use oddsnap_core::geometry::Rect;
use oddsnap_core::light::is_black;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::settings::Settings;
use oddsnap_recording::windows::screen::read_monitor;
use std::ptr::{null, null_mut};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Clone, Copy)]
pub struct Monitor {
    pub handle: HMONITOR,
    pub area: Rect,
    /// Without the taskbar.
    pub work: Rect,
    pub scale: f32,
}

// A handle is only a number for Windows, which every thread may use.
unsafe impl Send for Monitor {}

fn rect(r: RECT) -> Rect {
    Rect::edges(r.left, r.top, r.right, r.bottom)
}

impl Monitor {
    /// The one Windows has for it, like `\\\\.\\DISPLAY1`.
    pub fn name(&self) -> [u16; 32] {
        // SAFETY: Windows gets the real size.
        unsafe {
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            GetMonitorInfoW(self.handle, &mut info.monitorInfo);
            info.szDevice
        }
    }

    pub fn under_pointer() -> Option<Self> {
        // SAFETY: plain calls that fill in what they are given.
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p); // stays 0, 0 on a hidden desktop, which is on the main monitor
            Self::of(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY))
        }
    }

    pub fn all() -> Vec<Self> {
        unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
            (*(list as *mut Vec<HMONITOR>)).push(monitor);
            1
        }
        let mut list: Vec<HMONITOR> = Vec::new();
        // SAFETY: the list lives until EnumDisplayMonitors is done.
        unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), &mut list as *mut Vec<HMONITOR> as LPARAM) };
        list.into_iter().filter_map(Self::of).collect()
    }

    fn of(handle: HMONITOR) -> Option<Self> {
        // SAFETY: plain calls that fill in what they are given.
        unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(handle, &mut info) == 0 {
                return None;
            }
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            Some(Self { handle, area: rect(info.rcMonitor), work: rect(info.rcWork), scale: dpi as f32 / 96.0 })
        }
    }
}

/// What the capture screen shows, and which part of all monitors that is.
pub fn grab_for(card: &mut Option<GraphicsCard>, monitor: &Monitor, settings: &Settings) -> Option<(Vec<u32>, Rect)> {
    let mut monitors = if settings.all_monitors { Monitor::all() } else { Vec::new() };
    if monitors.len() < 2 {
        monitors = vec![*monitor];
    }
    let area = monitors.iter().fold(Rect::EMPTY, |all, m| all.union(m.area));
    let mut pixels = match &monitors[..] {
        _ if settings.compatible => copy_from_screen(area)?,
        [one] => grab(card, one)?.0,
        _ => {
            // Between monitors of different sizes there is nothing.
            let mut all = vec![0xFF00_0000; area.w as usize * area.h as usize];
            for monitor in &monitors {
                let (part, place) = (grab(card, monitor)?.0, monitor.area);
                for (y, row) in part.chunks_exact(place.w as usize).enumerate() {
                    let start = (place.y - area.y) as usize + y;
                    all[start * area.w as usize + (place.x - area.x) as usize..][..row.len()].copy_from_slice(row);
                }
            }
            all
        }
    };
    if settings.show_pointer {
        pointer::draw(&mut pixels, area);
    }
    Some((pixels, area))
}

/// Also says whether it came from the graphics card.
pub fn grab(card: &mut Option<GraphicsCard>, monitor: &Monitor) -> Option<(Vec<u32>, bool)> {
    if card.as_ref().is_none_or(GraphicsCard::is_gone) {
        *card = GraphicsCard::new();
    }
    let (w, h) = (monitor.area.w as u32, monitor.area.h as u32);
    let read = card.as_mut().and_then(|card| card.read(monitor.handle, w, h));
    let shows_something = |pixels: &Vec<u32>| !is_black(pixels, w as usize);
    if read.as_ref().is_some_and(shows_something) {
        return read.map(|pixels| (pixels, true));
    }
    let other = |only_hdr| read_monitor(monitor.area, only_hdr, white::level).ok().filter(shows_something);
    // With HDR a copy of the screen has wrong colors, so it comes last.
    if let Some(pixels) = other(true) {
        return Some((pixels, true));
    }
    let copied = copy_from_screen(monitor.area);
    if copied.as_ref().is_some_and(shows_something) {
        return copied.map(|pixels| (pixels, false));
    }
    // Each way misses some games and videos. When all of them are black, the screen is.
    other(false).or(read).map(|pixels| (pixels, true)).or(copied.map(|pixels| (pixels, false)))
}

pub fn copy_from_screen(area: Rect) -> Option<Vec<u32>> {
    let picture = Picture::new(area.w, area.h)?;
    // SAFETY: the DC is given back, and the picture is as large as what is copied.
    let copied = unsafe {
        let screen = GetDC(null_mut());
        let copied = BitBlt(picture.dc, 0, 0, area.w, area.h, screen, area.x, area.y, SRCCOPY);
        ReleaseDC(null_mut(), screen);
        if copied == 0 { eprintln!("copying the screen failed: {}", std::io::Error::last_os_error()); }
        copied != 0
    };
    let mut pixels = picture.pixels().to_vec();
    make_opaque(&mut pixels);
    copied.then_some(pixels)
}

/// Pixels that Windows can draw into a window.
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

    /// For a menu. Windows does not draw one that is still in use here, so nothing can be drawn with `dc` after this.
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
        // SAFETY: as above, and nobody else has them.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.data, self.len())
        }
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

pub fn setting<const N: usize>(key: &str, name: &str) -> Option<[u8; N]> {
    let (key, name) = (crate::wide(key), crate::wide(name));
    let (mut value, mut size) = ([0u8; N], N as u32);
    // SAFETY: Windows writes at most `size` bytes.
    let result = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_ANY, null_mut(), value.as_mut_ptr() as _, &mut size)
    };
    (result == 0 && size as usize == N).then_some(value)
}

/// The taskbar can be dark while programs are light.
pub fn is_taskbar_dark() -> bool {
    setting::<4>(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") != Some([1, 0, 0, 0])
}

/// Dark or light and the accent color, or a contrast theme, as chosen in the settings of Windows.
pub fn look(scale: f32) -> Look {
    if pane_window::has_contrast() {
        let [window, text, chosen, on_chosen] = [COLOR_WINDOW, COLOR_WINDOWTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT].map(|which| {
            // SAFETY: only asks for a number.
            let [r, g, b, _] = unsafe { GetSysColor(which) }.to_le_bytes();
            Color::rgb(r, g, b)
        });
        return Look::of_contrast_theme(window, text, chosen, on_chosen, scale);
    }
    let dark = setting::<4>(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some([0; 4]);
    // From light to dark. Windows itself uses the second one on dark and the fifth one on light.
    let accent = setting::<32>(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentPalette")
        .map(|all| if dark { [all[4], all[5], all[6]] } else { [all[16], all[17], all[18]] })
        .unwrap_or(if dark { [76, 194, 255] } else { [0, 95, 184] });
    Look::new(dark, Color::rgb(accent[0], accent[1], accent[2]), scale)
}

/// Draws a part of a picture into a window.
pub fn show(picture: &Picture, window: HDC, part: Rect) {
    // SAFETY: both DCs are valid for the length of the call.
    unsafe {
        BitBlt(window, part.x, part.y, part.w, part.h, picture.dc, part.x, part.y, SRCCOPY);
    }
}

pub fn invalidate(window: windows_sys::Win32::Foundation::HWND, part: Rect) {
    let r = RECT { left: part.x, top: part.y, right: part.right(), bottom: part.bottom() };
    // SAFETY: a window that is gone only makes this fail.
    unsafe { InvalidateRect(window, if part.is_empty() { null() } else { &r }, 0) };
}

pub fn is_on_a_monitor(area: Rect) -> bool {
    let r = RECT { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() };
    // SAFETY: only reads the rectangle.
    !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_null()
}
