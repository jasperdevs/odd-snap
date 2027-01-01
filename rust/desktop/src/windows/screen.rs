//! The monitors, and pictures of them.

use super::graphics_card::GraphicsCard;
use super::picture::{make_rows, Picture};
use super::registry::setting;
use super::surface::dpi_of;
use super::{pointer, white};
use crate::handle::Handle;
use crate::screen::{is_compatible, Monitor};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::light::{is_black, is_black_part};
use oddsnap_core::look::{Color, Look, Style};
use oddsnap_recording::windows::screen::{can_read_windows, read_monitor};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::Duration;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How long a capture waits for the card before it copies the screen.
const PATIENCE: Duration = Duration::from_millis(40);

/// Kept, because opening it takes longer than a picture.
static CARD: Mutex<Option<GraphicsCard>> = Mutex::new(None);
/// The card is there before it is needed, and stays.
static STAYS_READY: AtomicBool = AtomicBool::new(false);

fn rect(r: RECT) -> Rect {
    Rect::edges(r.left, r.top, r.right, r.bottom)
}

fn info_of(monitor: HMONITOR) -> Option<MONITORINFOEXW> {
    // SAFETY: Windows gets the real size.
    unsafe {
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        (GetMonitorInfoW(monitor, &mut info.monitorInfo) != 0).then_some(info)
    }
}

/// How often it shows a new picture. 0 and 1 stand for what the monitor does by itself.
fn refresh_rate(name: &[u16; 32]) -> u32 {
    // SAFETY: Windows gets the real size, and the name ends with a zero.
    unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        let found = EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0;
        Some(mode.dmDisplayFrequency).filter(|rate| found && *rate > 1).unwrap_or(60)
    }
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        (*(list as *mut Vec<HMONITOR>)).push(monitor);
        1
    }
    let mut list: Vec<HMONITOR> = Vec::new();
    // SAFETY: the list lives until EnumDisplayMonitors is done.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), &mut list as *mut Vec<HMONITOR> as LPARAM) };
    let one = |monitor: HMONITOR| {
        let info = info_of(monitor)?;
        Some(Monitor {
            id: monitor as usize as u64,
            area: rect(info.monitorInfo.rcMonitor),
            work: rect(info.monitorInfo.rcWork),
            // SAFETY: a monitor that is gone gives the usual number.
            scale: unsafe { dpi_of(monitor) } as f32 / 96.0,
            is_main: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            refresh_rate: refresh_rate(&info.szDevice),
        })
    };
    let mut all: Vec<Monitor> = list.into_iter().filter_map(one).collect();
    all.sort_by_key(|monitor| !monitor.is_main);
    all
}

