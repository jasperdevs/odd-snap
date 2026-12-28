//! The windows on the screen, from the top one down, so a click can take one. As in `WindowDetector.cs`.

use oddsnap_core::capture::Window;
use oddsnap_core::geometry::Rect;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NOT_WINDOWS: [&str; 7] =
    ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "NotifyIconOverflowWindow", "tooltips_class32", "#32768"];

/// `area` is what the capture covers, and `except` is the window of the capture itself.
pub fn all(area: Rect, except: HWND) -> Vec<Window> {
    handles().into_iter().filter(|window| *window != except).filter_map(|window| look_at(window, area, "")).collect()
}

fn handles() -> Vec<HWND> {
    unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
        (*(list as *mut Vec<HWND>)).push(window);
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the list lives until EnumWindows is done.
    unsafe { EnumWindows(Some(add), &mut windows as *mut Vec<HWND> as LPARAM) };
    windows
}

/// The window that covers exactly this part of the screen.
pub fn at(area: Rect) -> Option<HWND> {
    handles().into_iter().find(|window| look_at(*window, Rect::EMPTY, "").is_some_and(|w| w.can_be_taken && w.area == area))
}

/// Where the window in front is on the screen, or why it cannot be captured.
pub fn in_front(except: HWND) -> Result<(HWND, Rect), &'static str> {
    // SAFETY: these only ask, and may get a window that is gone.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return Err("Couldn't find the active window. Focus a visible app window and try again.");
        }
        if window == except {
            return Err("OddSnap cannot capture its own capture controls. Focus another visible window and try again.");
        }
        if IsIconic(window) != 0 {
            return Err("The active window is minimized. Restore it and try active-window capture again.");
        }
        let mut hidden = 0i32;
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, &mut hidden as *mut i32 as _, 4);
        if IsWindowVisible(window) == 0 || hidden != 0 {
            return Err("The active window is hidden or on another desktop. Focus a visible window and try again.");
        }
        // The window in use is meant, so it may do without a title, as some games do.
        look_at(window, Rect::EMPTY, "untitled")
            .filter(|window| window.can_be_taken)
            .map(|found| (window, found.area))
            .ok_or("The active window is not a regular capturable window. Focus a visible app window or use region capture.")
    }
}

fn look_at(window: HWND, area: Rect, no_title: &str) -> Option<Window> {
    // SAFETY: a window that is gone only makes these fail, and each gets the size of its buffer.
    unsafe {
        let mut hidden = 0i32;
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, &mut hidden as *mut i32 as _, 4);
        if IsWindowVisible(window) == 0 || hidden != 0 {
            return None;
        }
        let (mut visible, mut whole): (RECT, RECT) = std::mem::zeroed();
        DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut visible as *mut RECT as _, size_of::<RECT>() as u32);
        GetWindowRect(window, &mut whole);
        let edges = |r: RECT| Rect::edges(r.left, r.top, r.right, r.bottom);
        let place = choose(edges(visible), edges(whole));
        if place.w <= 2 || place.h <= 2 {
            return None;
        }
        let mut text = [0u16; 256];
        let length = GetClassNameW(window, text.as_mut_ptr(), 256).max(0) as usize;
        let class = String::from_utf16_lossy(&text[..length]);
        let length = GetWindowTextW(window, text.as_mut_ptr(), 256).max(0) as usize;
        let title = if length == 0 { no_title.to_owned() } else { String::from_utf16_lossy(&text[..length]) };
        let (style, more) = (GetWindowLongW(window, GWL_STYLE) as u32, GetWindowLongW(window, GWL_EXSTYLE) as u32);
        // It can close while it is being looked at. Then it has no title and no styles, and would seem to cover others.
        if IsWindow(window) == 0 {
            return None;
        }
        let can_be_taken = match judge(style, more, &class, &title) {
            Judged::Ignore => return None,
            judged => judged == Judged::Take,
        };
        let place = Rect::new(place.x - area.x, place.y - area.y, place.w, place.h);
        Some(Window { area: place, can_be_taken })
    }
}

