use super::long::{GetWindowLongPtrW, SetWindowLongPtrW};
use super::frames::FRAME;
use super::letters_typed::{self, letter};
use super::picture::{self, Picture};
use super::{cover, readable, wide};
pub use super::flash::flash;
use crate::surface::{InCaptures, Input, Kind, Listener, Start};
use crate::Handle;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::readable::Readable;
use oddsnap_drawing::Modifiers;
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{SetWindowThemeAttribute, WM_MOUSELEAVE, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWICON};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The numbers of the timers of a window start here, so 0 can be one.
const TIMERS: usize = 1000;
/// Looks whether something came above a window that covers the screen.
const ON_TOP: usize = 1;

pub fn of(window: Handle) -> HWND {
    window.0 as usize as HWND
}

pub fn handle(window: HWND) -> Handle {
    Handle(window as usize as u64)
}

struct Surface {
    window: Cell<HWND>,
    start: Start,
    /// Of the monitor it opened on. The sizes in `start` are for that one.
    opened_dpi: Cell<u32>,
    listener: Rc<Listener>,
    picture: RefCell<Option<Picture>>,
    color: Cell<Option<Color>>,
    opacity: Cell<u8>,
    is_shown: Cell<bool>,
    /// Where one that covers the screen is already, without anyone seeing it.
    ready: Cell<Option<Rect>>,
    wants_draw: Cell<bool>,
    cursor: Cell<Option<Cursor>>,
    caret: Cell<Option<Rect>>,
    readable: Rc<RefCell<Vec<Readable>>>,
    typed: RefCell<Typed>,
    mouse: RefCell<Mouse>,
}

#[derive(Default)]
struct Typed {
    /// The key was used, so its letter is not typed.
    skips_letter: bool,
    /// The first half of a letter that needs two.
    half: Option<u16>,
}

#[derive(Default)]
struct Mouse {
    held: Vec<MouseButton>,
    clicks: Clicks,
    at: Option<Point>,
    /// Parts of a turn of a fine wheel.
    wheel: i32,
}

/// How often a button was pressed in a row. Windows only counts to two.
#[derive(Clone, Copy, Debug, Default)]
struct Clicks {
    last: Option<(MouseButton, Point, u32)>,
    count: u32,
}

/// What is this long on one monitor, on another one.
fn on_dpi(length: i32, from: u32, to: u32) -> i32 {
    if from == 0 || to == 0 { length } else { (i64::from(length) * i64::from(to) / i64::from(from)) as i32 }
}

impl Clicks {
    /// With what Windows says about a click of two.
    fn press(&mut self, button: MouseButton, at: Point) -> u32 {
        // SAFETY: only asks for settings and a time.
        let (now, longest, w, h) =
            unsafe { (GetMessageTime() as u32, GetDoubleClickTime(), GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK)) };
        self.add(button, at, now, longest, (w, h))
    }

    fn add(&mut self, button: MouseButton, at: Point, now: u32, longest: u32, (w, h): (i32, i32)) -> u32 {
        let is_next = self.last.is_some_and(|(before, p, then)| {
            before == button && now.wrapping_sub(then) <= longest && (at.x - p.x).abs() * 2 <= w && (at.y - p.y).abs() * 2 <= h
        });
        self.count = if is_next { self.count + 1 } else { 1 };
        self.last = Some((button, at, now));
        self.count
    }
}

/// Whole steps of a wheel. A turn the other way starts again.
fn wheel_steps(rest: &mut i32, turned: i32) -> i32 {
    if rest.signum() * turned.signum() < 0 {
        *rest = 0;
    }
    *rest += turned;
    let steps = *rest / WHEEL_DELTA as i32;
    *rest -= steps * WHEEL_DELTA as i32;
    steps
}

thread_local! {
    static OPEN: RefCell<Vec<Rc<Surface>>> = const { RefCell::new(Vec::new()) };
    static KEEPS_OUT: Cell<bool> = const { Cell::new(false) };
}

fn get(window: Handle) -> Option<Rc<Surface>> {
    OPEN.with_borrow(|open| open.iter().find(|one| handle(one.window.get()) == window).cloned())
}

fn edges(area: Rect) -> RECT {
    RECT { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() }
}

fn rect(area: RECT) -> Rect {
    Rect::edges(area.left, area.top, area.right, area.bottom)
}

fn styles(start: &Start) -> (u32, u32) {
    let through = if start.is_click_through { WS_EX_TRANSPARENT | WS_EX_LAYERED } else { 0 };
    let blends = if start.blends { WS_EX_LAYERED } else { 0 };
    let from_the_right = if start.right_to_left { WS_EX_RTLREADING } else { 0 };
    let (style, more) = match &start.kind {
        Kind::Cover => (WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW),
        Kind::Float => (WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE),
        Kind::Titled { smallest, largest, owner, is_on_top, is_tool, .. } => {
            let sized = if smallest == largest { 0 } else { WS_THICKFRAME | if largest.0 == i32::MAX { WS_MAXIMIZEBOX } else { 0 } };
            let minimizes = if owner.is_null() { WS_MINIMIZEBOX } else { 0 };
            let kind = if !owner.is_null() { WS_EX_DLGMODALFRAME } else if *is_tool { 0 } else { WS_EX_APPWINDOW };
            (WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | sized | minimizes, kind | if *is_on_top { WS_EX_TOPMOST } else { 0 })
        }
    };
    (style, more | through | blends | from_the_right)
}

