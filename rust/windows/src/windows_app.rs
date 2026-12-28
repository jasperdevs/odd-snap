//! Waits for the shortcut or a click on the icon, and starts a capture.

use crate::graphics_card::GraphicsCard;
use crate::overlay::Overlay;
use crate::screen::{self, Monitor};
use crate::tray::{self, Tray};
use crate::clipboard;
use oddsnap_core::capture::Outcome;
use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SHORTCUT: i32 = 1;

struct App {
    overlay: Overlay,
    card: RefCell<Option<GraphicsCard>>,
    tray: Tray,
    /// For a test on a hidden desktop, where Windows lets nobody read the screen.
    made_up: bool,
    /// What Explorer sends to all windows when it started again.
    explorer_started: u32,
}

thread_local! {
    static APP: RefCell<Option<std::rc::Rc<App>>> = const { RefCell::new(None) };
    static TRAY_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub fn use_real_pixels() {
    // SAFETY: called before there are any windows.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn run(made_up: bool) -> ExitCode {
    let window = tray::make_window(Some(on_message));
    TRAY_WINDOW.set(window);
    // Not the shortcut of the released OddSnap, so both can run.
    // SAFETY: the window belongs to this thread.
    if window.is_null() || unsafe { RegisterHotKey(window, SHORTCUT, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'S')) } == 0 {
        eprintln!("Ctrl+Alt+Shift+S is taken, probably by another copy of this program.");
        return ExitCode::FAILURE;
    }
    let Some(overlay) = Overlay::new(finish) else { return ExitCode::FAILURE };
    let app = App {
        overlay,
        card: RefCell::new(GraphicsCard::new()),
        made_up,
        tray: Tray::new(window, "OddSnap in Rust (test): Ctrl+Alt+Shift+S"),
        // SAFETY: the text lives as long as the call.
        explorer_started: unsafe { RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()) },
    };
    APP.set(Some(std::rc::Rc::new(app)));
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    APP.set(None); // takes the icon away
    ExitCode::SUCCESS
}

fn capture(app: &App) {
    if app.overlay.is_open() {
        return;
    }
    let Some(monitor) = Monitor::under_pointer() else { return };
    let picture = if app.made_up {
        Some((vec![0xFF46_82B4; monitor.area.w as usize * monitor.area.h as usize], false))
    } else {
        screen::grab(&mut app.card.borrow_mut(), &monitor)
    };
    if let Some((picture, _)) = picture {
        app.overlay.open(&monitor, picture);
    }
}

fn finish(outcome: Outcome, pixels: &[u32], width: i32) {
    // Recording and the others are not moved yet.
    if let Outcome::Area(area) = outcome {
        clipboard::copy(TRAY_WINDOW.get(), &clipboard::as_dib(pixels, width, area));
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Not borrowed any more when a menu or a capture sends more messages here.
    let app = APP.with(|a| a.try_borrow().ok().and_then(|a| a.clone()));
    if let Some(app) = app {
        match (message, l as u32) {
            (WM_HOTKEY, _) | (tray::MESSAGE, WM_LBUTTONUP) => capture(&app),
            (tray::MESSAGE, WM_RBUTTONUP) => match app.tray.menu() {
                tray::CAPTURE => capture(&app),
                tray::QUIT => PostQuitMessage(0),
                _ => {}
            },
            _ if message == app.explorer_started => app.tray.add(),
            _ => return DefWindowProcW(window, message, w, l),
        }
        return 0;
    }
    DefWindowProcW(window, message, w, l)
}
