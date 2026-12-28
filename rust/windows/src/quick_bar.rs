//! The window of the quick toolbar. What is in it comes from `oddsnap_core::quick_bar`.

use crate::pane_window::{attach, held, on_message, show_cursor, Receiver, GONE};
use crate::readable;
use crate::screen::Picture;
use crate::text::WindowsFonts;
use oddsnap_core::geometry::Point;
use oddsnap_core::icons::IconCache;
use oddsnap_core::quick_bar::{Change, Move, QuickBar};
use oddsnap_editor::Cursor;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

type Done = Box<dyn FnOnce(Option<&'static str>)>;

struct Open {
    window: Cell<HWND>,
    bar: RefCell<QuickBar>,
    title: String,
    me: Weak<Open>,
    icons: RefCell<IconCache>,
    fonts: RefCell<WindowsFonts>,
    chosen: Cell<Option<&'static str>>,
    is_over: Cell<bool>,
    is_closing: Cell<bool>,
    done: RefCell<Option<Done>>,
}

thread_local! {
    static OPEN: Cell<HWND> = const { Cell::new(null_mut()) };
}

/// False when it was not open.
pub fn close() -> bool {
    let window = OPEN.get();
    // SAFETY: the window belongs to this thread.
    !window.is_null() && unsafe { DestroyWindow(window) } != 0
}

/// `done` gets the tool that was chosen, once the window is gone. The tips are one for each button.
pub fn open(bar: impl FnOnce(&mut WindowsFonts) -> QuickBar, title: &str, tips: &[String], done: impl FnOnce(Option<&'static str>) + 'static) -> bool {
    let mut fonts = WindowsFonts::default();
    let bar = bar(&mut fonts);
    let (place, class, wide_title) = (bar.place, crate::wide("OddSnapRustQuickBar"), crate::wide(title));
    let areas: Vec<_> = bar.buttons().map(|(_, _, area)| area).collect();
    let open = Rc::new_cyclic(|me| Open {
        window: Cell::new(null_mut()),
        bar: RefCell::new(bar),
        title: title.to_owned(),
        me: me.clone(),
        icons: RefCell::default(),
        fonts: RefCell::new(fonts),
        chosen: Cell::new(None),
        is_over: Cell::default(),
        is_closing: Cell::default(),
        done: RefCell::new(Some(Box::new(done))),
    });
    // SAFETY: the texts live until the windows are made, and Windows copies those of the tips.
    unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(style, class.as_ptr(), wide_title.as_ptr(), WS_POPUP, place.x, place.y, place.w, place.h, null_mut(), null_mut(), module, null());
        if window.is_null() {
            return false;
        }
        attach(window, open.clone());
        open.window.set(window);
        OPEN.set(window);
        // It belongs to the window, and goes with it.
        let tip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP, 0, 0, 0, 0, window, null_mut(), module, null());
        for (i, (area, text)) in areas.iter().zip(tips).enumerate() {
            let mut text = crate::wide(text);
            let mut tool: TTTOOLINFOW = std::mem::zeroed();
            tool.cbSize = size_of::<TTTOOLINFOW>() as u32;
            (tool.uFlags, tool.hwnd, tool.uId, tool.lpszText) = (TTF_SUBCLASS, window, i + 1, text.as_mut_ptr());
            tool.rect = RECT { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() };
            SendMessageW(tip, TTM_ADDTOOLW, 0, &tool as *const _ as LPARAM);
        }
        open.draw();
        ShowWindow(window, SW_SHOW);
        SetForegroundWindow(window);
        SetFocus(window);
    }
    true
}

impl Open {
    fn draw(&self) {
        let bar = self.bar.borrow();
        let image = bar.picture(&mut self.icons.borrow_mut(), &mut *self.fonts.borrow_mut());
        let Some(mut picture) = Picture::new(image.width, image.height) else { return };
        picture.pixels_mut().copy_from_slice(&image.pixels);
        let (at, size) = (POINT { x: bar.place.x, y: bar.place.y }, SIZE { cx: image.width, cy: image.height });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        drop(bar);
        // SAFETY: the picture is as large as it says, and lives until Windows has copied it.
        unsafe { UpdateLayeredWindow(self.window.get(), null_mut(), &at, &size, picture.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA) };
    }

    fn act(&self, act: impl FnOnce(&mut QuickBar) -> Change) {
        let change = act(&mut self.bar.borrow_mut());
        if change.chosen.is_some() {
            self.chosen.set(change.chosen);
            self.close();
        } else if change.is_drawn {
            self.draw();
        }
    }

    /// Closing the window in front takes the keyboard from it, which would close it again.
    fn close(&self) {
        if !self.is_closing.replace(true) {
            // SAFETY: the window belongs to this thread.
            unsafe { DestroyWindow(self.window.get()) };
        }
    }
}

impl Receiver for Open {
    unsafe fn message(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
        match message {
            GONE => {
                self.is_closing.set(true);
                OPEN.set(null_mut());
                if let Some(done) = self.done.take() {
                    done(self.chosen.get());
                }
            }
            WM_GETOBJECT => {
                let me = self.me.clone();
                let buttons = move || me.upgrade().and_then(|open| Some(open.bar.try_borrow().ok()?.readable())).unwrap_or_default();
                return readable::answer(self.window.get(), w, l, &self.title, buttons);
            }
            readable::PRESS => self.act(|bar| bar.choose_at(w)),
            WM_SETCURSOR if l as u16 == HTCLIENT as u16 => {
                let is_over = self.bar.try_borrow().is_ok_and(|bar| bar.is_over_button());
                show_cursor(Some(if is_over { Cursor::Hand } else { Cursor::Arrow }));
                return Some(1);
            }
            WM_ACTIVATE if w as u16 == WA_INACTIVE as u16 => self.close(),
            WM_MOUSEMOVE => {
                if !self.is_over.replace(true) {
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window.get(), dwHoverTime: 0 };
                    TrackMouseEvent(&mut track);
                }
                self.act(|bar| bar.moved(Some(at)));
            }
            WM_MOUSELEAVE => {
                self.is_over.set(false);
                self.act(|bar| bar.moved(None));
            }
            WM_LBUTTONDOWN => {
                SetCapture(self.window.get());
                self.act(|bar| bar.press(at));
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                self.act(|bar| bar.release(at));
            }
            WM_KEYDOWN => {
                let to = match w as VIRTUAL_KEY {
                    VK_ESCAPE => {
                        self.close();
                        return Some(0);
                    }
                    VK_RETURN | VK_SPACE => {
                        self.act(|bar| bar.choose());
                        return Some(0);
                    }
                    VK_TAB if held().shift => Move::Back,
                    VK_TAB => Move::Next,
                    VK_LEFT => Move::Left,
                    VK_RIGHT => Move::Right,
                    VK_UP => Move::Up,
                    VK_DOWN => Move::Down,
                    _ => return None,
                };
                self.act(|bar| bar.go(to));
                let buttons = self.bar.borrow().readable();
                readable::tell_focus(self.window.get(), &buttons);
            }
            _ => return None,
        }
        Some(0)
    }
}
