//! The window of the capture screen. It is made once and stays hidden between captures, because making a window
//! takes longer than showing one.

use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use crate::{window_list, window_parts};
use oddsnap_core::bar::{Action, Bar};
use oddsnap_core::capture::{CaptureScreen, Change, Cursor, Key, Options, Outcome};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::prompt::Prompt;
use oddsnap_core::settings::Settings;
use oddsnap_core::tools::{arrange, Tool, PINNED};
use std::cell::RefCell;
use std::rc::Rc;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TIP: usize = 1;
const TIP_DELAY: u32 = 80;

/// The parts of a window were found on another thread. It brings a `Parts`.
const PARTS: u32 = WM_APP + 1;
type Parts = (Rect, Point, Vec<Rect>);

struct Open {
    /// The part of the screen that is covered.
    area: Rect,
    /// The parts of a window are being looked for.
    looking: bool,
    screen: CaptureScreen,
    frozen: Vec<u32>,
    shown: Picture,
}

type Done = Box<dyn FnMut(Outcome, &[u32], i32)>;
/// Shows a menu with the tools that are not on the bar, at a place on the screen. Gives the one that was chosen.
type Menu = Rc<dyn Fn(&[Tool], &str, Point) -> Option<&'static str>>;

struct State {
    open: Option<Open>,
    icons: IconCache,
    fonts: Rc<RefCell<WindowsFonts>>,
    done: Done,
    menu: Menu,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// How a capture starts, with texts in the language of the user.
pub struct Start<'a> {
    pub tool: &'a str,
    pub tip: &'a dyn Fn(&Action) -> String,
    /// "Capture" and "Cancel", for changing an area before it is taken.
    pub adjust: Option<[String; 2]>,
    /// For a recording or scrolling, in place of the tools.
    pub prompt: Option<Prompt>,
}

pub struct Overlay {
    pub window: HWND,
}

fn cloak(window: HWND, on: bool) {
    let on = i32::from(on);
    // SAFETY: the value is an i32, as this attribute wants.
    unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK as u32, &on as *const i32 as _, 4) };
}

impl Overlay {
    /// `done` gets what was chosen, and the pixels and width of the frozen picture.
    pub fn new(done: impl FnMut(Outcome, &[u32], i32) + 'static, menu: impl Fn(&[Tool], &str, Point) -> Option<&'static str> + 'static) -> Option<Self> {
        let class = crate::wide("OddSnapRustCapture");
        // SAFETY: the class name lives until the window is made.
        let window = unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(on_message),
                hInstance: module,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            });
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0,
                null_mut(), null_mut(), module, null(),
            )
        };
        if window.is_null() {
            return None;
        }
        let off = 1i32;
        // SAFETY: the value is an i32, as this attribute wants.
        unsafe { DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED as u32, &off as *const i32 as _, 4) };
        STATE.set(Some(State { open: None, icons: IconCache::default(), fonts: Rc::default(), done: Box::new(done), menu: Rc::new(menu) }));
        Some(Self { window })
    }

    pub fn choose_tool(&self, tool: &str) {
        handle(self.window, |s| s.choose_tool(tool));
    }

    /// It asks for an area for something else than a screenshot.
    pub fn has_prompt(&self) -> bool {
        STATE.with_borrow(|s| s.as_ref().and_then(|s| s.open.as_ref()).is_some_and(|open| open.screen.has_prompt()))
    }

    pub fn is_open(&self) -> bool {
        STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.open.is_some()))
    }

    /// Shows the frozen picture with the bar on it, both at once. The bar is on the monitor with the pointer.
    pub fn open(&self, monitor: &Monitor, area: Rect, frozen: Vec<u32>, settings: &Settings, start: Start) -> bool {
        let Some(mut shown) = Picture::new(area.w, area.h).filter(|p| p.pixels().len() == frozen.len()) else {
            return false;
        };
        let look = screen::look(monitor.scale * settings.ui_scale);
        let work = Rect::new(monitor.work.x - area.x, monitor.work.y - area.y, monitor.work.w, monitor.work.h);
        let tools = arrange(settings.tool_order.as_deref(), settings.enabled_tools.as_deref());
        let pinned: Vec<&str> = settings.pinned_tools.as_ref().map_or(PINNED.to_vec(), |ids| ids.iter().map(String::as_str).collect());
        let options = Options {
            magnifier: settings.magnifier,
            guides: settings.guides,
            center_shape: settings.center_shape,
            adjust: start.adjust,
            prompt: start.prompt,
            monitors: Monitor::all().iter().map(|m| Rect::new(m.area.x - area.x, m.area.y - area.y, m.area.w, m.area.h)).collect(),
        };
        let fonts = STATE.with_borrow(|s| s.as_ref().unwrap().fonts.clone());
        let mut capture = CaptureScreen::new(area.w, area.h, Bar::new(&tools, &pinned, work, &look), look, options, fonts);
        let tips = capture.bar().buttons.iter().map(|(action, _)| (start.tip)(action)).collect();
        capture.set_tips(tips);
        capture.choose_tool(start.tool);
        let all = Rect::new(0, 0, area.w, area.h);
        STATE.with_borrow_mut(|s| {
            capture.draw(&frozen, shown.pixels_mut(), &mut s.as_mut().unwrap().icons, all);
        });

        // SAFETY: the window belongs to this thread. Nothing is borrowed while Windows sends messages to it.
        unsafe {
            // Drawn before anyone can see it, so it never flashes empty.
            cloak(self.window, true);
            SetWindowPos(self.window, HWND_TOPMOST, area.x, area.y, area.w, area.h, SWP_SHOWWINDOW | SWP_NOACTIVATE);
            let dc = GetDC(self.window);
            screen::show(&shown, dc, all);
            ReleaseDC(self.window, dc);
            ValidateRect(self.window, null());
        }
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().open = Some(Open { area, looking: false, screen: capture, frozen, shown }));
        cloak(self.window, false);
        // SAFETY: as above.
        unsafe {
            SetForegroundWindow(self.window);
            SetFocus(self.window);
        }
        // Not earlier, so nobody waits for it. No message can come in between.
        if settings.detect_windows {
            let windows = window_list::all(area, self.window);
            STATE.with_borrow_mut(|s| {
                if let Some(open) = s.as_mut().and_then(|s| s.open.as_mut()) {
                    open.screen.set_windows(windows);
                }
            });
        }
        true
    }

    /// Waits until what was drawn is on the screen.
    pub fn wait_until_shown() {
        // SAFETY: takes nothing.
        unsafe { DwmFlush() };
    }

    /// What the window shows now.
    pub fn picture(&self) -> Option<(Vec<u32>, i32)> {
        STATE.with_borrow(|s| s.as_ref()?.open.as_ref().map(|o| (o.shown.pixels().to_vec(), o.shown.width)))
    }

    pub fn bar(&self) -> Option<Bar> {
        STATE.with_borrow(|s| s.as_ref()?.open.as_ref().map(|o| o.screen.bar().clone()))
    }
}

