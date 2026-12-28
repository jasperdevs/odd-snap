//! One window for everything that is drawn by `oddsnap_editor`: the editor itself, what it asks, and the editor for
//! stickers. What is in it is a [`Pane`]. All windows are on the thread of the app and need its message loop.

use crate::popup::{self, Entry, Row};
use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use crate::{clipboard, clipboard_read};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Look;
use oddsnap_drawing::Modifiers;
use oddsnap_editor::board::{SharedFonts, Words};
use oddsnap_editor::pane::{Pane, Reaction, Want};
use oddsnap_editor::{title_back, Cursor, Menu, Mouse, MouseButton, What};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::Ime::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TICK: usize = 1;

thread_local! {
    /// All windows have the same letters, which take a while to load.
    static FONTS: Rc<RefCell<WindowsFonts>> = Rc::default();
}

pub fn fonts() -> SharedFonts {
    FONTS.with(|fonts| fonts.clone() as SharedFonts)
}

/// How a window opens.
pub struct Setup {
    /// It belongs to this window, which takes no input until it closes. Null for a window of its own.
    pub owner: HWND,
    pub words: Words,
    pub right_to_left: bool,
    /// The size that the user chose for everything of OddSnap.
    pub ui_scale: f32,
}

/// What has to be known to make what is in a window.
pub struct Opening {
    pub look: Look,
    pub has_contrast: bool,
    /// The monitor without its taskbar.
    pub screen: (i32, i32),
    /// How high the title is.
    pub title: i32,
}

type Answer<P> = Rc<dyn Fn(&Window<P>, <P as Pane>::Ask)>;
type Dropped<P> = Rc<dyn Fn(&Window<P>, Vec<PathBuf>)>;

/// A window that is open, or was. Copies are the same window.
pub struct Window<P: Pane + 'static>(Rc<Inner<P>>);

impl<P: Pane + 'static> Clone for Window<P> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

struct Inner<P: Pane + 'static> {
    me: Weak<Inner<P>>,
    /// Null once it is closed.
    window: Cell<HWND>,
    owner: HWND,
    right_to_left: bool,
    ui_scale: f32,
    pane: RefCell<P>,
    shown: RefCell<Option<Picture>>,
    answer: RefCell<Option<Answer<P>>>,
    dropped: RefCell<Option<Dropped<P>>>,
    closed: RefCell<Option<Box<dyn FnOnce()>>>,
    input: RefCell<Input>,
    /// When the timer comes.
    due: Cell<Option<u64>>,
    /// Whether letters can be put together, as it was last told to Windows.
    types: Cell<bool>,
}

#[derive(Default)]
struct Input {
    held: Vec<MouseButton>,
    clicks: Clicks,
    pointer: Point,
    is_over: bool,
    /// Parts of a turn of a fine wheel.
    wheel: i32,
    /// The key was used, so its letter is not typed.
    skips_letter: bool,
    /// The first half of a letter that needs two.
    half: Option<u16>,
}

/// How often a button was pressed in a row. Windows only counts to two.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clicks {
    last: Option<(MouseButton, Point, u64)>,
    count: u32,
}

impl Clicks {
    /// A press, with what Windows says about a click of two.
    pub fn press(&mut self, button: MouseButton, at: Point) -> u32 {
        // SAFETY: only asks for settings.
        let (longest, size) = unsafe { (u64::from(GetDoubleClickTime()), (GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK))) };
        self.add(button, at, now(), longest, size)
    }

    fn add(&mut self, button: MouseButton, at: Point, now: u64, longest: u64, (w, h): (i32, i32)) -> u32 {
        let is_next = self.last.is_some_and(|(before, p, then)| {
            before == button && now.saturating_sub(then) <= longest && (at.x - p.x).abs() * 2 <= w && (at.y - p.y).abs() * 2 <= h
        });
        self.count = if is_next { self.count + 1 } else { 1 };
        self.last = Some((button, at, now));
        self.count
    }
}

/// Whole steps of a wheel. A turn the other way starts again.
pub fn wheel_steps(rest: &mut i32, turned: i32) -> i32 {
    if rest.signum() * turned.signum() < 0 {
        *rest = 0;
    }
    *rest += turned;
    let steps = *rest / WHEEL_DELTA as i32;
    *rest -= steps * WHEEL_DELTA as i32;
    steps
}