/// With what is around the inside.
fn outside(style: u32, dpi: u32, inside: Rect) -> Rect {
    if style & WS_CAPTION != WS_CAPTION {
        return inside;
    }
    let mut around = edges(inside);
    // SAFETY: changes the rectangle.
    unsafe { AdjustWindowRectExForDpi(&mut around, style, 0, 0, dpi) };
    rect(around)
}

pub fn frame(scale: f32, can_be_sized: bool) -> [i32; 4] {
    let style = WS_CAPTION | WS_SYSMENU | if can_be_sized { WS_THICKFRAME } else { 0 };
    let around = outside(style, (scale * 96.0).round() as u32, Rect::EMPTY);
    [-around.x, -around.y, around.right(), around.bottom()]
}

pub fn open(start: Start, listener: Rc<Listener>) -> Option<Handle> {
    let (style, more) = styles(&start);
    let (title, owner, is_tool) = match &start.kind {
        Kind::Titled { title, owner, is_tool, .. } => (title.clone(), of(*owner), *is_tool),
        _ => (String::new(), null_mut(), false),
    };
    let has_title = matches!(start.kind, Kind::Titled { .. });
    let (class, title) = (wide("OddSnapSurface"), wide(&title));
    let in_captures = start.in_captures;
    let is_cover = start.kind == Kind::Cover;
    // Such as the bar of a capture that is still coming.
    let is_early = start.is_click_through && in_captures == InCaptures::Never;
    // SAFETY: the texts live until the window is made. It owns the box, which is freed when it is gone.
    let window = unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hIcon: LoadIconW(module, std::ptr::dangling()),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        // One without an owner would be in the taskbar.
        let behind = if is_tool && owner.is_null() {
            CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), module, null())
        } else {
            owner
        };
        let at = start.area;
        let monitor = MonitorFromRect(&edges(at), MONITOR_DEFAULTTONEAREST);
        let place = outside(style, dpi_of(monitor), at);
        let window = CreateWindowExW(more, class.as_ptr(), title.as_ptr(), style, place.x, place.y, place.w, place.h, behind, null_mut(), module, null());
        if window.is_null() {
            return None;
        }
        let surface = Rc::new(Surface {
            window: Cell::new(window),
            start,
            opened_dpi: Cell::new(GetDpiForWindow(window)),
            listener,
            picture: RefCell::default(),
            color: Cell::default(),
            opacity: Cell::new(255),
            is_shown: Cell::default(),
            ready: Cell::default(),
            wants_draw: Cell::default(),
            cursor: Cell::new(Some(Cursor::Arrow)),
            caret: Cell::default(),
            readable: Rc::default(),
            typed: RefCell::default(),
            mouse: RefCell::default(),
        });
        OPEN.with_borrow_mut(|open| open.push(surface.clone()));
        SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(Box::new(surface)) as isize);
        window
    };
    letters_typed::allow(window, false);
    // Whoever shares the screen or records it never shows one that covers everything.
    let stays_out = (is_cover || in_captures == InCaptures::Never || in_captures == InCaptures::Usually && KEEPS_OUT.get())
        // For scripts/steps.ps1, which takes pictures of the capture screen itself.
        && std::env::var_os("ODDSNAP_IN_PICTURES").is_none();
    // SAFETY: the windows belong to this thread.
    unsafe {
        if stays_out && SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) == 0 && in_captures == InCaptures::Never {
            DestroyWindow(window);
            return None;
        }
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        if is_cover || is_early {
            cover::no_transitions(window);
        }
        if has_title {
            // Only the title is in the bar, as in Windows Settings. The taskbar still shows the icon.
            let no_icon = WTA_OPTIONS { dwFlags: WTNCA_NODRAWICON, dwMask: WTNCA_NODRAWICON };
            SetWindowThemeAttribute(window, WTA_NONCLIENT, (&raw const no_icon).cast(), size_of::<WTA_OPTIONS>() as u32);
        }
    }
    Some(handle(window))
}

pub unsafe fn dpi_of(monitor: HMONITOR) -> u32 {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut dpi, mut same) = (96, 96);
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    dpi
}

pub fn close(window: Handle) {
    let Some(surface) = get(window) else { return };
    let owner = surface.owner();
    // SAFETY: the windows belong to this thread. Windows goes back to the owner, but only if it takes input by then.
    unsafe {
        if !owner.is_null() && !surface.has_sibling() {
            EnableWindow(owner, 1);
        }
        DestroyWindow(of(window));
    }
}

pub fn show(window: Handle, activates: bool) {
    let Some(surface) = get(window) else { return };
    surface.is_shown.set(true);
    let to = of(window);
    if surface.start.kind == Kind::Cover {
        return surface.cover();
    }
    // SAFETY: the window belongs to this thread.
    unsafe {
        ShowWindow(to, if activates && surface.is_titled() { SW_SHOWNORMAL } else { SW_SHOWNOACTIVATE });
        if activates {
            activate(window);
        }
    }
    if surface.wants_draw.get() {
        want_draw(window);
    }
}

pub fn hide(window: Handle) {
    let Some(surface) = get(window) else { return };
    surface.is_shown.set(false);
    if surface.start.kind == Kind::Cover {
        cover::end();
        // SAFETY: as below. What it showed is not needed again.
        unsafe { KillTimer(of(window), ON_TOP) };
        surface.ready.set(None);
    }
    // SAFETY: the window belongs to this thread.
    unsafe { ShowWindow(of(window), SW_HIDE) };
}

