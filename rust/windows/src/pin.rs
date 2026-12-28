//! Captures that float above other windows. What they do and look like comes from `oddsnap_editor::pin`. The app keeps
//! one [`Pins`].
#![allow(dead_code)] // The app does not pin anything yet.

use crate::editor_window::{print_from, Host};
use crate::pane_window::{attach, held, on_message, show_cursor, Receiver, GONE};
use crate::popup::{self, Entry, Row};
use crate::screen::{self, Monitor, Picture};
use crate::{clipboard, menu};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_editor::pin::{self, Moved, Pin, PinAsk};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct Pins {
    host: Rc<dyn Host>,
    open: RefCell<Vec<Rc<Pinned>>>,
}

struct Pinned {
    me: Weak<Pinned>,
    pins: Weak<Pins>,
    host: Rc<dyn Host>,
    window: Cell<HWND>,
    /// The saved capture, when there is one.
    path: Option<PathBuf>,
    pin: RefCell<Pin>,
    shown: RefCell<Option<Picture>>,
    /// As it was last told to Windows.
    opacity: Cell<u8>,
    is_over: Cell<bool>,
}

fn look(scale: f32, host: &dyn Host) -> Look {
    screen::look(scale * host.ui_scale())
}

/// Around all monitors.
fn screens() -> Rect {
    // SAFETY: only asks for numbers.
    let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|what| unsafe { GetSystemMetrics(what) });
    Rect::new(x, y, w, h)
}

fn rows(all: Vec<pin::Row>) -> Vec<Row> {
    let entry = |(id, text): (usize, String)| Entry { id, text, ..Entry::default() };
    let row = |row| match row {
        pin::Row::Entry(id, text) => Row::Entry(entry((id, text))),
        pin::Row::Group(name, entries) => Row::Group(name, entries.into_iter().map(entry).collect()),
        pin::Row::Separator => Row::Separator,
    };
    all.into_iter().map(row).collect()
}

impl Pins {
    pub fn new(host: Rc<dyn Host>) -> Rc<Self> {
        Rc::new(Self { host, open: RefCell::default() })
    }

    pub fn close_all(&self) {
        // Closing one takes it out of the list.
        let all = self.open.borrow().clone();
        all.iter().for_each(|pinned| pinned.close());
    }

    /// `path` is the saved capture, when there is one.
    pub fn open(self: &Rc<Self>, picture: Image, path: Option<PathBuf>) {
        if picture.width < 1 || picture.height < 1 {
            return;
        }
        let Some(monitor) = Monitor::under_pointer() else { return };
        let pin = Pin::new(picture, look(monitor.scale, &*self.host), monitor.work, screens());
        let (place, class) = (pin.place(), crate::wide("OddSnapRustPin"));
        let title = crate::wide(&self.host.words()(pin::TITLE));
        let pinned = Rc::new_cyclic(|me| Pinned {
            me: me.clone(),
            pins: Rc::downgrade(self),
            host: self.host.clone(),
            window: Cell::new(null_mut()),
            path,
            pin: RefCell::new(pin),
            shown: RefCell::default(),
            opacity: Cell::new(255),
            is_over: Cell::new(false),
        });
        // SAFETY: the texts live until the window is made, which owns what it is given.
        let window = unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
            let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(style, class.as_ptr(), title.as_ptr(), WS_POPUP, place.x, place.y, place.w, place.h, null_mut(), null_mut(), module, null());
            if window.is_null() {
                let why = std::io::Error::last_os_error().to_string();
                self.host.tell_error("Pin failed", "OddSnap could not open this image.", &why);
                return;
            }
            attach(window, pinned.clone());
            window
        };
        pinned.window.set(window);
        self.open.borrow_mut().push(pinned.clone());
        pinned.show(Moved { is_drawn: true, ..Moved::default() });
        // SAFETY: the window belongs to this thread.
        unsafe {
            ShowWindow(window, SW_SHOW);
            SetForegroundWindow(window);
        }
    }
}

impl Pinned {
    fn act(&self, act: impl FnOnce(&mut Pin) -> Moved) -> bool {
        // Windows sends messages while it moves the window, for what is done already.
        let Ok(mut pin) = self.pin.try_borrow_mut() else { return false };
        let moved = act(&mut pin);
        drop(pin);
        self.show(moved);
        if let Some(ask) = moved.ask {
            self.answer(ask);
        }
        moved.taken
    }