/// Letters from the two bytes that Windows sends, of which some letters need two.
pub fn letter(half: &mut Option<u16>, unit: u16) -> Option<char> {
    match (half.take(), unit) {
        (_, 0xD800..=0xDBFF) => {
            *half = Some(unit);
            None
        }
        (Some(first), 0xDC00..=0xDFFF) => char::decode_utf16([first, unit]).next()?.ok(),
        _ => char::from_u32(unit.into()).filter(|letter| !letter.is_control()),
    }
}

/// A window of this size in the middle of `around`, inside of `area`.
fn placed((w, h): (i32, i32), around: Rect, area: Rect) -> Rect {
    let (w, h) = (w.min(area.w), h.min(area.h));
    let inside = |at: i32, size: i32, from: i32, to: i32| at.clamp(from, from.max(to - size));
    let (x, y) = (around.x + (around.w - w) / 2, around.y + (around.h - h) / 2);
    Rect::new(inside(x, w, area.x, area.right()), inside(y, h, area.y, area.bottom()), w, h)
}

/// The theme has high contrast.
pub fn has_contrast() -> bool {
    // SAFETY: Windows gets the real size, and fills it in.
    unsafe {
        let mut contrast: HIGHCONTRASTW = std::mem::zeroed();
        contrast.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, &mut contrast as *mut _ as _, 0) != 0 && contrast.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}

pub fn now() -> u64 {
    // SAFETY: only reads the clock.
    unsafe { GetTickCount64() }
}

pub fn held() -> Modifiers {
    // SAFETY: only reads which keys are down.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    Modifiers { shift: down(VK_SHIFT), ctrl: down(VK_CONTROL), alt: down(VK_MENU) }
}

