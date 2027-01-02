//! Shows the flash of a capture in a window that Windows leaves out of every picture of the screen.

use super::surface::dpi_of;
use super::{white, wide};
use oddsnap_core::geometry::{Point, Rect};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// On a thread of its own, so nobody waits for it.
pub fn flash(area: Rect, outline: Option<Vec<Point>>, is_window: bool, length: f64, level: fn(f64) -> f64) {
    let middle = POINT { x: area.x + area.w / 2, y: area.y + area.h / 2 };
    // SAFETY: plain calls that fill in what they are given.
    let (scale, name) = unsafe {
        let monitor = MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        GetMonitorInfoW(monitor, &mut info.monitorInfo);
        (dpi_of(monitor) as f32 / 96.0, info.szDevice)
    };
    let level = if white::mixes_light(&name) { |ms| oddsnap_core::flash::level(ms, true) } else { level };
    std::thread::spawn(move || run(area, outline, is_window, scale, length, level));
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => DefWindowProcW(window, message, w, l),
    }
}

fn run(area: Rect, outline: Option<Vec<Point>>, is_window: bool, scale: f32, length: f64, level: fn(f64) -> f64) {
    let class = wide("OddSnapFlash");
    // SAFETY: the window belongs to this thread and is gone at the end. A region belongs to the window once it has it.
    unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hbrBackground: GetStockObject(WHITE_BRUSH) as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let window = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, area.x, area.y, area.w, area.h, null_mut(), null_mut(), module, null());
        // Rather no flash than one in a picture.
        if window.is_null() || SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) == 0 {
            DestroyWindow(window);
            return;
        }
        let round = (16.0 * scale) as i32;
        let region = match outline {
            None if !is_window => null_mut(),
            None => CreateRoundRectRgn(0, 0, area.w + 1, area.h + 1, round, round),
            Some(points) => {
                let points: Vec<POINT> = points.iter().map(|p| POINT { x: p.x, y: p.y }).collect();
                CreatePolygonRgn(points.as_ptr(), points.len() as i32, ALTERNATE)
            }
        };
        if !region.is_null() && SetWindowRgn(window, region, 0) == 0 {
            DeleteObject(region);
        }
        let show = |ms: f64| SetLayeredWindowAttributes(window, 0, (level(ms) * 255.0).round() as u8, LWA_ALPHA);
        show(0.0);
        ShowWindow(window, SW_SHOWNOACTIVATE);
        UpdateWindow(window);
        DwmFlush();
        let start = Instant::now();
        loop {
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            if ms >= length {
                break;
            }
            show(ms);
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            let frame = Instant::now();
            if DwmFlush() != 0 || frame.elapsed() < Duration::from_millis(1) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        DestroyWindow(window);
    }
}
