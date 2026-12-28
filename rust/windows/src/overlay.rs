//! The window of the capture screen. It is made once and stays hidden between captures, because making a window
//! takes longer than showing one.

use crate::pane_window::{self, held, is_pen, now, Clicks};
use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use oddsnap_desktop::caught;
use crate::{clipboard, clipboard_read, menu, readable, window_list, window_parts};
use oddsnap_core::bar::Bar;
use oddsnap_core::capture::{CaptureScreen, Named, Options, Outcome};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::prompt::Prompt;
use oddsnap_core::settings::Settings;
use oddsnap_core::tools::{arrange, PINNED};
use oddsnap_editor::board::Words;
use oddsnap_editor::capture_board::{CaptureBoard, Step, Want};
use oddsnap_editor::{toolset, Choices, Mouse, MouseButton, What};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TIP: usize = 1;
const TIP_DELAY: u32 = 80;
/// Something on the board moves on its own.
const TICK: usize = 2;
/// Looks whether something came above it.
const ON_TOP: usize = 3;
const ON_TOP_EVERY: u32 = 100;

/// The parts of a window were found on another thread. It brings a `Parts`.
const PARTS: u32 = WM_APP + 1;
type Parts = (Rect, Point, Vec<Rect>);
/// Escape was pressed, whatever window has the keyboard.
const ESCAPE: u32 = WM_APP + 2;
/// Another window took the keyboard.
const TAKE_BACK: u32 = WM_APP + 3;

struct Open {
    /// The part of the screen that is covered.
    area: Rect,
    /// The parts of a window are being looked for.
    looking: bool,
    capture: CaptureBoard,
    shown: Picture,
    input: Input,
    /// The window that was in front before.
    behind: HWND,
}

#[derive(Default)]
struct Input {
    clicks: Clicks,
    /// What is left of a turn of the wheel that was no whole step.
    wheel: i32,
    /// The first half of a letter that has two.
    half: Option<u16>,
    /// The key did something, so its letter is not typed.
    skips_letter: bool,
    types: bool,
    /// The pointer is on this window.
    is_over: bool,
    /// When the timer comes.
    due: Option<u64>,
}

type Done = Box<dyn FnMut(Outcome, &CaptureBoard)>;

struct State {
    open: Option<Open>,
    icons: IconCache,
    fonts: Rc<RefCell<WindowsFonts>>,
    done: Done,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// What watches the keyboard, and the window that is told.
    static WATCH: Cell<(HHOOK, HWND)> = const { Cell::new((null_mut(), null_mut())) };
}

/// Whether Escape was pressed since this was asked last. Asked once when a capture starts, so that only what comes after
/// it counts.
pub fn was_escape_pressed() -> bool {
    // SAFETY: only asks for a number.
    unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) != 0 }
}

/// Windows does not always let a program have the keyboard, and Escape has to work anyway.
unsafe extern "system" fn watch_keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (watch, window) = WATCH.get();
    let is_down = code >= 0 && matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    if is_down && (*(l as *const KBDLLHOOKSTRUCT)).vkCode == u32::from(VK_ESCAPE) && PostMessageW(window, ESCAPE, 0, 0) != 0 {
        return 1;
    }
    CallNextHookEx(watch, code, w, l)
}

fn watch_escape(window: HWND) {
    // SAFETY: it is taken away by `stop_watching`, on the same thread.
    let watch = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch_keys), GetModuleHandleW(null()), 0) };
    WATCH.set((watch, window));
}

fn stop_watching() {
    let (watch, _) = WATCH.replace((null_mut(), null_mut()));
    if !watch.is_null() {
        // SAFETY: made by `watch_escape`.
        unsafe { UnhookWindowsHookEx(watch) };
    }
}