pub fn show_cursor(cursor: Option<Cursor>) {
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

/// Windows has none for turning, so this one is drawn: the icon, with an edge so it shows on anything. Made once.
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

fn turn_pixels(size: i32) -> Vec<u32> {
    let icon = size * 9 / 16;
    let mask = oddsnap_core::icons::IconCache::default().get("rotateRight", false, icon).to_vec();
    let start = (size - icon) / 2;
    let cover = |x: i32, y: i32| {
        let (x, y) = (x - start, y - start);
        if (0..icon).contains(&x) && (0..icon).contains(&y) { u32::from(mask[(y * icon + x) as usize]) } else { 0 }
    };
    let pixel = |x: i32, y: i32| {
        let black = cover(x, y);
        let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        let alpha = near.map(|(dx, dy)| cover(x + dx, y + dy)).max().unwrap_or(0);
        // White with black on it.
        (alpha << 24) | ((255 - black) * 0x01_0101)
    };
    (0..size).flat_map(|y| (0..size).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect()
}

fn turn_cursor() -> HCURSOR {
    // SAFETY: Windows copies both pictures, which are freed here.
    unsafe {
        let size = GetSystemMetrics(SM_CXCURSOR).max(32);
        let Some(mut picture) = Picture::new(size, size) else { return null_mut() };
        picture.pixels_mut().copy_from_slice(&turn_pixels(size));
        let mask = CreateBitmap(size, size, 1, 1, null());
        let icon = ICONINFO { fIcon: 0, xHotspot: size as u32 / 2, yHotspot: size as u32 / 2, hbmMask: mask, hbmColor: picture.bitmap() };
        let cursor = CreateIconIndirect(&icon);
        DeleteObject(mask);
        cursor
    }
}

impl<P: Pane + 'static> Window<P> {
    /// `make` gets what there is to know, and `answer` everything that the window cannot do itself. It is called while
    /// nothing is borrowed, so it can use the window, close it or open others.
    pub fn open(setup: Setup, make: impl FnOnce(&Opening) -> P, answer: impl Fn(&Self, P::Ask) + 'static) -> Option<Self> {
        let Setup { owner, words, right_to_left, ui_scale } = setup;
        let (monitor, around) = place_of(owner)?;
        let dpi = (monitor.scale * 96.0).round() as u32;
        let is_part = !owner.is_null();
        let frame = frame(style(is_part, true), dpi);
        let opening = Opening {
            look: screen::look(monitor.scale * ui_scale),
            has_contrast: has_contrast(),
            screen: (monitor.work.w, monitor.work.h),
            title: -frame.y,
        };
        let pane = make(&opening);
        let style = style(is_part, pane.smallest().is_some());
        let (width, height) = pane.opening_size();
        let frame = self::frame(style, dpi);
        let place = placed((width + frame.w, height + frame.h), around, monitor.work);
        let title = crate::wide(&words(pane.title()));
        let inner = Rc::new_cyclic(|me| Inner {
            me: me.clone(),
            window: Cell::new(null_mut()),
            owner,
            right_to_left,
            ui_scale,
            pane: RefCell::new(pane),
            shown: RefCell::default(),
            answer: RefCell::new(Some(Rc::new(answer))),
            dropped: RefCell::default(),
            closed: RefCell::default(),
            input: RefCell::default(),
            due: Cell::default(),
            types: Cell::new(true),
        });
        let class = crate::wide("OddSnapRustPane");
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
            let window = CreateWindowExW(ex_style(is_part), class.as_ptr(), title.as_ptr(), style, place.x, place.y, place.w, place.h, owner, null_mut(), module, null());
            if window.is_null() {
                return None;
            }
            attach(window, inner.clone());
            window
        };
        inner.window.set(window);
        inner.color_title(&opening.look);
        inner.sized();
        inner.watch_typing();
        // SAFETY: the windows belong to this thread.
        unsafe {
            if is_part {
                EnableWindow(owner, 0);
            }
            ShowWindow(window, SW_SHOWNORMAL);
            SetForegroundWindow(window);
        }
        Some(Self(inner))
    }

    /// Above the windows of all programs.
    pub fn keep_on_top(&self) {
        // SAFETY: the window belongs to this thread.
        unsafe { SetWindowPos(self.handle(), HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
    }

    /// Null once it is closed.
    pub fn handle(&self) -> HWND {
        self.0.window.get()
    }

    pub fn is(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// What is done when it is gone, whoever closed it.
    pub fn when_closed(&self, act: impl FnOnce() + 'static) {
        *self.0.closed.borrow_mut() = Some(Box::new(act));
    }

    /// Files can be dropped on it.
    pub fn when_dropped(&self, act: impl Fn(&Self, Vec<PathBuf>) + 'static) {
        *self.0.dropped.borrow_mut() = Some(Rc::new(act));
        // SAFETY: the window belongs to this thread.
        unsafe { DragAcceptFiles(self.handle(), 1) };
    }

    /// Looks at what is in it. None while it is used already, which only happens inside of another `with` or `tell`.
    pub fn with<R>(&self, look: impl FnOnce(&P) -> R) -> Option<R> {
        self.0.pane.try_borrow().ok().map(|pane| look(&pane))
    }

    /// Tells it something, and does what it wants then.
    pub fn tell(&self, act: impl FnOnce(&mut P) -> Reaction<P::Ask>) {
        self.0.act(act);
    }

    /// In front of others, also when it was minimized.
    pub fn bring_forward(&self) {
        let window = self.handle();
        // SAFETY: the window belongs to this thread. Without one nothing happens.
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            // What it asks is in front of it, and takes the keyboard.
            SetForegroundWindow(GetLastActivePopup(window));
        }
    }

    /// Without asking. The one it belongs to takes input again.
    pub fn close(&self) {
        self.0.close();
    }
}

fn style(is_part: bool, can_be_sized: bool) -> u32 {
    let sized = if can_be_sized { WS_THICKFRAME | WS_MAXIMIZEBOX } else { 0 };
    WS_CAPTION | WS_SYSMENU | sized | if is_part { 0 } else { WS_MINIMIZEBOX }
}

fn ex_style(is_part: bool) -> u32 {
    if is_part { WS_EX_DLGMODALFRAME } else { WS_EX_APPWINDOW }
}

/// What is around the inside of a window. Its corner is the inside, so it is left of and above 0.
fn frame(style: u32, dpi: u32) -> Rect {
    let mut around = RECT::default();
    // SAFETY: fills in the rectangle.
    unsafe { AdjustWindowRectExForDpi(&mut around, style, 0, 0, dpi) };
    Rect::edges(around.left, around.top, around.right, around.bottom)
}

/// The monitor for a new window, and what it goes in the middle of.
fn place_of(owner: HWND) -> Option<(Monitor, Rect)> {
    if owner.is_null() {
        let monitor = Monitor::under_pointer()?;
        return Some((monitor, monitor.work));
    }
    let mut area = RECT::default();
    // SAFETY: fills in the rectangle.
    let monitor = unsafe {
        GetWindowRect(owner, &mut area);
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
    };
    let monitor = Monitor::all().into_iter().find(|one| one.handle == monitor)?;
    Some((monitor, Rect::edges(area.left, area.top, area.right, area.bottom)))
}

/// What a window tells. `GONE` comes last.
pub trait Receiver {
    /// None for what Windows does itself.
    unsafe fn message(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
}

pub fn point(l: LPARAM) -> Point {
    // Can be left of or above the window, so both halves have a sign.
    Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) }
}

impl<P: Pane + 'static> Inner<P> {
    fn handle(&self) -> Option<Window<P>> {
        self.me.upgrade().map(Window)
    }

    fn inside(&self) -> (i32, i32) {
        let mut area = RECT::default();
        // SAFETY: fills in the rectangle.
        unsafe { GetClientRect(self.window.get(), &mut area) };
        (area.right.max(1), area.bottom.max(1))
    }

    fn act(&self, act: impl FnOnce(&mut P) -> Reaction<P::Ask>) -> bool {
        // An answer can come after it was closed. Without a window Windows would draw all others again.
        if self.window.get().is_null() {
            return false;
        }
        // Windows can send a message while it does something for another one. Input that comes then is lost.
        let Ok(mut pane) = self.pane.try_borrow_mut() else { return false };
        let reaction = act(&mut pane);
        drop(pane);
        self.follow(reaction)
    }

    /// Nothing is borrowed here.
    fn follow(&self, reaction: Reaction<P::Ask>) -> bool {
        let window = self.window.get();
        if !reaction.redraw.is_empty() {
            screen::invalidate(window, reaction.redraw);
        }
        self.watch_typing();
        self.set_timer();
        if self.input.borrow().is_over {
            self.show_cursor();
        }
        let taken = reaction.taken;
        match reaction.want {
            None => {}
            Some(Want::CopyText(text)) => {
                // The log has it when that fails.
                let _ = clipboard::copy_text(window, &text);
            }
            Some(Want::PasteText) => {
                if let Some(text) = clipboard_read::text(window) {
                    self.act(|pane| pane.text(&text));
                }
            }
            Some(Want::Menu(menu)) => self.show_menu(&menu),
            Some(Want::Own(ask)) => {
                let answer = self.answer.borrow().clone();
                if let (Some(answer), Some(me)) = (answer, self.handle()) {
                    answer(&me, ask);
                }
            }
        }
        taken
    }

    fn show_menu(&self, menu: &Menu) {
        let row = |(i, entry): (usize, &oddsnap_editor::Entry)| {
            let (text, shortcut) = (entry.label.clone(), entry.shortcut.clone());
            Row::Entry(Entry { id: i + 1, text, shortcut, icon: entry.icon, is_chosen: entry.is_chosen, is_off: !entry.is_enabled })
        };
        let rows: Vec<Row> = menu.entries.iter().enumerate().map(row).collect();
        let mut at = POINT { x: menu.at.x, y: menu.at.y };
        // SAFETY: changes the point.
        unsafe { ClientToScreen(self.window.get(), &mut at) };
        // Its button is pressed, but the menu gets it when it is let go.
        self.let_go();
        let chosen = popup::show(self.window.get(), &rows, Point { x: at.x, y: at.y }, menu.is_above, self.right_to_left, &screen::look(self.scale()));
        if let Some(entry) = chosen.and_then(|id| menu.entries.get(id - 1)) {
            self.act(|pane| pane.menu_chosen(entry.id));
        }
    }

    /// The mouse went elsewhere, for a menu or another window.
    fn let_go(&self) {
        let (held, at) = {
            let mut input = self.input.borrow_mut();
            (std::mem::take(&mut input.held), input.pointer)
        };
        if !held.is_empty() {
            // SAFETY: only gives back what this window has.
            unsafe { ReleaseCapture() };
        }
        for button in held {
            self.mouse(What::Release(button), at);
        }
    }

    fn set_timer(&self) {
        let window = self.window.get();
        let next = self.pane.try_borrow().ok().and_then(|pane| pane.next_tick()).map(|wait| now() + wait);
        // A timer that is set again with every move of the mouse would never come.
        match (next, self.due.get()) {
            (Some(next), due) if due.is_none_or(|due| due > next) => {
                self.due.set(Some(next));
                // SAFETY: the window belongs to this thread.
                unsafe { SetTimer(window, TICK, next.saturating_sub(now()).clamp(1, 60_000) as u32, None) };
            }
            (None, Some(_)) => self.stop_timer(),
            _ => {}
        }
    }

    fn stop_timer(&self) {
        self.due.set(None);
        // SAFETY: the window belongs to this thread.
        unsafe { KillTimer(self.window.get(), TICK) };
    }

    fn show_cursor(&self) {
        if let Ok(pane) = self.pane.try_borrow() {
            show_cursor(pane.cursor());
        }
    }

    fn scale(&self) -> f32 {
        // SAFETY: only asks about a window.
        unsafe { GetDpiForWindow(self.window.get()) as f32 / 96.0 * self.ui_scale }
    }

    /// The bar with the title looks like the rest.
    fn color_title(&self, look: &Look) {
        let (dark, back) = (u32::from(look.text.r > 127), title_back(look));
        let title = u32::from(back.b) << 16 | u32::from(back.g) << 8 | u32::from(back.r);
        for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, dark), (DWMWA_CAPTION_COLOR, title)] {
            // SAFETY: both values are four bytes. Windows 10 knows no colors there and says no.
            unsafe { DwmSetWindowAttribute(self.window.get(), what as u32, (&raw const value).cast(), 4) };
        }
    }

    /// The inside has another size.
    fn sized(&self) {
        let (width, height) = self.inside();
        *self.shown.borrow_mut() = Picture::new(width, height);
        self.act(|pane| pane.resize(width, height));
        screen::invalidate(self.window.get(), Rect::EMPTY);
    }

    fn follow_the_look(&self) {
        let look = screen::look(self.scale());
        self.color_title(&look);
        self.act(|pane| pane.set_look(look, has_contrast()));
        screen::invalidate(self.window.get(), Rect::EMPTY);
    }

    fn paint(&self) {
        // SAFETY: what was begun is ended, and the picture lives until then.
        unsafe {
            let mut paint = std::mem::zeroed();
            let dc = BeginPaint(self.window.get(), &mut paint);
            let part = Rect::edges(paint.rcPaint.left, paint.rcPaint.top, paint.rcPaint.right, paint.rcPaint.bottom);
            if let (Ok(mut pane), Ok(mut shown)) = (self.pane.try_borrow_mut(), self.shown.try_borrow_mut()) {
                if let Some(shown) = &mut *shown {
                    pane.draw(shown.pixels_mut(), part);
                    screen::show(shown, dc, part);
                }
            }
            EndPaint(self.window.get(), &paint);
        }
    }

    fn mouse(&self, what: What, at: Point) -> bool {
        self.act(|pane| pane.mouse(Mouse { what, at, held: held(), pen: is_pen(), now: now() }))
    }

    fn press(&self, button: MouseButton, at: Point) {
        // SAFETY: the window belongs to this thread.
        unsafe { SetCapture(self.window.get()) };
        let clicks = {
            let mut input = self.input.borrow_mut();
            input.pointer = at;
            if !input.held.contains(&button) {
                input.held.push(button);
            }
            input.clicks.press(button, at)
        };
        self.mouse(What::Press(button, clicks), at);
    }

    fn release(&self, button: MouseButton, at: Point) {
        let (was_held, is_last) = {
            let mut input = self.input.borrow_mut();
            input.pointer = at;
            let was_held = input.held.contains(&button);
            input.held.retain(|one| *one != button);
            (was_held, input.held.is_empty())
        };
        if is_last {
            // SAFETY: only gives back what this window has.
            unsafe { ReleaseCapture() };
        }
        if was_held {
            self.mouse(What::Release(button), at);
        }
    }

    fn moved(&self, at: Point) {
        let (was_over, before) = {
            let mut input = self.input.borrow_mut();
            (std::mem::replace(&mut input.is_over, true), std::mem::replace(&mut input.pointer, at))
        };
        if !was_over {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window.get(), dwHoverTime: 0 };
            // SAFETY: the window belongs to this thread.
            unsafe { TrackMouseEvent(&mut track) };
        } else if before == at {
            // Windows also says so when something under the pointer changed.
            return;
        }
        self.mouse(What::Move, at);
    }

    // Letters

    /// Outside of a text box letters choose tools, so they must not go to what puts letters together.
    fn watch_typing(&self) {
        let window = self.window.get();
        let Some(area) = self.pane.try_borrow().ok().map(|pane| pane.caret_area()) else { return };
        if self.types.replace(area.is_some()) != area.is_some() {
            allow_letters(window, area.is_some());
        }
    }

    /// Where Windows shows the letters that can be chosen.
    fn place_letters(&self) {
        let Some(area) = self.pane.try_borrow().ok().and_then(|pane| pane.caret_area()) else { return };
        place_letters(self.window.get(), area);
    }

    fn composed(&self, what: u32) {
        let (done, composing) = composed(self.window.get(), what);
        if let Some(text) = done {
            self.act(|pane| pane.compose("", 0));
            self.act(|pane| pane.text(&text));
        }
        if let Some((text, caret)) = composing {
            self.act(|pane| pane.compose(&text, caret));
        }
        self.place_letters();
    }

    fn close(&self) {
        let window = self.window.get();
        if window.is_null() {
            return;
        }
        // SAFETY: the windows belong to this thread. Windows goes back to the owner, but only if it takes input by then.
        unsafe {
            if !self.owner.is_null() {
                EnableWindow(self.owner, 1);
            }
            DestroyWindow(window);
        }
    }

    fn is_gone(&self) {
        self.window.set(null_mut());
        // They can hold this window, which would keep both forever.
        let (answer, dropped) = (self.answer.take(), self.dropped.take());
        drop((answer, dropped));
        self.shown.take();
        let closed = self.closed.take();
        if let Some(closed) = closed {
            closed();
        }
    }
}