/// The next picture takes a new one, which is slower.
pub fn let_go_of_card() {
    *CARD.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn can_span() -> bool {
    true
}

pub fn can_capture() -> bool {
    true
}

pub fn ask_to_capture() {}

pub fn grab(area: Rect, pointer: bool) -> Result<Image, String> {
    let mut pixels = grab_all(area).ok_or("Windows gave no picture of the screen.")?;
    if pointer {
        pointer::draw(&mut pixels, area);
    }
    Ok(Image { pixels, width: area.w, height: area.h })
}

fn grab_all(area: Rect) -> Option<Vec<u32>> {
    if is_compatible() {
        return copy_from_screen(area);
    }
    let monitors: Vec<Monitor> = monitors().into_iter().filter(|monitor| !monitor.area.intersect(area).is_empty()).collect();
    let mut card = CARD.lock().unwrap_or_else(PoisonError::into_inner);
    if let [one] = &monitors[..] {
        if one.area == area {
            return grab_monitor(&mut card, one);
        }
    }
    // Between monitors of different sizes there is nothing.
    let mut all = vec![0xFF00_0000; usize::try_from(area.w).ok()? * usize::try_from(area.h).ok()?];
    for monitor in &monitors {
        copy_part(&grab_monitor(&mut card, monitor)?, monitor.area, &mut all, area, monitor.area.intersect(area));
    }
    Some(all)
}

/// `part` of the screen, from a picture of one place into one of another.
fn copy_part(picture: &[u32], place: Rect, to: &mut [u32], area: Rect, part: Rect) {
    for y in part.y..part.bottom() {
        let from = (y - place.y) as usize * place.w as usize + (part.x - place.x) as usize;
        let start = (y - area.y) as usize * area.w as usize + (part.x - area.x) as usize;
        to[start..][..part.w as usize].copy_from_slice(&picture[from..][..part.w as usize]);
    }
}

/// Opening the card takes several times as long as a capture, so it is only used for those when it is open already.
pub fn stay_ready(stays: bool) {
    STAYS_READY.store(stays, Ordering::Relaxed);
    if stays {
        open_card_soon();
    }
}

fn open_card_soon() {
    std::thread::spawn(|| {
        let mut card = CARD.lock().unwrap_or_else(PoisonError::into_inner);
        if STAYS_READY.load(Ordering::Relaxed) && card.as_ref().is_none_or(GraphicsCard::is_gone) {
            *card = GraphicsCard::new();
        }
    });
}

/// From the card if that is open and nobody else uses it. None is no problem: then the screen is copied.
fn read_from_open_card(monitor: &Monitor) -> Option<Vec<u32>> {
    let mut card = match CARD.try_lock() {
        Ok(card) => card,
        Err(TryLockError::Poisoned(card)) => card.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    if card.as_ref().is_some_and(GraphicsCard::is_gone) {
        *card = None;
        drop(card);
        if STAYS_READY.load(Ordering::Relaxed) {
            open_card_soon();
        }
        return None;
    }
    let (w, h) = (monitor.area.w as u32, monitor.area.h as u32);
    card.as_mut()?.read_within(monitor.id as usize as HMONITOR, w, h, PATIENCE).filter(|pixels| !is_black(pixels, w as usize))
}

pub fn grab_quickly(area: Rect, pointer: bool) -> Result<Image, String> {
    if is_compatible() {
        return grab(area, pointer);
    }
    let monitors = monitors();
    let whole = monitors.iter().find(|monitor| monitor.area == area);
    if let Some(mut pixels) = whole.and_then(read_from_open_card) {
        if pointer {
            pointer::draw(&mut pixels, area);
        }
        return Ok(Image { pixels, width: area.w, height: area.h });
    }
    let Some(mut pixels) = copy_from_screen(area) else { return grab(area, pointer) };
    let (full, is_ordinary) = front_window();
    for monitor in monitors {
        let part = monitor.area.intersect(area);
        if part.is_empty() {
            continue;
        }
        // A plain copy has wrong colors with HDR, and misses some games that have the screen to themselves.
        let misses_game = || {
            let stride = area.w as usize;
            let start = (part.y - area.y) as usize * stride + (part.x - area.x) as usize;
            is_black_part(&pixels[start..], stride, part.w as usize, part.h as usize) || !is_ordinary && may_have_game()
        };
        let is_wrong = info_of(monitor.id as usize as HMONITOR).is_some_and(|info| white::mixes_light(&info.szDevice));
        if is_wrong || full.intersect(monitor.area) == monitor.area && misses_game() {
            let better = grab_monitor(&mut CARD.lock().unwrap_or_else(PoisonError::into_inner), &monitor);
            if let Some(better) = better {
                if monitor.area == area {
                    pixels = better;
                } else {
                    copy_part(&better, monitor.area, &mut pixels, area, part);
                }
            }
        }
    }
    if pointer {
        pointer::draw(&mut pixels, area);
    }
    Ok(Image { pixels, width: area.w, height: area.h })
}

#[cfg(test)]
pub fn is_mixing_light(monitor: u64) -> bool {
    info_of(monitor as usize as HMONITOR).is_some_and(|info| white::mixes_light(&info.szDevice))
}

/// On a thread that is new, so Windows does not know yet that it wants real pixels.
pub fn grab_beside(area: Rect, pointer: bool) -> Result<Image, String> {
    super::this_pc::use_real_pixels();
    grab_quickly(area, pointer)
}

/// Whether a game may have the screen to itself. Windows that come above it disturb that.
pub fn is_full(area: Rect) -> bool {
    let (full, is_ordinary) = front_window();
    !is_ordinary && !full.is_empty() && monitors().iter().any(|monitor| !monitor.area.intersect(area).is_empty() && full.intersect(monitor.area) == monitor.area)
}

/// The place of the window that has the keyboard, in any program, and whether it is only maximized. Such a window also
/// fills the monitor when the taskbar hides itself, but it is no game that has the screen to itself.
fn front_window() -> (Rect, bool) {
    let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: Windows writes one rectangle, or nothing when there is no such window.
    unsafe {
        let window = GetForegroundWindow();
        GetWindowRect(window, &mut area);
        (rect(area), IsZoomed(window) != 0 && GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION)
    }
}

/// Windows asks the taskbar, which can need half a second when it has something else to do, as right after a capture.
/// Without an answer the graphics card is asked for the picture: it is right with a game and without one.
fn may_have_game() -> bool {
    let (answer, has_game) = std::sync::mpsc::channel();
    std::thread::spawn(move || answer.send(super::this_pc::has_game()));
    has_game.recv_timeout(Duration::from_millis(40)).unwrap_or(true)
}

fn grab_monitor(card: &mut Option<GraphicsCard>, monitor: &Monitor) -> Option<Vec<u32>> {
    if card.as_ref().is_none_or(GraphicsCard::is_gone) {
        *card = GraphicsCard::new();
    }
    let (w, h) = (monitor.area.w as u32, monitor.area.h as u32);
    let read = card.as_mut().and_then(|card| card.read(monitor.id as usize as HMONITOR, w, h));
    let shows_something = |pixels: &Vec<u32>| !is_black(pixels, w as usize);
    if read.as_ref().is_some_and(shows_something) {
        return read;
    }
    let other = |only_hdr| read_monitor(monitor.area, only_hdr, white::level).ok().filter(shows_something);
    // With HDR a copy of the screen has wrong colors, so it comes last.
    if let Some(pixels) = other(true) {
        return Some(pixels);
    }
    let copied = copy_from_screen(monitor.area);
    if copied.as_ref().is_some_and(shows_something) {
        return copied;
    }
    // Each way misses some games and videos. When all of them are black, the screen is.
    other(false).or(read).or(copied)
}

pub fn copy_from_screen(area: Rect) -> Option<Vec<u32>> {
    let picture = Picture::new(area.w, area.h)?;
    let copied = std::thread::scope(|scope| {
        // Windows first draws the screen for it, and only then writes here.
        let beside = std::thread::Builder::new().spawn_scoped(scope, || picture.get_ready());
        drop(beside);
        // SAFETY: the DC is given back, and the picture is as large as what is copied.
        unsafe {
            let screen = GetDC(null_mut());
            let copied = BitBlt(picture.dc, 0, 0, area.w, area.h, screen, area.x, area.y, SRCCOPY);
            ReleaseDC(null_mut(), screen);
            copied != 0
        }
    });
    let (pixels, width) = (picture.pixels(), area.w as usize);
    copied.then(|| make_rows(width, area.h as usize, |y, row| solid(&pixels[y * width..][..width], row)))
}

/// Without anything to see through.
pub fn solid(from: &[u32], to: &mut [u32]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = from | 0xFF00_0000;
    }
}

pub fn grab_window(window: Handle) -> Result<Image, String> {
    if !can_read_windows() {
        return Err("This Windows cannot give a window alone.".into());
    }
    let mut card = CARD.lock().unwrap_or_else(PoisonError::into_inner);
    if card.as_ref().is_none_or(GraphicsCard::is_gone) {
        *card = GraphicsCard::new();
    }
    card.as_ref().ok_or("There is no graphics card.")?.read_window(window.0 as usize as _)
}

pub fn pointer_picture() -> Option<(Image, Point)> {
    pointer::picture()
}

pub use pointer::{find as see_pointer, Shown};

pub fn draw_pointer(pixels: &mut [u32], area: Rect) {
    pointer::draw(pixels, area);
}

pub const STYLE: Style = Style::Windows;

pub fn is_dark() -> bool {
    setting::<4>(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").is_none_or(|light| light == [0; 4])
}

pub fn accent() -> Option<Color> {
    let all = setting::<32>(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentPalette")?;
    // From light to dark. Windows itself uses the second one on dark and the fifth one on light.
    let from = if is_dark() { 4 } else { 16 };
    Some(Color::rgb(all[from], all[from + 1], all[from + 2]))
}

pub fn has_contrast() -> bool {
    // SAFETY: the struct says its own size, and Windows fills it in.
    unsafe {
        let mut contrast: HIGHCONTRASTW = std::mem::zeroed();
        contrast.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, &mut contrast as *mut _ as _, 0) != 0 && contrast.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}

pub fn contrast_theme(scale: f32) -> Option<Look> {
    let [window, text, chosen, on_chosen] = [COLOR_WINDOW, COLOR_WINDOWTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT].map(|which| {
        // SAFETY: only asks for a number.
        let [r, g, b, _] = unsafe { GetSysColor(which) }.to_le_bytes();
        Color::rgb(r, g, b)
    });
    has_contrast().then(|| Look::of_contrast_theme(window, text, chosen, on_chosen, scale))
}

pub fn reduces_motion() -> bool {
    let mut moves = 1i32;
    // SAFETY: Windows writes one BOOL.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moves as *mut i32 as _, 0) };
    moves == 0
}

pub fn wallpaper() -> Option<std::path::PathBuf> {
    let mut path = [0u16; 1024];
    // SAFETY: Windows gets the real length.
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, path.as_mut_ptr() as _, 0) };
    let end = path.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&path[..end]).into()).filter(|path: &std::path::PathBuf| path.is_file())
}

pub fn asks_for_wallpaper() -> bool {
    false
}

pub fn wallpaper_anyway() -> Option<std::path::PathBuf> {
    wallpaper()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_monitor_is_first() {
        let all = monitors();
        assert!(all.first().is_none_or(|monitor| monitor.is_main && monitor.refresh_rate > 1 && monitor.scale >= 1.0));
        assert!(all.iter().all(|monitor| monitor.area.intersect(monitor.work) == monitor.work));
    }

    #[test]
    fn a_window_that_is_not_there_gives_no_picture() {
        assert!(grab_window(Handle(0)).is_err());
    }
}