/// Puts one that covers the screen there while nobody can see it, as Windows does with those on other desktops. Making
/// room for one that large is most of what showing it takes. It gets no input, and pictures of the screen do not have it.
pub fn get_ready(window: Handle, area: Rect) {
    let Some(surface) = get(window).filter(|surface| surface.start.kind == Kind::Cover && !surface.is_shown.get()) else { return };
    if surface.ready.replace(Some(area)) == Some(area) && self::area(window) == area {
        return;
    }
    place(window, area);
    let window = of(window);
    // SAFETY: the window belongs to this thread. Nothing is borrowed while Windows sends messages to it.
    unsafe {
        cover::cloak(window, true);
        cover::take_keyboard(window, false);
        SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE);
        // Windows gives the memory for it now and not with the picture.
        let dc = GetDC(window);
        PatBlt(dc, 0, 0, area.w, area.h, BLACKNESS);
        ReleaseDC(window, dc);
        ValidateRect(window, null());
    }
}

pub fn draw(window: Handle, pixels: &[u32], size: (i32, i32), part: Rect) {
    let Some(surface) = get(window) else { return };
    if surface.start.kind == Kind::Cover {
        return surface.draw_cover(pixels, size, part);
    }
    let part = {
        let mut picture = surface.picture.borrow_mut();
        let is_new = picture.as_ref().is_none_or(|picture| (picture.width, picture.height) != size);
        if is_new {
            // Without memory for a larger one it stays as it is.
            let Some(new) = Picture::new(size.0, size.1) else { return };
            *picture = Some(new);
        }
        let part = if is_new { Rect::new(0, 0, size.0, size.1) } else { part };
        if let Some(picture) = &mut *picture {
            picture.take(pixels, part);
        }
        part
    };
    surface.color.set(None);
    if surface.start.blends {
        return surface.blend(None, Some(part));
    }
    let to = of(window);
    if surface.inside() != size {
        let at = area(window);
        place(window, Rect::new(at.x, at.y, size.0, size.1));
    }
    if surface.is_shown.get() {
        // SAFETY: what was taken is given back.
        unsafe {
            let dc = GetDC(to);
            if let Some(picture) = &*surface.picture.borrow() {
                picture.show(dc, part);
            }
            ReleaseDC(to, dc);
        }
    }
}

pub fn add_shadow(_window: Handle) {}

pub fn set_glass(_window: Handle, _look: &oddsnap_core::look::Look, _area: Rect, _solid: &[Rect]) {}

pub fn fill(window: Handle, color: Color) {
    let Some(surface) = get(window) else { return };
    surface.picture.take();
    surface.color.set(Some(color));
    if surface.start.blends {
        surface.set_layer_opacity();
    }
    // SAFETY: the window belongs to this thread.
    unsafe { InvalidateRect(of(window), null(), 0) };
}

pub fn want_draw(window: Handle) {
    let Some(surface) = get(window) else { return };
    surface.wants_draw.set(true);
    if surface.is_shown.get() {
        surface.ask_to_paint();
    }
}

pub fn set_opacity(window: Handle, opacity: f32) {
    let Some(surface) = get(window) else { return };
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    if surface.opacity.replace(opacity) == opacity {
        return;
    }
    if surface.start.blends && surface.color.get().is_none() {
        surface.blend(None, None);
    } else {
        surface.set_layer_opacity();
    }
}

pub fn place(window: Handle, area: Rect) {
    let Some(surface) = get(window) else { return };
    let to = of(window);
    // SAFETY: only asks about a window.
    let (style, dpi) = unsafe { (GetWindowLongW(to, GWL_STYLE) as u32, GetDpiForWindow(to)) };
    let around = outside(style, dpi, area);
    let same_size = surface.inside() == (area.w, area.h);
    if surface.start.blends && surface.color.get().is_none() && surface.picture.borrow().is_some() && !same_size {
        // Its picture decides how large it is, so only the corner is new until the next one.
        return surface.blend(Some(area), None);
    }
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | if same_size { SWP_NOSIZE } else { 0 };
    // SAFETY: the window belongs to this thread.
    unsafe { SetWindowPos(to, null_mut(), around.x, around.y, around.w, around.h, flags) };
}

pub fn area(window: Handle) -> Rect {
    let (mut size, mut corner) = (RECT::default(), POINT { x: 0, y: 0 });
    // SAFETY: fills in both. Without a window they stay as they are.
    unsafe {
        GetClientRect(of(window), &mut size);
        ClientToScreen(of(window), &mut corner);
    }
    Rect::new(corner.x, corner.y, size.right, size.bottom)
}

pub fn scale(window: Handle) -> f32 {
    // SAFETY: only asks about a window.
    match unsafe { GetDpiForWindow(of(window)) } {
        0 => 1.0,
        dpi => dpi as f32 / 96.0,
    }
}