/// Whether what puts letters together may have the keyboard.
pub fn allow_letters(window: HWND, allows: bool) {
    // SAFETY: the window belongs to this thread.
    unsafe { ImmAssociateContextEx(window, null_mut(), if allows { IACE_DEFAULT } else { 0 }) };
}

/// Where Windows shows the letters that can be chosen: beside the caret.
pub fn place_letters(window: HWND, caret: Rect) {
    with_letters(window, |context| {
        let area = RECT { left: caret.x, top: caret.y, right: caret.right(), bottom: caret.bottom() };
        let at = POINT { x: area.left, y: area.bottom };
        // SAFETY: both are only read.
        unsafe {
            ImmSetCompositionWindow(context, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: area.left, y: area.top }, rcArea: area });
            ImmSetCandidateWindow(context, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: at, rcArea: area });
        }
    });
}

/// What `WM_IME_COMPOSITION` brought: letters that are done, and those that are still put together with the caret in them.
pub fn composed(window: HWND, what: u32) -> (Option<String>, Option<(String, usize)>) {
    let done = (what & GCS_RESULTSTR != 0).then(|| with_letters(window, |context| composed_text(context, GCS_RESULTSTR)).unwrap_or_default());
    let composing = (what & GCS_COMPSTR != 0).then(|| {
        let (text, caret) = with_letters(window, |context| {
            // SAFETY: only asks for a number.
            (composed_text(context, GCS_COMPSTR), unsafe { ImmGetCompositionStringW(context, GCS_CURSORPOS, null_mut(), 0) })
        })
        .unwrap_or_default();
        // Windows counts halves of letters.
        let caret = text.encode_utf16().take(caret.max(0) as usize).filter(|unit| !(0xDC00..=0xDFFF).contains(unit)).count();
        (text, caret)
    });
    (done, composing)
}