    fn show(&self, moved: Moved) {
        let window = self.window.get();
        let (place, opacity) = {
            let pin = self.pin.borrow();
            (pin.place(), (pin.opacity() * 255.0).round() as u8)
        };
        if moved.is_drawn {
            let mut picture = Picture::new(place.w, place.h);
            if let Some(picture) = &mut picture {
                self.pin.borrow_mut().draw(picture.pixels_mut());
            }
            // Without memory for a larger one it stays as it is.
            if picture.is_none() {
                return;
            }
            *self.shown.borrow_mut() = picture;
        }
        if moved.is_drawn || self.opacity.replace(opacity) != opacity {
            self.opacity.set(opacity);
            // Windows can say that the scale changed while this moves it, and then this comes again.
            let Some(picture) = self.shown.take() else { return };
            let (at, size, from) = (POINT { x: place.x, y: place.y }, SIZE { cx: picture.width, cy: picture.height }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: opacity, AlphaFormat: AC_SRC_ALPHA as u8 };
            // SAFETY: the picture is as large as it says, and lives until Windows has copied it.
            unsafe { UpdateLayeredWindow(window, null_mut(), &at, &size, picture.dc, &from, 0, &blend, ULW_ALPHA) };
            self.shown.borrow_mut().get_or_insert(picture);
        } else if moved.is_placed {
            // SAFETY: the window belongs to this thread.
            unsafe { SetWindowPos(window, null_mut(), place.x, place.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
    }

    fn answer(&self, ask: PinAsk) {
        let picture = || self.pin.borrow().picture().clone();
        match ask {
            PinAsk::Close => self.close(),
            PinAsk::CloseAll => {
                if let Some(pins) = self.pins.upgrade() {
                    pins.close_all();
                }
            }
            PinAsk::Copy => {
                let path = self.path.as_deref().filter(|path| path.is_file());
                if !clipboard::copy(self.window.get(), &picture(), path) {
                    self.host.tell_error("Copy failed", "Windows clipboard is busy or unavailable. Try again in a moment.", "");
                }
            }
            PinAsk::Edit => {
                self.host.edit(picture(), self.path.clone().filter(|path| path.is_file()));
                self.close();
            }
            PinAsk::Print => print_from(&*self.host, self.window.get(), picture()),
        }
    }

    fn show_menu(&self, at: Point) {
        self.pin.borrow_mut().let_go();
        let (words, look) = (self.host.words(), screen::look(self.scale()));
        let all = rows(Pin::menu(&*words));
        if let Some(id) = popup::show(self.window.get(), &all, at, false, self.host.is_right_to_left(), &look) {
            self.act(|pin| pin.menu_chosen(id));
        }
    }

    fn scale(&self) -> f32 {
        // SAFETY: only asks about a window.
        unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(self.window.get()) as f32 / 96.0 }
    }

    fn close(&self) {
        let window = self.window.get();
        if !window.is_null() {
            // SAFETY: the window belongs to this thread.
            unsafe { DestroyWindow(window) };
        }
    }
}

impl Receiver for Pinned {
    unsafe fn message(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let window = self.window.get();
        match message {
            GONE => {
                self.window.set(null_mut());
                if let (Some(pins), Some(me)) = (self.pins.upgrade(), self.me.upgrade()) {
                    pins.open.borrow_mut().retain(|open| !Rc::ptr_eq(open, &me));
                }
            }
            WM_SETCURSOR if l as u16 == HTCLIENT as u16 => {
                if let Ok(pin) = self.pin.try_borrow() {
                    show_cursor(Some(pin.cursor()));
                }
                return Some(1);
            }
            // The window moves with the mouse, so only places on the screens are sure.
            WM_LBUTTONDOWN => {
                SetCapture(window);
                self.pin.borrow_mut().press(menu::pointer());
            }
            WM_MOUSEMOVE => {
                if !self.is_over.replace(true) {
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                    TrackMouseEvent(&mut track);
                }
                self.act(|pin| pin.moved(menu::pointer()));
            }
            WM_LBUTTONUP => {
                // Before the mouse is given back, which would let go of it.
                self.act(|pin| pin.release(menu::pointer()));
                ReleaseCapture();
            }
            WM_CAPTURECHANGED => {
                if let Ok(mut pin) = self.pin.try_borrow_mut() {
                    pin.let_go();
                }
            }
            WM_MOUSELEAVE => {
                self.is_over.set(false);
                self.act(Pin::leave);
            }
            WM_MOUSEWHEEL => {
                self.act(|pin| pin.wheel((w >> 16) as i16 > 0, menu::pointer(), held()));
            }
            WM_KEYDOWN => {
                if !self.act(|pin| pin.key(w as u32, held())) {
                    return None;
                }
            }
            // The right button, or the key for menus.
            WM_CONTEXTMENU => {
                let place = self.pin.borrow().place();
                self.show_menu(if l == -1 { Point { x: place.x + place.w / 2, y: place.y + place.h / 2 } } else { menu::pointer() });
            }
            WM_DPICHANGED => {
                let look = look(w as u16 as f32 / 96.0, &*self.host);
                self.act(|pin| pin.set_look(look, screens()));
            }
            WM_DISPLAYCHANGE => {
                let look = look(self.scale(), &*self.host);
                self.act(|pin| pin.set_look(look, screens()));
            }
            _ => return None,
        }
        Some(0)
    }
}