/// With the keyboard. Windows only gives that to a program that was used last. One that a command or another program asked
/// for this was not, and what the user types would go to the window behind it.
fn to_front(window: HWND) {
    // SAFETY: the input is whole, and says that the mouse moved by nothing.
    unsafe {
        SetForegroundWindow(window);
        if GetForegroundWindow() != window {
            let nothing = INPUT { r#type: INPUT_MOUSE, ..std::mem::zeroed() };
            SendInput(1, &nothing, size_of::<INPUT>() as i32);
            SetForegroundWindow(window);
        }
    }
}

pub fn activate(window: Handle) {
    let window = of(window);
    // SAFETY: the window belongs to this thread. Without one nothing happens.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        // What it asks is in front of it, and takes the keyboard.
        let front = if IsWindowEnabled(window) == 0 { GetLastActivePopup(window) } else { window };
        to_front(front);
        if front == window {
            SetFocus(window);
        }
    }
}

pub fn raise(window: Handle) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    // SAFETY: the window belongs to this thread.
    unsafe { SetWindowPos(of(window), HWND_TOPMOST, 0, 0, 0, 0, flags) };
}

pub fn set_title(window: Handle, title: &str) {
    // SAFETY: the text lives until the call is done.
    unsafe { SetWindowTextW(of(window), wide(title).as_ptr()) };
}

pub fn color_title(window: Handle, color: Color, is_dark: bool) {
    let title = u32::from(color.b) << 16 | u32::from(color.g) << 8 | u32::from(color.r);
    for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(is_dark)), (DWMWA_CAPTION_COLOR, title)] {
        // SAFETY: both values are four bytes. Windows 10 knows no colors there and says no.
        unsafe { DwmSetWindowAttribute(of(window), what as u32, (&raw const value).cast(), 4) };
    }
}

pub fn set_cursor(window: Handle, cursor: Option<Cursor>) {
    let Some(surface) = get(window) else { return };
    if surface.cursor.replace(cursor) != cursor && surface.mouse.borrow().at.is_some() {
        show_cursor(cursor);
    }
}

pub fn set_caret(window: Handle, caret: Option<Rect>) {
    let Some(surface) = get(window) else { return };
    let before = surface.caret.replace(caret);
    if before.is_some() != caret.is_some() {
        letters_typed::allow(of(window), caret.is_some());
    }
    if let Some(caret) = caret.filter(|_| before != caret) {
        letters_typed::place(of(window), caret);
    }
}

pub fn take_files(window: Handle) {
    // SAFETY: the window belongs to this thread.
    unsafe { DragAcceptFiles(of(window), 1) };
}

pub fn set_timer(window: Handle, which: usize, milliseconds: u32) {
    // SAFETY: the window belongs to this thread.
    unsafe { SetTimer(of(window), which + TIMERS, milliseconds, None) };
}

pub fn next_frame(window: Handle, which: usize) {
    super::frames::next(of(window), which);
}

/// The system takes the mouse from the window itself.
pub fn drag(_window: Handle, file: &Path, picture: Option<&Image>) -> Result<bool, String> {
    super::drag::start(file, picture)
}

pub fn stop_timer(window: Handle, which: usize) {
    // SAFETY: as above.
    unsafe { KillTimer(of(window), which + TIMERS) };
}

pub fn set_readable(window: Handle, parts: Vec<Readable>) {
    let Some(surface) = get(window) else { return };
    let focused = |parts: &[Readable]| parts.iter().find(|part| part.has_focus).map(|part| (part.name.clone(), part.place));
    let before = surface.readable.replace(parts);
    let now = surface.readable.borrow();
    if focused(&before) != focused(&now) {
        readable::tell_focus(of(window), &now);
    } else if let Some(i) = now.iter().position(|part| part.has_focus).filter(|i| before.get(*i).is_some_and(|was| was.value != now[*i].value)) {
        readable::tell_value(of(window), i);
    }
}