fn with_letters<R>(window: HWND, act: impl FnOnce(HIMC) -> R) -> Option<R> {
    // SAFETY: the context is given back.
    unsafe {
        let context = ImmGetContext(window);
        if context.is_null() {
            return None;
        }
        let result = act(context);
        ImmReleaseContext(window, context);
        Some(result)
    }
}

fn composed_text(context: HIMC, what: u32) -> String {
    // SAFETY: Windows says how many bytes it needs, and gets that many.
    unsafe {
        let bytes = ImmGetCompositionStringW(context, what, null_mut(), 0).max(0);
        let mut text = vec![0u16; bytes as usize / 2];
        ImmGetCompositionStringW(context, what, text.as_mut_ptr() as _, bytes as u32);
        String::from_utf16_lossy(&text)
    }
}

/// Windows makes a mouse out of pens and fingers, and says so. A finger is not exact.
pub fn is_pen() -> bool {
    // SAFETY: only reads a number of the last message.
    let extra = unsafe { GetMessageExtraInfo() } as u32;
    extra & 0xFFFF_FF00 == 0xFF51_5700 && extra & 0x80 == 0
}

impl<P: Pane + 'static> Receiver for Inner<P> {
    unsafe fn message(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let window = self.window.get();
        match message {
            GONE => self.is_gone(),
            WM_PAINT => self.paint(),
            WM_ERASEBKGND => return Some(1),
            WM_SIZE if w != SIZE_MINIMIZED as usize => self.sized(),
            WM_GETMINMAXINFO => {
                let smallest = self.pane.try_borrow().ok().and_then(|pane| pane.smallest())?;
                let frame = frame(GetWindowLongW(window, GWL_STYLE) as u32, GetDpiForWindow(window));
                (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: smallest.0 + frame.w, y: smallest.1 + frame.h };
            }
            WM_DPICHANGED => {
                let to = &*(l as *const RECT);
                let (mut size, dpi) = ((to.right - to.left, to.bottom - to.top), w as u16 as u32);
                // The new look first, so one that always has the same size knows it.
                self.follow_the_look();
                if let Some((w, h)) = self.pane.try_borrow().ok().filter(|pane| pane.smallest().is_none()).map(|pane| pane.opening_size()) {
                    let frame = frame(GetWindowLongW(window, GWL_STYLE) as u32, dpi);
                    size = (w + frame.w, h + frame.h);
                }
                SetWindowPos(window, null_mut(), to.left, to.top, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.follow_the_look();
                return None;
            }
            WM_SETCURSOR if l as u16 == HTCLIENT as u16 => {
                self.show_cursor();
                return Some(1);
            }
            WM_MOUSEMOVE => self.moved(point(l)),
            WM_MOUSELEAVE => {
                self.input.borrow_mut().is_over = false;
                let at = self.input.borrow().pointer;
                self.mouse(What::Leave, at);
            }
            WM_LBUTTONDOWN => self.press(MouseButton::Left, point(l)),
            WM_MBUTTONDOWN => self.press(MouseButton::Middle, point(l)),
            WM_RBUTTONDOWN => self.press(MouseButton::Right, point(l)),
            WM_LBUTTONUP => self.release(MouseButton::Left, point(l)),
            WM_MBUTTONUP => self.release(MouseButton::Middle, point(l)),
            WM_RBUTTONUP => self.release(MouseButton::Right, point(l)),
            WM_CAPTURECHANGED if l as HWND != window => self.let_go(),
            WM_MOUSEWHEEL => {
                // These are on the screen, not in the window.
                let mut at = POINT { x: point(l).x, y: point(l).y };
                ScreenToClient(window, &mut at);
                let steps = wheel_steps(&mut self.input.borrow_mut().wheel, i32::from((w >> 16) as i16));
                for _ in 0..steps.abs() {
                    self.mouse(What::Wheel(steps > 0), Point { x: at.x, y: at.y });
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if w != usize::from(VK_PROCESSKEY) => {
                let taken = self.act(|pane| pane.key(w as u32, held(), now()));
                self.input.borrow_mut().skips_letter = taken;
                if !taken {
                    return None;
                }
            }
            WM_KEYUP => {
                self.act(|pane| pane.key_up(w as u32));
            }
            WM_KILLFOCUS => {
                self.act(|pane| pane.key_up(u32::from(VK_SPACE)));
                return None;
            }
            WM_CHAR => {
                let letter = {
                    let mut input = self.input.borrow_mut();
                    if input.skips_letter { None } else { letter(&mut input.half, w as u16) }
                };
                if let Some(letter) = letter {
                    self.act(|pane| pane.text(letter.encode_utf8(&mut [0; 4])));
                }
            }
            WM_SYSCHAR if self.input.borrow().skips_letter => {}
            // Alt alone would wait for a letter of a menu that is not there.
            WM_SYSCOMMAND if w & 0xFFF0 == SC_KEYMENU as usize && l == 0 => {}
            WM_IME_SETCONTEXT => {
                // What is typed is drawn here, and only the letters that can be chosen by Windows.
                return Some(DefWindowProcW(window, message, w, l & !(ISC_SHOWUICOMPOSITIONWINDOW as isize)));
            }
            WM_IME_STARTCOMPOSITION => self.place_letters(),
            WM_IME_COMPOSITION => self.composed(l as u32),
            WM_IME_ENDCOMPOSITION => {
                self.act(|pane| pane.compose("", 0));
            }
            WM_TIMER if w == TICK => {
                self.stop_timer();
                self.act(|pane| pane.tick(now()));
            }
            WM_DROPFILES => {
                let files = clipboard_read::files_of(w as _);
                DragFinish(w as _);
                let dropped = self.dropped.borrow().clone();
                // What it asks has to be answered first.
                if let (Some(dropped), Some(me)) = (dropped.filter(|_| IsWindowEnabled(window) != 0), self.handle()) {
                    dropped(&me, files);
                }
            }
            // The taskbar can close it while it asks something, which has to be answered first.
            WM_CLOSE if IsWindowEnabled(window) == 0 => {
                SetForegroundWindow(GetLastActivePopup(window));
            }
            WM_CLOSE => {
                self.act(|pane| pane.close());
            }
            _ => return None,
        }
        Some(0)
    }
}

/// The window owns it until it is gone. Its class needs `on_message`.
pub unsafe fn attach(window: HWND, receiver: Rc<dyn Receiver>) {
    SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(Box::new(receiver)) as isize);
}

pub unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let data = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Rc<dyn Receiver>;
    if data.is_null() {
        return DefWindowProcW(window, message, w, l);
    }
    if message == WM_NCDESTROY {
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let receiver = *Box::from_raw(data);
        let result = DefWindowProcW(window, message, w, l);
        receiver.message(GONE, 0, 0);
        return result;
    }
    // The window can be closed by what it is told, and this has to live until then.
    let receiver = (*data).clone();
    receiver.message(message, w, l).unwrap_or_else(|| DefWindowProcW(window, message, w, l))
}