/// A window that was in front can bring itself above this one, as some games do all the time.
fn stay_above(window: HWND, behind: HWND) {
    // SAFETY: only asks about windows, and moves the one of this thread.
    unsafe {
        let mut above = GetWindow(window, GW_HWNDPREV);
        while !above.is_null() && above != behind {
            above = GetWindow(above, GW_HWNDPREV);
        }
        if !above.is_null() {
            SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// How a capture starts, with texts in the language of the user.
pub struct Start<'a> {
    pub tool: &'a str,
    /// For each tool, and each other button of the bar.
    pub names: Vec<Named>,
    pub right_to_left: bool,
    /// "Capture" and "Cancel", for changing an area before it is taken.
    pub adjust: Option<[String; 2]>,
    /// For a recording or scrolling, in place of the tools.
    pub prompt: Option<Prompt>,
    /// Everything in the settings file, and the words of the user, once something is drawn.
    pub settings: Rc<dyn Fn() -> Value>,
    pub words: Words,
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
    /// `done` gets what was chosen, and what was drawn.
    pub fn new(done: impl FnMut(Outcome, &CaptureBoard) + 'static) -> Option<Self> {
        let class = crate::wide("OddSnapRustCapture");
        // SAFETY: the class name lives until the window is made.
        let window = unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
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
        // Whoever shares the screen or records it does not show this.
        // SAFETY: the window belongs to this thread.
        unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };
        // Letters choose tools until there is a text.
        pane_window::allow_letters(window, false);
        let off = 1i32;
        // SAFETY: the value is an i32, as this attribute wants.
        unsafe { DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED as u32, &off as *const i32 as _, 4) };
        STATE.set(Some(State { open: None, icons: IconCache::default(), fonts: Rc::default(), done: Box::new(done) }));
        Some(Self { window })
    }

    pub fn choose_tool(&self, tool: &str) {
        handle(self.window, |s| s.choose_tool(tool));
    }

    /// It asks for an area for something else than a screenshot.
    pub fn has_prompt(&self) -> bool {
        STATE.with_borrow(|s| s.as_ref().and_then(|s| s.open.as_ref()).is_some_and(|open| open.capture.screen().has_prompt()))
    }

    pub fn is_open(&self) -> bool {
        is_open()
    }

    /// Shows the frozen picture with the bar on it, both at once. The bar is on the monitor with the pointer. False when
    /// there is no memory for it.
    pub fn open(&self, monitor: &Monitor, area: Rect, frozen: Vec<u32>, settings: &Settings, start: Start) -> bool {
        let Some(mut shown) = Picture::new(area.w, area.h).filter(|p| p.pixels().len() == frozen.len()) else {
            return false;
        };
        let look = screen::look(monitor.scale * settings.ui_scale);
        let work = Rect::new(monitor.work.x - area.x, monitor.work.y - area.y, monitor.work.w, monitor.work.h);
        let tools = arrange(settings.tool_order.as_deref(), settings.enabled_tools.as_deref());
        let pinned: Vec<&str> = settings.pinned_tools.as_ref().map_or(PINNED.to_vec(), |ids| ids.iter().map(String::as_str).collect());
        let here = |r: Rect| Rect::new(r.x - area.x, r.y - area.y, r.w, r.h).intersect(Rect::new(0, 0, area.w, area.h));
        let monitors = Monitor::all();
        let options = Options {
            magnifier: settings.magnifier,
            guides: settings.guides,
            center_shape: settings.center_shape,
            adjust: start.adjust,
            prompt: start.prompt,
            monitors: monitors.iter().map(|m| Rect::new(m.area.x - area.x, m.area.y - area.y, m.area.w, m.area.h)).collect(),
            works: monitors.iter().map(|m| here(m.work)).filter(|work| !work.is_empty()).collect(),
            origin: Point { x: area.x, y: area.y },
            right_to_left: start.right_to_left,
        };
        let fonts = STATE.with_borrow(|s| s.as_ref().unwrap().fonts.clone());
        let mut capture = CaptureScreen::new(area.w, area.h, Bar::new(&tools, &pinned, work, settings.side, &look), look, options, fonts.clone());
        capture.set_names(start.names);
        let (all_settings, words, ui_scale) = (start.settings, start.words, settings.ui_scale);
        let make = move || {
            let settings = all_settings();
            let families = oddsnap_core::text::Fonts::families(&mut *fonts.borrow_mut());
            oddsnap_editor::Options {
                tools: tools.clone(),
                shortcuts: toolset::shortcuts(&settings),
                choices: Choices::read(&settings, &families),
                in_editor: false,
                ui_scale,
                fonts: fonts.clone(),
                words: words.clone(),
            }
        };
        let frozen = Image { pixels: frozen, width: area.w, height: area.h };
        // Lines drawn by hand look different each time.
        let mut capture = CaptureBoard::new(capture, frozen, look, now() as i32, Box::new(make));
        capture.choose_tool(start.tool);
        let all = Rect::new(0, 0, area.w, area.h);
        STATE.with_borrow_mut(|s| {
            capture.draw(shown.pixels_mut(), &mut s.as_mut().unwrap().icons, all);
        });

        // SAFETY: only asks for a window.
        let behind = unsafe { GetForegroundWindow() };
        let open = |capture, shown| {
            STATE.with_borrow_mut(|s| s.as_mut().unwrap().open = Some(Open { area, looking: false, capture, shown, input: Input::default(), behind }));
        };
        if was_escape_pressed() {
            // Nobody has seen it yet, and nobody will. It ends later, because the caller is not done.
            open(capture, shown);
            // SAFETY: only a message to a window of this thread.
            unsafe { PostMessageW(self.window, ESCAPE, 0, 0) };
            return true;
        }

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
        open(capture, shown);
        cloak(self.window, false);
        // SAFETY: as above.
        unsafe {
            SetForegroundWindow(self.window);
            SetFocus(self.window);
            SetTimer(self.window, ON_TOP, ON_TOP_EVERY, None);
        }
        watch_escape(self.window);
        // Not earlier, so nobody waits for it. No message can come in between.
        if settings.detect_windows {
            let windows = window_list::all(area, self.window);
            STATE.with_borrow_mut(|s| {
                if let Some(open) = s.as_mut().and_then(|s| s.open.as_mut()) {
                    open.capture.set_windows(windows);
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
        STATE.with_borrow(|s| s.as_ref()?.open.as_ref().map(|o| o.capture.bar().clone()))
    }
}

/// Lets the capture screen handle something and draws what changed. False when it meant nothing, or without a capture.
fn handle(window: HWND, act: impl FnOnce(&mut CaptureBoard) -> Step) -> bool {
    let step = caught::run(|| STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let open = s.open.as_mut()?;
        let step = act(&mut open.capture);
        if !step.redraw.is_empty() {
            open.capture.draw(open.shown.pixels_mut(), &mut s.icons, step.redraw);
            screen::invalidate(window, step.redraw);
        }
        let types = open.capture.caret_area().is_some();
        if std::mem::replace(&mut open.input.types, types) != types {
            pane_window::allow_letters(window, types);
        }
        let next = open.capture.next_tick().map(|wait| now() + wait);
        match (next, open.input.due) {
            // A timer that is set again with every move of the mouse would never come.
            (Some(next), due) if due.is_none_or(|due| due > next) => {
                open.input.due = Some(next);
                // SAFETY: the window belongs to this thread.
                unsafe { SetTimer(window, TICK, next.saturating_sub(now()).clamp(1, 60_000) as u32, None) };
            }
            _ => {}
        }
        Some(step)
    }));
    let Some(step) = step else {
        // It covers the whole screen, so it must not stay after a mistake.
        finish(window, Outcome::Cancelled);
        return false;
    };
    let Some(step) = step else { return false };
    match step.want {
        Some(Want::CopyText(text)) => {
            // The log has it when that fails.
            let _ = clipboard::copy_text(window, &text);
        }
        Some(Want::PasteText) => {
            if let Some(text) = clipboard_read::text(window) {
                handle(window, |capture| capture.text(&text));
            }
        }
        None => {}
    }
    if let Some(outcome) = step.outcome {
        finish(window, outcome);
    }
    step.taken
}

fn finish(window: HWND, outcome: Outcome) {
    let Some(mut open) = STATE.with_borrow_mut(|s| s.as_mut().and_then(|s| s.open.take())) else { return };
    stop_watching();
    // SAFETY: the window belongs to this thread, and nothing is borrowed.
    unsafe {
        KillTimer(window, TICK);
        KillTimer(window, ON_TOP);
        ReleaseCapture();
        ShowWindow(window, SW_HIDE);
    }
    if open.input.types {
        pane_window::allow_letters(window, false);
    }
    caught::run(|| open.capture.finish());
    // It may show messages or start a new capture, so nothing can be borrowed while it runs.
    let done = STATE.with_borrow_mut(|s| s.as_mut().map(|s| std::mem::replace(&mut s.done, Box::new(|_, _| {}))));
    if let Some(mut done) = done {
        caught::run(|| done(outcome, &open.capture));
        STATE.with_borrow_mut(|s| s.as_mut().unwrap().done = done);
    }
}

fn input<T>(act: impl FnOnce(&mut Input) -> T) -> Option<T> {
    STATE.with_borrow_mut(|s| Some(act(&mut s.as_mut()?.open.as_mut()?.input)))
}

fn mouse(window: HWND, what: What, at: Point) -> bool {
    let mouse = Mouse { what, at, held: held(), pen: is_pen(), now: now() };
    handle(window, |capture| capture.mouse(mouse))
}

fn press(window: HWND, button: MouseButton, at: Point) {
    // SAFETY: the window belongs to this thread.
    unsafe { SetCapture(window) };
    let clicks = input(|input| input.clicks.press(button, at)).unwrap_or(1);
    mouse(window, What::Press(button, clicks), at);
}

/// Beside the caret, if there is one.
fn place_letters(window: HWND) {
    let caret = STATE.with_borrow(|s| s.as_ref()?.open.as_ref()?.capture.caret_area());
    if let Some(caret) = caret {
        pane_window::place_letters(window, caret);
    }
}

/// Asks a program for the parts of its window when they are wanted.
fn look_for_parts(window: HWND) {
    let wanted = STATE.with_borrow_mut(|s| {
        let open = s.as_mut()?.open.as_mut().filter(|open| !open.looking)?;
        let wanted = open.capture.screen().wants_parts()?;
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

/// A screen reader pressed one of the buttons.
fn press_button(window: HWND, number: usize) {
    let button = STATE.with_borrow(|s| s.as_ref()?.open.as_ref()?.capture.readable().into_iter().nth(number));
    if let Some(at) = button.map(|button| button.middle()) {
        mouse(window, What::Move, at);
        mouse(window, What::Press(MouseButton::Left, 1), at);
        mouse(window, What::Release(MouseButton::Left), at);
    }
}

fn is_open() -> bool {
    STATE.with(|s| s.try_borrow().is_ok_and(|s| s.as_ref().is_some_and(|s| s.open.is_some())))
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
            let cursor = STATE.with(|s| s.try_borrow().ok().and_then(|s| Some(s.as_ref()?.open.as_ref()?.capture.cursor())));
            pane_window::show_cursor(Some(cursor.unwrap_or(oddsnap_editor::Cursor::Cross)));
            return 1;
        }
        WM_MOUSEMOVE => {
            let mut waits = false;
            let mouse = Mouse { what: What::Move, at: point(l), held: held(), pen: is_pen(), now: now() };
            handle(window, |s| {
                let step = s.mouse(mouse);
                waits = s.screen().waits_for_tip();
                step
            });
            if waits {
                SetTimer(window, TIP, TIP_DELAY, None);
            }
            if input(|input| std::mem::replace(&mut input.is_over, true)) == Some(false) {
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                TrackMouseEvent(&mut track);
            }
            look_for_parts(window);
        }
        WM_MOUSELEAVE => {
            input(|input| input.is_over = false);
            // It also comes when something appears under the pointer. Then the pointer is still here.
            let area = STATE.with_borrow(|s| Some(s.as_ref()?.open.as_ref()?.area));
            let at = menu::pointer();
            if let Some(area) = area.filter(|area| !area.contains(at)) {
                mouse(window, What::Leave, Point { x: at.x - area.x, y: at.y - area.y });
            }
        }
        // Clicks and letters would go to another program that the user cannot see.
        WM_ACTIVATE if w as u16 == WA_INACTIVE as u16 && is_open() => {
            PostMessageW(window, TAKE_BACK, 0, 0);
        }
        TAKE_BACK if is_open() => {
            SetForegroundWindow(window);
            SetFocus(window);
        }
        WM_TIMER if w == ON_TOP => {
            if let Some(behind) = STATE.with_borrow(|s| Some(s.as_ref()?.open.as_ref()?.behind)) {
                stay_above(window, behind);
            }
        }
        WM_GETOBJECT => {
            let buttons = || STATE.with(|s| s.try_borrow().ok().and_then(|s| Some(s.as_ref()?.open.as_ref()?.capture.readable()))).unwrap_or_default();
            return readable::answer(window, w, l, "OddSnap", buttons).unwrap_or_else(|| DefWindowProcW(window, message, w, l));
        }
        readable::PRESS => press_button(window, w),
        WM_MOUSEWHEEL => {
            // These are on the screen, not in the window.
            let mut p = POINT { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
            ScreenToClient(window, &mut p);
            let steps = input(|input| pane_window::wheel_steps(&mut input.wheel, i32::from((w >> 16) as i16))).unwrap_or(0);
            for _ in 0..steps.abs() {
                mouse(window, What::Wheel(steps > 0), Point { x: p.x, y: p.y });
            }
            look_for_parts(window);
        }
        PARTS => {
            let (of, at, parts) = *Box::from_raw(l as *mut Parts);
            STATE.with_borrow_mut(|s| {
                if let Some(open) = s.as_mut().and_then(|s| s.open.as_mut()) {
                    open.looking = false;
                }
            });
            handle(window, |s| s.with_screen(|s| s.set_parts(of, at, &parts)));
            // The pointer can be somewhere else by now.
            look_for_parts(window);
        }
        WM_TIMER if w == TIP => {
            KillTimer(window, TIP);
            handle(window, |s| s.with_screen(|s| s.show_tip()));
        }
        WM_TIMER if w == TICK => {
            KillTimer(window, TICK);
            input(|input| input.due = None);
            handle(window, |s| s.tick(now()));
        }
        WM_LBUTTONDOWN => press(window, MouseButton::Left, point(l)),
        WM_RBUTTONDOWN => press(window, MouseButton::Right, point(l)),
        WM_LBUTTONUP => {
            mouse(window, What::Release(MouseButton::Left), point(l));
            ReleaseCapture();
        }
        WM_RBUTTONUP => {
            mouse(window, What::Release(MouseButton::Right), point(l));
            ReleaseCapture();
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if w != usize::from(VK_PROCESSKEY) => {
            let taken = handle(window, |s| s.key(w as u32, held(), now()));
            input(|input| input.skips_letter = taken);
            if !taken {
                return DefWindowProcW(window, message, w, l);
            }
        }
        WM_CHAR => {
            let typed = input(|input| if input.skips_letter { None } else { pane_window::letter(&mut input.half, w as u16) });
            if let Some(letter) = typed.flatten() {
                handle(window, |s| s.text(letter.encode_utf8(&mut [0; 4])));
            }
        }
        // Its key did something, so it must not beep.
        WM_SYSCHAR if input(|input| input.skips_letter) == Some(true) => {}
        // What is typed is drawn here, and only the letters that can be chosen by Windows.
        WM_IME_SETCONTEXT => return DefWindowProcW(window, message, w, l & !(ISC_SHOWUICOMPOSITIONWINDOW as isize)),
        WM_IME_STARTCOMPOSITION => place_letters(window),
        WM_IME_COMPOSITION => {
            let (done, composing) = pane_window::composed(window, l as u32);
            if let Some(text) = done {
                handle(window, |s| s.compose("", 0));
                handle(window, |s| s.text(&text));
            }
            if let Some((text, caret)) = composing {
                handle(window, |s| s.compose(&text, caret));
            }
            place_letters(window);
        }
        WM_IME_ENDCOMPOSITION => {
            handle(window, |s| s.compose("", 0));
        }
        // The picture no longer fits the monitor.
        WM_DISPLAYCHANGE | WM_CLOSE | ESCAPE => {
            handle(window, CaptureBoard::cancel);
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::bar::{Action, Side};
    use oddsnap_core::canvas::Canvas;
    use oddsnap_core::capture::CenterShape;
    use oddsnap_core::look::{Color, Look};
    use oddsnap_core::message::{self, Kind, Message};
    use oddsnap_core::tools::ALL;

    /// Only in a file, for whoever wants to look: `cargo test -p oddsnap-windows -- --ignored how_the_capture_screen_looks`.
    #[test]
    #[ignore]
    fn how_the_capture_screen_looks() {
        const SIZE: (i32, i32) = (1000, 700);
        let (part, white) = (Rect::new(0, 0, SIZE.0, SIZE.1), Color::rgb(255, 255, 255));
        let looks = [
            Look::new(true, Color::rgb(76, 194, 255), 1.0),
            Look::new(false, Color::rgb(0, 95, 184), 1.0),
            Look::of_contrast_theme(Color::rgb(32, 32, 32), white, Color::rgb(142, 227, 240), Color::rgb(38, 59, 80), 1.0),
        ];
        let fonts: Rc<RefCell<WindowsFonts>> = Rc::default();
        let mut icons = IconCache::default();
        let mut all = Vec::new();
        for (look, right_to_left) in looks.into_iter().zip([false, true, false]) {
            let bar = Bar::new(&ALL, &PINNED, part, Side::Top, &look);
            let options = Options {
                magnifier: true, guides: false, center_shape: CenterShape::Free, monitors: vec![part], works: vec![part],
                origin: Point { x: 0, y: 0 }, right_to_left, adjust: None, prompt: None,
            };
            let mut capture = CaptureScreen::new(SIZE.0, SIZE.1, bar, look, options, fonts.clone());
            let named = |tool: &oddsnap_core::tools::Tool| Named { action: Action::Tool(*tool), tip: tool.label.into(), key: "Ctrl+1".into() };
            capture.set_names(ALL.iter().map(named).collect());
            let frozen: Vec<u32> = (0..SIZE.0 * SIZE.1).map(|i| 0xFF60_90C0 + (i % SIZE.0 / 8) as u32).collect();
            let mut drawn = frozen.clone();
            // The size of an area first, and then the menu over it.
            capture.pointer_pressed(Point { x: 60, y: 300 });
            capture.pointer_moved(Point { x: 300, y: 450 });
            capture.draw(&frozen, &mut drawn, &mut icons, Rect::new(0, 250, 480, 450));
            capture.choose_tool("line");
            let more = capture.readable()[capture.bar().buttons.len() - 3].middle();
            capture.pointer_moved(more);
            capture.pointer_pressed(more);
            capture.pointer_released(more);
            capture.pointer_moved(Point { x: more.x - 60, y: more.y + 120 });
            capture.draw(&frozen, &mut drawn, &mut icons, Rect::new(0, 0, SIZE.0, 250));
            capture.draw_menu(&mut drawn, &mut icons, part);
            let note = Message { kind: Kind::Warning, title: "A title".into(), body: "What happened".into(), action: Some("Open".into()), ..Default::default() };
            let card = message::draw(&note, &look, &mut *fonts.borrow_mut(), &mut icons, true).picture;
            let at = Rect::new(40, 560, card.width, card.height);
            Canvas::new(&mut drawn, SIZE.0, SIZE.1, part).fill_round_with(at, 8.0, |x, y| {
                let [b, g, r, _] = card.pixels[((y - at.y) * at.w + x - at.x) as usize].to_le_bytes();
                Color::rgb(r, g, b)
            });
            all.extend(drawn);
        }
        let file = std::env::temp_dir().join("oddsnap-rust-capture.png");
        std::fs::write(&file, Image { pixels: all, width: SIZE.0, height: SIZE.1 * 3 }.png().unwrap()).unwrap();
        println!("{}", file.display());
    }
}
