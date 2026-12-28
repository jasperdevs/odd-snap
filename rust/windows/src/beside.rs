//! The small windows beside an area that is recorded or scrolled. None of them is in a picture of the screen, and only
//! the bar takes the mouse.

use crate::pane_window::held;
use crate::readable;
use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use oddsnap_core::beside;
use oddsnap_core::controls::{Button, Controls};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, DIM};
use oddsnap_core::readable::Readable;
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Timers of the bar. Others start after these.
const TIP: usize = 100;
const ON_TOP: usize = 101;
const TIP_DELAY: u32 = 80;

/// A window that shows one picture. It goes when this is dropped.
pub struct Float(pub HWND);

impl Drop for Float {
    fn drop(&mut self) {
        // SAFETY: made on this thread.
        unsafe { DestroyWindow(self.0) };
    }
}

impl Float {
    /// Not shown yet. None when Windows would have it in the recording.
    /// `on_message` is for one that takes the mouse.
    fn new(area: Rect, on_message: WNDPROC) -> Option<Self> {
        let class = crate::wide(if on_message.is_some() { "OddSnapRustBar" } else { "OddSnapRustBeside" });
        let through = if on_message.is_some() { 0 } else { WS_EX_TRANSPARENT };
        // SAFETY: the name lives until the window is made.
        unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: on_message.or(Some(DefWindowProcW)),
                hInstance: module,
                hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            });
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | through;
            let window = CreateWindowExW(style, class.as_ptr(), null(), WS_POPUP, area.x, area.y, area.w, area.h, null_mut(), null_mut(), module, null());
            if window.is_null() {
                return None;
            }
            let float = Self(window);
            (SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) != 0).then_some(float)
        }
    }

    pub fn dark(area: Rect) -> Option<Self> {
        let float = Self::new(area, None)?;
        // SAFETY: the window belongs to this thread.
        unsafe { SetLayeredWindowAttributes(float.0, 0, DIM.a, LWA_ALPHA) };
        float.appear();
        Some(float)
    }

    pub fn picture(at: Point, picture: &Image) -> Option<Self> {
        let float = Self::new(Rect::new(at.x, at.y, picture.width, picture.height), None)?;
        float.show(at, picture);
        float.appear();
        Some(float)
    }

    fn appear(&self) {
        // SAFETY: the window belongs to this thread.
        unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
    }

    /// The window becomes as large as the picture.
    pub fn show(&self, at: Point, picture: &Image) {
        let Some(mut shown) = Picture::new(picture.width, picture.height) else { return };
        shown.pixels_mut().copy_from_slice(&picture.pixels);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (at, size) = (POINT { x: at.x, y: at.y }, SIZE { cx: picture.width, cy: picture.height });
        // SAFETY: the picture has this size.
        unsafe { UpdateLayeredWindow(self.0, null_mut(), &at, &size, shown.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA) };
    }
}

/// The line, the dark screen around it, and the bar.
pub struct Beside {
    // The order in which they go.
    tip: Option<Float>,
    pub bar: Float,
    pub over: Option<Float>,
    sides: Vec<Float>,
    dark: Vec<Float>,
    pub area: Rect,
    pub scale: f32,
    pub controls: Controls,
    pub fonts: WindowsFonts,
    icons: IconCache,
    /// What the bar shows now, for a screen reader.
    readable: Rc<RefCell<Vec<Readable>>>,
}

impl Beside {
    /// The bar is only seen after `show`. `put` is where the user put it before, if they did.
    pub fn new(area: Rect, line: Color, ui_scale: f32, put: Option<Rect>, status: String, buttons: Vec<Button>, on_message: WNDPROC) -> Option<Self> {
        let monitors = Monitor::all();
        let shared = |monitor: &&Monitor| {
            let part = monitor.area.intersect(area);
            i64::from(part.w) * i64::from(part.h)
        };
        let monitor = monitors.iter().max_by_key(shared)?;
        let scale = monitor.scale * ui_scale;
        let mut fonts = WindowsFonts::default();
        let mut controls = Controls::new(screen::look(scale), &mut fonts, status, None, buttons, area, monitor.area);
        if let Some(put) = put {
            let middle = Point { x: put.x + put.w / 2, y: put.y + put.h / 2 };
            controls.stay_at(put, monitors.iter().find(|m| m.area.contains(middle)).unwrap_or(monitor).area);
        }
        let screens: Vec<Rect> = monitors.iter().map(|m| m.area).collect();
        // The first ones are at the bottom. A missing pane or side is no reason to stop.
        let dark = beside::surroundings(area, &screens).into_iter().filter_map(Float::dark).collect();
        let sides = beside::sides(area, (2.0 * scale).round().max(1.0) as i32, line);
        let sides = sides.iter().filter_map(|side| Float::picture(Point { x: side.area.x, y: side.area.y }, &side.picture)).collect();
        let bar = Float::new(controls.area, on_message)?;
        Some(Self { tip: None, bar, over: None, sides, dark, area, scale, controls, fonts, icons: IconCache::default(), readable: Rc::default() })
    }