pub fn keep_out(keeps: bool) {
    KEEPS_OUT.set(keeps);
    let all = OPEN.with_borrow(Clone::clone);
    for surface in all.iter().filter(|surface| surface.start.in_captures == InCaptures::Usually && surface.start.kind != Kind::Cover) {
        // SAFETY: the window belongs to this thread.
        unsafe { SetWindowDisplayAffinity(surface.window.get(), if keeps { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
    }
}

/// Windows leaves them out by itself.
pub fn hide_from_picture() -> Vec<Handle> {
    Vec::new()
}

pub fn show_again(_windows: &[Handle]) {}

pub fn can_blend() -> bool {
    true
}

pub fn can_leave_out() -> bool {
    std::env::var_os("ODDSNAP_IN_PICTURES").is_none()
}

impl Surface {
    fn is_titled(&self) -> bool {
        matches!(self.start.kind, Kind::Titled { .. })
    }

    /// Without a copy, because it is as large as the screen. When Windows asks for the picture again, `Input::Draw` comes.
    fn draw_cover(&self, pixels: &[u32], size: (i32, i32), part: Rect) {
        let window = self.window.get();
        let area = area(handle(window));
        let wanted = Rect::new(area.x, area.y, size.0, size.1);
        if self.is_shown.get() {
            if area != wanted {
                place(handle(window), wanted);
            }
        } else {
            get_ready(handle(window), wanted);
        }
        // SAFETY: what was taken is given back.
        unsafe {
            let dc = GetDC(window);
            picture::show(pixels, size, dc, part);
            ReleaseDC(window, dc);
        }
    }

    /// Shows one that covers the screen: drawn before anyone can see it, so it never flashes empty.
    fn cover(&self) {
        let window = self.window.get();
        // SAFETY: the window belongs to this thread. Nothing is borrowed while Windows sends messages to it.
        unsafe {
            cover::begin(window);
            self.ready.set(None);
            ValidateRect(window, null());
            cover::take_keyboard(window, true);
            cover::cloak(window, false);
            to_front(window);
            SetFocus(window);
            SetTimer(window, ON_TOP, cover::EVERY, None);
        }
    }

    fn owner(&self) -> HWND {
        if let Kind::Titled { owner, .. } = &self.start.kind { of(*owner) } else { null_mut() }
    }

    /// Another window asks something of the same owner, which stays without input then.
    fn has_sibling(&self) -> bool {
        OPEN.with_borrow(|open| open.iter().any(|other| other.window != self.window && other.owner() == self.owner()))
    }

    fn tell(&self, input: Input) -> bool {
        (self.listener)(handle(self.window.get()), input)
    }

    fn inside(&self) -> (i32, i32) {
        let mut area = RECT::default();
        // SAFETY: fills in the rectangle.
        unsafe { GetClientRect(self.window.get(), &mut area) };
        (area.right, area.bottom)
    }

    /// Windows asks for it after all input. It also does that for windows that are given a picture otherwise.
    fn ask_to_paint(&self) {
        // SAFETY: the window belongs to this thread.
        unsafe { RedrawWindow(self.window.get(), null(), null_mut(), RDW_INTERNALPAINT) };
    }

    /// Gives Windows the picture of a window with see-through parts. `part`: only this changed.
    fn blend(&self, at: Option<Rect>, part: Option<Rect>) {
        // Windows can say that the scaling is another one now before this ends, and then the picture is drawn again.
        let Some((dc, size)) = self.picture.borrow().as_ref().map(|picture| (picture.dc, SIZE { cx: picture.width, cy: picture.height })) else { return };
        let part = part.filter(|_| self.is_shown.get() && self.inside() == (size.cx, size.cy)).map(edges);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: self.opacity.get(), AlphaFormat: AC_SRC_ALPHA as u8 };
        let (at, from) = (at.map(|at| POINT { x: at.x, y: at.y }), POINT { x: 0, y: 0 });
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: null_mut(),
            pptDst: at.as_ref().map_or(null(), |at| at),
            psize: &size,
            hdcSrc: dc,
            pptSrc: &from,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: part.as_ref().map_or(null(), |part| part),
        };
        // SAFETY: the picture is as large as it says, and everything lives until Windows has copied it.
        unsafe { UpdateLayeredWindowIndirect(self.window.get(), &info) };
    }

    /// For windows without a picture that has see-through parts itself.
    fn set_layer_opacity(&self) {
        let color = self.color.get().map_or(255, |color| u32::from(color.a));
        let opacity = (color * u32::from(self.opacity.get()) / 255) as u8;
        let window = self.window.get();
        // SAFETY: the window belongs to this thread.
        unsafe {
            let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            if style & WS_EX_LAYERED == 0 {
                SetWindowLongW(window, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32);
            }
            SetLayeredWindowAttributes(window, 0, opacity, LWA_ALPHA);
        }
    }

    fn paint(&self) {
        // SAFETY: what was begun is ended, and the picture lives until then.
        unsafe {
            let mut paint = std::mem::zeroed();
            let dc = BeginPaint(self.window.get(), &mut paint);
            if let Some(color) = self.color.get() {
                let brush = CreateSolidBrush(u32::from(color.b) << 16 | u32::from(color.g) << 8 | u32::from(color.r));
                FillRect(dc, &paint.rcPaint, brush);
                DeleteObject(brush);
            } else if let Some(picture) = self.picture.borrow().as_ref().filter(|_| !self.start.blends) {
                picture.show(dc, rect(paint.rcPaint));
            }
            EndPaint(self.window.get(), &paint);
        }
        if self.wants_draw.replace(false) || self.start.kind == Kind::Cover && self.is_shown.get() {
            self.tell(Input::Draw);
        }
    }

    fn on_screen(&self, at: Point) -> Point {
        let mut p = POINT { x: at.x, y: at.y };
        // SAFETY: changes the point.
        unsafe { ClientToScreen(self.window.get(), &mut p) };
        Point { x: p.x, y: p.y }
    }

    fn press(&self, button: MouseButton, at: Point) {
        // SAFETY: the window belongs to this thread.
        unsafe { SetCapture(self.window.get()) };
        let clicks = {
            let mut mouse = self.mouse.borrow_mut();
            if !mouse.held.contains(&button) {
                mouse.held.push(button);
            }
            mouse.clicks.press(button, at)
        };
        self.tell(Input::Press { button, at, on_screen: self.on_screen(at), clicks, is_pen: is_pen() });
    }

    fn release(&self, button: MouseButton, at: Point) {
        let was_held = {
            let mut mouse = self.mouse.borrow_mut();
            let was_held = mouse.held.contains(&button);
            mouse.held.retain(|one| *one != button);
            was_held
        };
        if was_held {
            self.tell(Input::Release { button, at, on_screen: self.on_screen(at) });
        }
        // After that, so the window does not hear that it lost the mouse.
        if self.mouse.borrow().held.is_empty() {
            // SAFETY: only gives back what this window has.
            unsafe { ReleaseCapture() };
        }
    }

    fn moved(&self, at: Point) {
        let before = self.mouse.borrow_mut().at.replace(at);
        if before.is_none() {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window.get(), dwHoverTime: 0 };
            // SAFETY: the window belongs to this thread.
            unsafe { TrackMouseEvent(&mut track) };
        }
        // Windows also says so when something under the pointer changed, which is only news if the window moved.
        if before != Some(at) || !self.mouse.borrow().held.is_empty() {
            self.tell(Input::Move { at, on_screen: self.on_screen(at) });
        }
    }

    fn composed(&self, what: u32) {
        let (done, composing) = letters_typed::composed(self.window.get(), what);
        if let Some(text) = done {
            self.tell(Input::Composing(String::new(), 0));
            self.tell(Input::Text(text));
        }
        if let Some((text, caret)) = composing {
            self.tell(Input::Composing(text, caret));
        }
        self.place_letters();
    }

    fn place_letters(&self) {
        if let Some(caret) = self.caret.get() {
            letters_typed::place(self.window.get(), caret);
        }
    }

    unsafe fn limits(&self, to: &mut MINMAXINFO) {
        let Kind::Titled { smallest, largest, .. } = &self.start.kind else { return };
        // Nobody can drag the edges of such a window, and on a monitor with another scale it gets another size.
        if smallest == largest {
            return;
        }
        let window = self.window.get();
        let dpi = GetDpiForWindow(window);
        let frame = outside(GetWindowLongW(window, GWL_STYLE) as u32, dpi, Rect::EMPTY);
        let scaled = |size: &(i32, i32)| {
            let here = |length: i32| if length == i32::MAX { length } else { on_dpi(length, self.opened_dpi.get(), dpi) };
            (here(size.0), here(size.1))
        };
        let (smallest, largest) = (scaled(smallest), scaled(largest));
        to.ptMinTrackSize = POINT { x: smallest.0 + frame.w, y: smallest.1 + frame.h };
        if largest.0 != i32::MAX {
            to.ptMaxTrackSize.x = largest.0 + frame.w;
        }
        if largest.1 != i32::MAX {
            to.ptMaxTrackSize.y = largest.1 + frame.h;
        }
    }

    /// None for what Windows does itself.
    unsafe fn message(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let window = self.window.get();
        match message {
            WM_PAINT => self.paint(),
            WM_ERASEBKGND => return Some(1),
            WM_SIZE if w == SIZE_MINIMIZED as usize => {}
            WM_SIZE => {
                // One that was minimized and is active again can be left without the keyboard.
                if GetActiveWindow() == window && GetFocus().is_null() {
                    SetFocus(window);
                }
                self.tell(Input::Resized(i32::from(l as u16).max(1), i32::from((l >> 16) as u16).max(1)));
            }
            WM_GETMINMAXINFO => self.limits(&mut *(l as *mut MINMAXINFO)),
            WM_DPICHANGED => {
                let to = rect(*(l as *const RECT));
                // The one it belongs to can choose another size than Windows wants.
                if self.is_titled() {
                    SetWindowPos(window, null_mut(), to.x, to.y, to.w, to.h, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.tell(Input::Scaled(w as u16 as f32 / 96.0));
            }
            WM_DISPLAYCHANGE => {
                self.tell(Input::ScreensChanged);
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.tell(Input::LooksChanged);
                return None;
            }
            WM_SETCURSOR if l as u16 == HTCLIENT as u16 => {
                show_cursor(self.cursor.get());
                return Some(1);
            }
            WM_MOUSEACTIVATE if self.start.kind == Kind::Float => return Some(MA_NOACTIVATE as LRESULT),
            WM_MOUSEMOVE => self.moved(point(l)),
            WM_MOUSELEAVE => {
                self.mouse.borrow_mut().at = None;
                self.tell(Input::Leave);
            }
            WM_LBUTTONDOWN => self.press(MouseButton::Left, point(l)),
            WM_MBUTTONDOWN => self.press(MouseButton::Middle, point(l)),
            WM_RBUTTONDOWN => self.press(MouseButton::Right, point(l)),
            WM_LBUTTONUP => self.release(MouseButton::Left, point(l)),
            WM_MBUTTONUP => self.release(MouseButton::Middle, point(l)),
            WM_RBUTTONUP => self.release(MouseButton::Right, point(l)),
            WM_CAPTURECHANGED if l as HWND != window => {
                let held = std::mem::take(&mut self.mouse.borrow_mut().held);
                if !held.is_empty() {
                    self.tell(Input::LostMouse);
                }
            }
            WM_MOUSEWHEEL => {
                // These are on the screen, not in the window.
                let mut at = POINT { x: point(l).x, y: point(l).y };
                ScreenToClient(window, &mut at);
                let steps = wheel_steps(&mut self.mouse.borrow_mut().wheel, i32::from((w >> 16) as i16));
                if steps != 0 {
                    self.tell(Input::Wheel { steps, at: Point { x: at.x, y: at.y } });
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if w != usize::from(VK_PROCESSKEY) => {
                let taken = self.tell(Input::Key { code: w as u32, held: held(), repeats: l & (1 << 30) != 0 });
                self.typed.borrow_mut().skips_letter = taken;
                if !taken {
                    return None;
                }
            }
            WM_KEYUP => {
                self.tell(Input::KeyUp { code: w as u32 });
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.tell(Input::Focus(message == WM_SETFOCUS));
                return None;
            }
            WM_CHAR => {
                let letter = {
                    let mut typed = self.typed.borrow_mut();
                    if typed.skips_letter { None } else { letter(&mut typed.half, w as u16) }
                };
                if let Some(letter) = letter {
                    self.tell(Input::Text(letter.into()));
                }
            }
            WM_SYSCHAR if self.typed.borrow().skips_letter => {}
            // Alt alone would wait for a letter of a menu that is not there.
            WM_SYSCOMMAND if w & 0xFFF0 == SC_KEYMENU as usize && l == 0 => {}
            // One that is not in the taskbar could not come back from there.
            WM_SYSCOMMAND if w & 0xFFF0 == SC_MINIMIZE as usize && matches!(self.start.kind, Kind::Titled { is_tool: true, .. }) => {
                self.tell(Input::CloseWanted);
            }
            // What is typed is drawn in the window, and only the letters that can be chosen by Windows.
            WM_IME_SETCONTEXT => return Some(DefWindowProcW(window, message, w, l & !(ISC_SHOWUICOMPOSITIONWINDOW as isize))),
            WM_IME_STARTCOMPOSITION => self.place_letters(),
            WM_IME_COMPOSITION => self.composed(l as u32),
            WM_IME_ENDCOMPOSITION => {
                self.tell(Input::Composing(String::new(), 0));
            }
            WM_TIMER if w == ON_TOP => cover::stay_above(window),
            // Clicks and letters would go to another program that the user cannot see.
            WM_ACTIVATE if w as u16 == WA_INACTIVE as u16 && self.start.kind == Kind::Cover && self.is_shown.get() => {
                PostMessageW(window, cover::TAKE_BACK, 0, 0);
                return None;
            }
            cover::TAKE_BACK if self.is_shown.get() => {
                SetForegroundWindow(window);
                SetFocus(window);
            }
            cover::ESCAPE if self.is_shown.get() => {
                self.tell(Input::Key { code: u32::from(VK_ESCAPE), held: held(), repeats: false });
            }
            WM_TIMER => {
                KillTimer(window, w);
                self.tell(Input::Timer(w - TIMERS));
            }
            WM_GETOBJECT => {
                let mut title = [0u16; 256];
                let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
                let title = if length == 0 { "OddSnap".to_owned() } else { String::from_utf16_lossy(&title[..length]) };
                let parts = self.readable.clone();
                // Windows that say nothing about themselves have what every window has.
                if parts.borrow().is_empty() {
                    return None;
                }
                return readable::answer(window, w, l, &title, move || parts.borrow().clone());
            }
            readable::PRESS => {
                let place = self.readable.borrow().get(w).map(Readable::middle);
                if let Some(at) = place {
                    let on_screen = self.on_screen(at);
                    self.tell(Input::Move { at, on_screen });
                    self.tell(Input::Press { button: MouseButton::Left, at, on_screen, clicks: 1, is_pen: false });
                    self.tell(Input::Release { button: MouseButton::Left, at, on_screen });
                }
            }
            FRAME => {
                self.tell(Input::Timer(w));
            }
            WM_DROPFILES => {
                let files = files_of(w as _);
                DragFinish(w as _);
                // What it asks has to be answered first.
                if IsWindowEnabled(window) != 0 {
                    self.tell(Input::Dropped(files));
                }
            }
            // The taskbar can close it while it asks something, which has to be answered first.
            WM_CLOSE if IsWindowEnabled(window) == 0 => {
                SetForegroundWindow(GetLastActivePopup(window));
            }
            WM_CLOSE => {
                self.tell(Input::CloseWanted);
            }
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let data = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Rc<Surface>;
    if data.is_null() {
        return DefWindowProcW(window, message, w, l);
    }
    if message == WM_NCDESTROY {
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let surface = *Box::from_raw(data);
        let behind = GetWindow(window, GW_OWNER);
        let result = DefWindowProcW(window, message, w, l);
        OPEN.with_borrow_mut(|open| open.retain(|other| !Rc::ptr_eq(other, &surface)));
        surface.tell(Input::Gone);
        // The one it only had to be out of the taskbar. Not at once: this window still belongs to it.
        if matches!(&surface.start.kind, Kind::Titled { is_tool: true, owner, .. } if owner.is_null()) {
            PostMessageW(behind, WM_CLOSE, 0, 0);
        }
        return result;
    }
    // The window can be closed by what it is told, and this has to live until then.
    let surface = (*data).clone();
    surface.message(message, w, l).unwrap_or_else(|| DefWindowProcW(window, message, w, l))
}

fn point(l: LPARAM) -> Point {
    // Can be left of or above the window, so both halves have a sign.
    Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) }
}

fn held() -> Modifiers {
    // SAFETY: only reads which keys are down.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    Modifiers { shift: down(VK_SHIFT), ctrl: down(VK_CONTROL), alt: down(VK_MENU) }
}

/// Windows makes a mouse out of pens and fingers, and says so. A finger is not exact.
fn is_pen() -> bool {
    // SAFETY: only reads a number of the last message.
    let extra = unsafe { GetMessageExtraInfo() } as u32;
    extra & 0xFFFF_FF00 == 0xFF51_5700 && extra & 0x80 == 0
}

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

fn show_cursor(cursor: Option<Cursor>) {
    let id = match cursor {
        None => {
            // SAFETY: no cursor hides it.
            unsafe { SetCursor(null_mut()) };
            return;
        }
        Some(Cursor::Turn) => return show_turn_cursor(),
        Some(Cursor::Cross) => IDC_CROSS,
        Some(Cursor::Arrow) => IDC_ARROW,
        Some(Cursor::Hand) => IDC_HAND,
        Some(Cursor::Text) => IDC_IBEAM,
        Some(Cursor::Move) => IDC_SIZEALL,
        Some(Cursor::Sideways) => IDC_SIZEWE,
        Some(Cursor::UpAndDown) => IDC_SIZENS,
        Some(Cursor::Falling) => IDC_SIZENWSE,
        Some(Cursor::Rising) => IDC_SIZENESW,
    };
    // SAFETY: one of those that Windows has.
    unsafe { SetCursor(LoadCursorW(null_mut(), id)) };
}

/// Windows has none for turning, so this one is drawn. Made once.
fn show_turn_cursor() {
    thread_local! {
        static TURN: Cell<HCURSOR> = const { Cell::new(null_mut()) };
    }
    if TURN.get().is_null() {
        TURN.set(turn_cursor());
    }
    // SAFETY: it lives as long as the program.
    unsafe { SetCursor(TURN.get()) };
}

fn turn_cursor() -> HCURSOR {
    // SAFETY: Windows copies both pictures, which are freed here.
    unsafe {
        let size = GetSystemMetrics(SM_CXCURSOR).max(32);
        let Some(mut picture) = Picture::new(size, size) else { return null_mut() };
        picture.pixels_mut().copy_from_slice(&crate::turn_cursor::pixels(size));
        let mask = CreateBitmap(size, size, 1, 1, null());
        let icon = ICONINFO { fIcon: 0, xHotspot: size as u32 / 2, yHotspot: size as u32 / 2, hbmMask: mask, hbmColor: picture.bitmap() };
        let cursor = CreateIconIndirect(&icon);
        DeleteObject(mask);
        cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_are_counted_when_they_are_quick_and_close() {
        let mut clicks = Clicks::default();
        let at = |x| Point { x, y: 10 };
        let mut click = |button, x, now| clicks.add(button, at(x), now, 500, (4, 4));
        assert_eq!([click(MouseButton::Left, 10, 0), click(MouseButton::Left, 11, 200), click(MouseButton::Left, 11, 600)], [1, 2, 3]);
        assert_eq!([click(MouseButton::Left, 11, 1200), click(MouseButton::Left, 20, 1300), click(MouseButton::Right, 20, 1400)], [1, 1, 1]);
    }

    /// On a desktop that nobody sees.
    #[test]
    fn a_window_that_covers_the_screen_shows_what_was_drawn_at_any_time() {
        use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop};
        let work = || {
            // SAFETY: the thread has no windows yet, and Windows cleans up after it.
            unsafe {
                let desktop = CreateDesktopW(wide("OddSnap cover test").as_ptr(), null(), null(), 0, 0x1000_0000, null());
                assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0);
            }
            let (w, h) = (300, 200);
            let start = Start { kind: Kind::Cover, area: Rect::new(0, 0, 1, 1), blends: false, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false };
            let lost = Rc::new(Cell::new(0));
            let heard = lost.clone();
            let window = open(start, Rc::new(move |_, input| { heard.set(heard.get() + i32::from(input == Input::Draw)); false })).unwrap();
            let is_seen = || unsafe { IsWindowVisible(of(window)) } != 0;
            let is_cloaked = || {
                let mut cloaked = 0;
                // SAFETY: Windows writes one number.
                unsafe { DwmGetWindowAttribute(of(window), DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4) };
                cloaked
            };
            let shown = || {
                let mut picture = Picture::new(w, h).unwrap();
                // SAFETY: what was taken is given back.
                unsafe {
                    let dc = GetDC(of(window));
                    BitBlt(picture.dc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
                    ReleaseDC(of(window), dc);
                }
                picture.pixels_mut().iter().map(|pixel| pixel & 0xFF_FFFF).collect::<Vec<u32>>()
            };
            let mut pixels: Vec<u32> = (0..w * h).map(|i| i as u32 * 31).collect();
            let all = Rect::new(0, 0, w, h);
            for is_early in [true, false] {
                if is_early {
                    get_ready(window, all);
                }
                draw(window, &pixels, (w, h), all);
                show(window, true);
                assert!(is_seen() && is_cloaked() == 0 && area(window) == all && shown() == pixels);
                pixels.iter_mut().for_each(|pixel| *pixel ^= 0xFF00FF);
                draw(window, &pixels, (w, h), Rect::new(0, 0, w, 50));
                draw(window, &pixels, (w, h), Rect::new(0, 50, w, h));
                assert_eq!(shown(), pixels);
                // Nothing keeps the picture here, so its owner hears when it is needed.
                lost.set(0);
                // SAFETY: the window belongs to this thread.
                unsafe { RedrawWindow(of(window), null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW) };
                assert_eq!(lost.get(), 1);
                hide(window);
                assert!(!is_seen());
            }
            // Nothing came of it.
            for place in [all, all, Rect::new(10, 20, w, h)] {
                get_ready(window, place);
                assert!(is_seen() && is_cloaked() != 0 && area(window) == place);
            }
            hide(window);
            assert!(!is_seen());
            close(window);
        };
        std::thread::spawn(work).join().unwrap();
    }

    #[test]
    fn a_fine_wheel_adds_up() {
        let mut rest = 0;
        assert_eq!([50, 50, 50, 240, -30, -90].map(|turned| wheel_steps(&mut rest, turned)), [0, 0, 1, 2, 0, -1]);
    }
}