/// The last message of a window, which is told after Windows is done with it.
pub const GONE: u32 = WM_NCDESTROY;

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

    #[test]
    fn a_fine_wheel_adds_up() {
        let mut rest = 0;
        assert_eq!([50, 50, 50, 240, -30, -90].map(|turned| wheel_steps(&mut rest, turned)), [0, 0, 1, 2, 0, -1]);
    }

    #[test]
    fn letters_can_have_two_halves() {
        let mut half = None;
        let mut all = |text: &str| text.encode_utf16().filter_map(|unit| letter(&mut half, unit)).collect::<String>();
        assert_eq!(all("a\u{e4}\u{1F600}\r\u{8}b"), "a\u{e4}\u{1F600}b");
        assert_eq!(letter(&mut None, 0xDC00), None);
    }

    #[test]
    fn a_window_opens_in_the_middle_but_on_the_monitor() {
        let area = Rect::new(0, 0, 1000, 800);
        assert_eq!(placed((400, 200), area, area), Rect::new(300, 300, 400, 200));
        assert_eq!(placed((400, 200), Rect::new(900, 700, 300, 300), area), Rect::new(600, 600, 400, 200));
        assert_eq!(placed((4000, 200), area, area), Rect::new(0, 300, 1000, 200));
    }

    #[test]
    fn the_cursor_for_turning_is_black_with_a_white_edge() {
        let pixels = turn_pixels(32);
        // The lines are thin, so few pixels are only black.
        let solid = |light: std::ops::Range<u32>| pixels.iter().filter(|pixel| **pixel >> 24 > 200 && light.contains(&(**pixel & 0xFF))).count();
        assert!(solid(0..80) > 5 && solid(200..256) > 20 && pixels[0] >> 24 == 0, "{} {}", solid(0..80), solid(200..256));
    }
}