/// Windows has an invisible edge around most windows. A larger difference is something else, like a drawer.
fn choose(visible: Rect, whole: Rect) -> Rect {
    if whole.w <= 2 || whole.h <= 2 {
        return visible;
    }
    if visible.w <= 2 || visible.h <= 2 {
        return whole;
    }
    let inset = [visible.x - whole.x, visible.y - whole.y, whole.right() - visible.right(), whole.bottom() - visible.bottom()];
    if inset.iter().all(|i| *i >= 0) && inset.iter().any(|i| *i >= 12) { whole } else { visible }
}

#[derive(Debug, PartialEq, Eq)]
enum Judged {
    Take,
    /// Cannot be taken, and what is below it is covered.
    Covers,
    Ignore,
}

fn judge(style: u32, more: u32, class: &str, title: &str) -> Judged {
    let is_app = more & WS_EX_APPWINDOW != 0;
    if more & WS_EX_TRANSPARENT != 0 || NOT_WINDOWS.iter().any(|name| name.eq_ignore_ascii_case(class)) {
        return Judged::Ignore;
    }
    let is_tool = more & (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) != 0;
    if style & (WS_CHILD | WS_DISABLED) != 0 || !is_app && (is_tool || title.trim().is_empty()) {
        return Judged::Covers;
    }
    Judged::Take
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_windows_can_be_taken() {
        assert_eq!(judge(WS_OVERLAPPEDWINDOW, 0, "Notepad", "Notes"), Judged::Take);
        assert_eq!(judge(WS_OVERLAPPEDWINDOW, 0, "Notepad", " "), Judged::Covers);
        assert_eq!(judge(WS_POPUP, WS_EX_APPWINDOW | WS_EX_TOOLWINDOW, "Game", ""), Judged::Take);
        assert_eq!(judge(WS_POPUP, WS_EX_TOOLWINDOW, "Panel", "Panel"), Judged::Covers);
        assert_eq!(judge(WS_POPUP | WS_DISABLED, 0, "Main", "Behind a dialog"), Judged::Covers);
        assert_eq!(judge(WS_POPUP, WS_EX_TRANSPARENT, "Overlay", "Overlay"), Judged::Ignore);
        assert_eq!(judge(WS_POPUP, 0, "shell_traywnd", ""), Judged::Ignore);
    }

    #[test]
    fn invisible_edges_do_not_count() {
        let whole = Rect::new(100, 100, 800, 600);
        assert_eq!(choose(Rect::new(107, 100, 786, 593), whole), Rect::new(107, 100, 786, 593));
        assert_eq!(choose(Rect::new(120, 100, 700, 593), whole), whole);
        assert_eq!(choose(Rect::EMPTY, whole), whole);
        assert_eq!(choose(Rect::new(90, 100, 700, 500), whole), Rect::new(90, 100, 700, 500));
    }

    /// Looks at one window on the real screen, only in memory. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn corners_of_a_real_window() {
        crate::windows_app::use_real_pixels();
        let of = |window: &HWND| look_at(*window, Rect::EMPTY, "").filter(|w| w.can_be_taken && w.area.w > 300 && (300..1300).contains(&w.area.h)).map(|w| (*window, w.area));
        let (window, area) = handles().iter().find_map(of).expect("a window");
        let card = crate::graphics_card::GraphicsCard::new().unwrap();
        let first = std::time::Instant::now();
        let _ = card.read_window(window);
        println!("the first took {:?}", first.elapsed());
        let start = std::time::Instant::now();
        let alone = card.read_window(window).unwrap();
        println!("read {}x{} of {}x{} in {:?}", alone.width, alone.height, area.w, area.h, start.elapsed());
        let mut picture = oddsnap_core::image::Image { pixels: vec![0xFF80_8080; (area.w * area.h) as usize], width: area.w, height: area.h };
        let changed = oddsnap_core::corners::round(&mut picture, &alone);
        let solid: Vec<u32> = (0..12).map(|i| picture.pixels[(i * area.w + i) as usize] >> 24).collect();
        println!("changed {changed}, how solid from the corner inwards: {solid:?}");
    }
}