/// Lets the capture screen handle something and draws what changed. Does nothing when there is no capture.
fn handle(window: HWND, act: impl FnOnce(&mut CaptureScreen) -> Change) {
    let finished = STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let open = s.open.as_mut()?;
        // SAFETY: takes only a number.
        open.screen.set_shift(unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0);
        let change = act(&mut open.screen);
        if !change.redraw.is_empty() {
            open.screen.draw(&open.frozen, open.shown.pixels_mut(), &mut s.icons, change.redraw);
            screen::invalidate(window, change.redraw);
        }
        Some((change.outcome?, s.open.take()?))
    });
    let Some((outcome, open)) = finished else { return };
    // SAFETY: the window belongs to this thread, and nothing is borrowed.
    unsafe {
        ReleaseCapture();
        ShowWindow(window, SW_HIDE);
    }
    // It may show messages or start a new capture, so nothing can be borrowed while it runs.
    let done = STATE.with_borrow_mut(|s| s.as_mut().map(|s| std::mem::replace(&mut s.done, Box::new(|_, _, _| {}))));
    if let Some(mut done) = done {
        done(outcome, &open.frozen, open.shown.width);
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().done = done);
    }
}

/// Asks a program for the parts of its window when they are wanted.
fn look_for_parts(window: HWND) {
    let wanted = STATE.with_borrow_mut(|s| {
        let open = s.as_mut()?.open.as_mut().filter(|open| !open.looking)?;
        let wanted = open.screen.wants_parts()?;
        open.looking = true;
        Some((wanted, open.area))
    });
    let Some(((of, at), area)) = wanted else { return };
    let to = window as isize;
    std::thread::spawn(move || {
        let on_screen = Rect::new(of.x + area.x, of.y + area.y, of.w, of.h);
        let program = window_list::at(on_screen);
        let found = program.map(|program| window_parts::around(program, Point { x: at.x + area.x, y: at.y + area.y }));
        let parts = found.unwrap_or_default().iter().map(|r| Rect::new(r.x - area.x, r.y - area.y, r.w, r.h)).collect();
        let parts: *mut Parts = Box::into_raw(Box::new((of, at, parts)));
        // SAFETY: a window can get messages from every thread. If it is gone, the result comes back here.
        unsafe {
            if PostMessageW(to as HWND, PARTS, 0, parts as LPARAM) == 0 {
                drop(Box::from_raw(parts));
            }
        }
    });
}