    pub fn show(&mut self) {
        self.draw();
        // SAFETY: the window belongs to this thread.
        unsafe {
            ShowWindow(self.bar.0, SW_SHOWNOACTIVATE);
            SetTimer(self.bar.0, ON_TOP, 100, None);
        }
    }

    pub fn draw(&mut self) {
        let picture = self.controls.picture(&mut self.icons, &mut self.fonts);
        let corner = Point { x: self.controls.area.x, y: self.controls.area.y };
        self.bar.show(corner, &picture);
        *self.readable.borrow_mut() = self.controls.readable(corner);
    }

    /// For a bar that has the keyboard. None when the key means nothing here, else the button that was pressed with it.
    pub fn key(&mut self, key: VIRTUAL_KEY) -> Option<Option<&'static str>> {
        let forwards = match key {
            VK_TAB => !held().shift,
            VK_RIGHT => true,
            VK_LEFT => false,
            VK_RETURN | VK_SPACE => return self.controls.focused().map(Some),
            _ => return None,
        };
        self.controls.step(forwards);
        self.draw();
        readable::tell_focus(self.bar.0, &self.readable.borrow());
        Some(None)
    }

    pub fn set_status(&mut self, status: String) {
        if self.controls.set_status(&mut self.fonts, status) {
            self.draw();
        }
    }

    pub fn set_buttons(&mut self, dot: Option<Color>, buttons: Vec<Button>, status: String) {
        self.controls.set_buttons(&mut self.fonts, dot, buttons);
        self.controls.set_status(&mut self.fonts, status);
        self.tip = None;
        self.draw();
    }

    /// Something can come above the windows that stay on top, also one of the program that is captured.
    fn stay_on_top(&self) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // The last one is the highest.
        for float in self.dark.iter().chain(&self.sides).chain(&self.over).chain([&self.bar]).chain(&self.tip) {
            // SAFETY: the window belongs to this thread.
            unsafe { SetWindowPos(float.0, HWND_TOPMOST, 0, 0, 0, 0, flags) };
        }
    }

    /// Handles the mouse on the bar, and what a screen reader does with it. None when the message is for someone else,
    /// else the answer for Windows and the button that was clicked.
    pub fn takes(&mut self, message: u32, w: WPARAM, l: LPARAM) -> Option<(LRESULT, Option<&'static str>)> {
        let window = self.bar.0;
        let mut clicked = None;
        match message {
            WM_TIMER if w == ON_TOP => self.stay_on_top(),
            WM_TIMER if w == TIP => {
                // SAFETY: the window belongs to this thread.
                unsafe { KillTimer(window, TIP) };
                let tip = self.controls.tip_picture(&mut self.fonts);
                self.tip = tip.and_then(|(at, picture)| Float::picture(Point { x: at.x, y: at.y }, &picture));
            }
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                // SAFETY: the structure has its size.
                unsafe { TrackMouseEvent(&mut track) };
                let screen = Monitor::under_pointer()?.area;
                // Asked from Windows, because the bar moves under the pointer.
                if self.controls.pointer_moved(crate::menu::pointer(), screen) {
                    self.tip = None;
                    self.draw();
                    if self.controls.is_over_button() {
                        // SAFETY: as above.
                        unsafe { SetTimer(window, TIP, TIP_DELAY, None) };
                    }
                }
            }
            WM_MOUSELEAVE => {
                self.tip = None;
                if self.controls.pointer_moved(Point { x: i32::MIN / 2, y: i32::MIN / 2 }, self.area) {
                    self.draw();
                }
            }
            WM_LBUTTONDOWN => {
                // SAFETY: as above.
                unsafe { SetCapture(window) };
                self.tip = None;
                self.controls.pointer_pressed(crate::menu::pointer());
                self.draw();
            }
            WM_LBUTTONUP => {
                // SAFETY: as above.
                unsafe { ReleaseCapture() };
                clicked = self.controls.pointer_released(crate::menu::pointer());
                self.draw();
            }
            WM_SETCURSOR => {
                // Anywhere else the bar can be dragged.
                let shape = if self.controls.is_over_button() { IDC_HAND } else { IDC_SIZEALL };
                // SAFETY: a pointer of Windows itself.
                unsafe { SetCursor(LoadCursorW(null_mut(), shape)) };
                return Some((1, None));
            }
            WM_KILLFOCUS => {
                if self.controls.lose_keyboard() {
                    self.draw();
                }
            }
            WM_GETOBJECT => {
                let buttons = self.readable.clone();
                return readable::answer(window, w, l, "OddSnap", move || buttons.borrow().clone()).map(|answer| (answer, None));
            }
            readable::PRESS => clicked = self.controls.id_of(w),
            WM_MOUSEACTIVATE => return Some((MA_NOACTIVATE as LRESULT, None)),
            _ => return None,
        }
        Some((0, clicked))
    }
}