/// Nothing is borrowed while the menu is open, because messages go on.
fn show_menu(window: HWND) {
    let wanted = STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let screen = &mut s.open.as_mut()?.screen;
        let button = screen.take_menu()?;
        Some((s.menu.clone(), screen.bar().rest.clone(), screen.tool(), Point { x: button.right(), y: screen.bar().area.bottom() + 8 }))
    });
    let Some((menu, tools, chosen, at)) = wanted else { return };
    let mut p = POINT { x: at.x, y: at.y };
    // SAFETY: the window belongs to this thread.
    unsafe { ClientToScreen(window, &mut p) };
    if let Some(tool) = menu(&tools, chosen, Point { x: p.x, y: p.y }) {
        handle(window, |s| s.choose_tool(tool));
    }
}

fn point(l: LPARAM) -> Point {
    // Can be left of or above the window, so both halves have a sign.
    Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(window, &mut paint);
            let r = paint.rcPaint;
            STATE.with(|s| {
                if let Ok(s) = s.try_borrow() {
                    if let Some(open) = s.as_ref().and_then(|s| s.open.as_ref()) {
                        screen::show(&open.shown, dc, Rect::edges(r.left, r.top, r.right, r.bottom));
                    }
                }
            });
            EndPaint(window, &paint);
            return 0;
        }
        WM_SETCURSOR => {
            let cursor = STATE.with(|s| s.try_borrow().ok().and_then(|s| Some(s.as_ref()?.open.as_ref()?.screen.cursor())));
            let cursor = match cursor.unwrap_or(Cursor::Cross) {
                Cursor::Cross => IDC_CROSS,
                Cursor::Arrow => IDC_ARROW,
                Cursor::Hand => IDC_HAND,
                Cursor::Move => IDC_SIZEALL,
                Cursor::Sideways => IDC_SIZEWE,
                Cursor::UpAndDown => IDC_SIZENS,
                Cursor::Falling => IDC_SIZENWSE,
                Cursor::Rising => IDC_SIZENESW,
            };
            SetCursor(LoadCursorW(null_mut(), cursor));
            return 1;
        }
        WM_MOUSEMOVE => {
            let mut waits = false;
            handle(window, |s| {
                let change = s.pointer_moved(point(l));
                waits = s.waits_for_tip();
                change
            });
            if waits {
                SetTimer(window, TIP, TIP_DELAY, None);
            }
            look_for_parts(window);
        }
        WM_MOUSEWHEEL => {
            // These are on the screen, not in the window.
            let mut p = POINT { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
            ScreenToClient(window, &mut p);
            handle(window, |s| s.wheel((w >> 16) as i16 > 0, Point { x: p.x, y: p.y }));
            look_for_parts(window);
        }
        PARTS => {
            let (of, at, parts) = *Box::from_raw(l as *mut Parts);
            STATE.with_borrow_mut(|s| {
                if let Some(open) = s.as_mut().and_then(|s| s.open.as_mut()) {
                    open.looking = false;
                }
            });
            handle(window, |s| s.set_parts(of, at, &parts));
            // The pointer can be somewhere else by now.
            look_for_parts(window);
        }
        WM_LBUTTONDBLCLK => {
            SetCapture(window);
            handle(window, |s| s.pointer_pressed_twice(point(l)));
        }
        WM_TIMER if w == TIP => {
            KillTimer(window, TIP);
            handle(window, |s| s.show_tip());
        }
        WM_LBUTTONDOWN => {
            SetCapture(window);
            handle(window, |s| s.pointer_pressed(point(l)));
        }
        WM_LBUTTONUP => {
            handle(window, |s| s.pointer_released(point(l)));
            ReleaseCapture();
            show_menu(window);
        }
        WM_KEYDOWN if w == usize::from(VK_ESCAPE) => handle(window, |s| s.cancel()),
        WM_KEYDOWN => {
            let key = match w as u16 {
                VK_RETURN => Key::Enter,
                VK_LEFT => Key::Left,
                VK_UP => Key::Up,
                VK_RIGHT => Key::Right,
                VK_DOWN => Key::Down,
                VK_TAB => Key::Tab,
                _ => return DefWindowProcW(window, message, w, l),
            };
            handle(window, |s| s.key(key));
        }
        // The picture no longer fits the monitor.
        WM_DISPLAYCHANGE => handle(window, |s| s.cancel()),
        WM_CLOSE => handle(window, |s| s.cancel()),
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}
