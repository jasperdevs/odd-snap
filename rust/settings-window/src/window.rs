//! The window itself, its menu and its pages. There is one at a time, on the thread that opened it.

use crate::bindings::*;
use crate::cards;
use crate::drag::{self, Drag};
use crate::lists::Moving;
use crate::{filter, logos, wave, wheel};
use crate::page::{self, name, At, Writer};
use crate::xaml::{boxed, came_later, count_every_click, find, focus, forget_later, load, on_click, reported, routed, set_text, show, to_middle, Room};
use crate::dialogs::choose_folder;
use crate::history::{self, Gallery, Mail};
use crate::look::{self, Look};
use crate::motion::{self, Held};
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::preview_buttons::Button;
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, picture_of, search, words, App, Choice, Control as Setting, Here, Hit, Kind, Page, Picture, Row, Saving, Value, Values, NOTHING_FOUND};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::mem::ManuallyDrop;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_collections::IVectorView;
use windows_core::{interface, Error, IInspectable, IUnknown, IUnknown_Vtbl, Interface, Result, HRESULT, HSTRING};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Controls::{SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWICON};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_ESCAPE, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The sizes of the C# window. In a window narrower than this the menu opens over the page.
const NARROW: i32 = 760;
const WIDTH: i32 = 800;
const SMALLEST: (i32, i32) = (500, 440);
const HEIGHTS: (f64, f64) = (480.0, 634.0);

/// Text is saved a moment after someone wrote it.
const TEXT: usize = 0x61;
const TEXT_RESTS_MS: u32 = 450;
/// A slider is saved, and heard, when it rests.
const SLIDER: usize = 0x66;
const SLIDER_RESTS_MS: u32 = 250;
/// How long the frame around what was found stays.
const MARK: usize = 0x62;
const MARK_MS: u32 = 1200;

/// All pages together take more memory than the rest of OddSnap. So one is only made when the pointer comes to it in the
/// menu, or when it is the next one for the arrow keys. It is there by the time it is clicked.
const AHEAD: usize = 0x65;
const AHEAD_MS: u32 = 1;
/// While the app still looks for devices.
const NOT_READY_MS: u32 = 15;
/// Nothing is closer to the edge of the monitor than this, unless the user puts it there.
const EDGE: f64 = 12.0;

/// `windows.ui.xaml.hosting.desktopwindowxamlsource.h`. It is in no metadata.
#[interface("e3dcd8c7-3057-4692-99c3-7b7720afda31")]
pub unsafe trait Hosted: IUnknown {
    pub fn attach(&self, parent: HWND) -> HRESULT;
    pub fn window(&self, window: *mut HWND) -> HRESULT;
    pub fn takes(&self, message: *const MSG, taken: *mut i32) -> HRESULT;
}

pub struct Start {
    pub app: Rc<dyn App>,
    /// Not borrowed while the app is called.
    pub values: Rc<RefCell<Values>>,
    /// The title of a page in English. `None` is the first.
    pub page: Option<&'static str>,
    pub version: String,
    /// `None` follows Windows.
    pub dark: Option<bool>,
}

/// A shortcut that is being pressed: whose it is, and the button that shows it.
pub struct Hearing {
    pub tool: &'static str,
    pub button: ContentControl,
}

pub struct Window {
    pub start: Start,
    pub handle: HWND,
    /// The window of Windows with the controls in it.
    inside: HWND,
    source: DesktopWindowXamlSource,
    hosted: Hosted,
    pub root: RefCell<FrameworkElement>,
    room: Room,
    pub built: RefCell<HashMap<usize, FrameworkElement>>,
    /// The groups of a page that nobody has seen yet, so they are not made: most of Uploads is for services that are not chosen.
    waiting: RefCell<HashSet<(usize, usize)>>,
    /// Choices that only the app knows, as they were when their page was made.
    more: RefCell<HashMap<(usize, At), Vec<Choice>>>,
    /// What is in every list now, by its page and its name.
    pub lists: RefCell<HashMap<(usize, String), String>>,
    pub page: Cell<usize>,
    language: Cell<&'static str>,
    look: Cell<Look>,
    is_still: Cell<bool>,
    /// What Windows moves in the controls, while it should not.
    pub held: Held,
    /// The page that is probably opened next.
    ahead: Cell<Option<usize>>,
    /// Controls change because of us and not because of the user.
    filling: Cell<bool>,
    /// The slider that moved and is not saved yet.
    slid: Cell<Option<(usize, At, &'static Setting)>>,
    /// What is on the page that is open. What is hidden has nothing in it, and that is not a value.
    filled: RefCell<HashSet<At>>,
    pub hearing: RefCell<Option<Hearing>>,
    /// The button of a preview that gets another place.
    pub picked: Cell<Option<Button>>,
    pub moving: Cell<Option<Moving>>,
    /// The tool in whose row the pointer is.
    pub pointed: Cell<Option<&'static str>>,
    /// What is under the search field: the line that shows it, its page and where it is there.
    found: RefCell<Vec<(IInspectable, usize, Hit)>>,
    /// The arrow keys went into them.
    in_results: Cell<bool>,
    /// The captures, once someone looked at them.
    pub history: RefCell<Option<Rc<Gallery>>>,
    pub mail: Mail,
    pub drag: RefCell<Option<Drag>>,
    /// The bars that are drawn now.
    pub wave: RefCell<String>,
    /// The size for everything of OddSnap, as the window has it now.
    scale: Cell<f64>,
    /// The frame around what was found, and what it is in.
    mark: RefCell<Option<(Panel, UIElement)>>,
}

thread_local! {
    static OPEN: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
    /// The controls work as long as this is there. It stays, so the next time opens quicker. It is never dropped: Windows
    /// ends a program with an error when that happens while the thread goes away.
    static CONTROLS: RefCell<Option<ManuallyDrop<WindowsXamlManager>>> = const { RefCell::new(None) };
}

pub(crate) fn current() -> Option<Rc<Window>> {
    OPEN.with_borrow(Clone::clone)
}

/// For what the controls call: they never keep the window alive.
pub fn with(run: impl FnOnce(&Window) -> Result<()>) -> Result<()> {
    current().map_or(Ok(()), |window| run(&window))
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Shows the window, or the page in the window that is open already. An error means that Windows cannot show the
/// controls, for example because the manifest lacks the lines for it.
pub fn open(start: Start) -> Result<()> {
    if let Some(window) = current() {
        if let Some(page) = start.page {
            window.go_to_page(page)?;
        }
        // SAFETY: the window is open.
        unsafe {
            if IsIconic(window.handle) != 0 {
                ShowWindow(window.handle, SW_RESTORE);
            }
            SetForegroundWindow(window.handle);
        }
        return Ok(());
    }
    let look = Look::now(start.dark);
    // SAFETY: the texts live until the calls are done, and the class is only made once.
    let handle = unsafe {
        // It fails when the thread was started in another way, and then the next line says so.
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let class = wide("OddSnapSettings");
        let instance = GetModuleHandleW(null());
        let kind = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            // The first icon of the program.
            hIcon: LoadIconW(instance, std::ptr::dangling()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&kind);
        let title = wide(&start.app.texts().translate(words::SETTINGS));
        let (x, y) = pointed_at();
        let handle = CreateWindowExW(
            0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, 1, 1,
            null_mut(), null_mut(), instance, null(),
        );
        if handle.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        handle
    };
    hide_icon(handle);
    place(handle, scale_of(&start.values.borrow()));
    let page = start.page.and_then(|title| pages().iter().position(|p| p.title == title)).unwrap_or(0);
    let made = Window::new(start, handle, look).and_then(|window| {
        OPEN.set(Some(window.clone()));
        window.fill(page)
    });
    if let Err(error) = made {
        // SAFETY: it was just made.
        unsafe { DestroyWindow(handle) };
        return Err(Error::new(error.code(), format!("{}\n{}", error.message(), what_works())));
    }
    leave_out(handle);
    crate::appear::once_drawn(handle);
    // SAFETY: the window is open.
    unsafe {
        ShowWindow(handle, SW_SHOWNORMAL);
        SetForegroundWindow(handle);
    }
    Ok(())
}

/// The parser hides why a control cannot be made. Making them one by one says it.
fn what_works() -> String {
    let says = |name: &str, made: Result<()>| match made {
        Ok(()) => format!("{name} works"),
        Err(why) => format!("{name}: {} ({:#010X})", why.message(), why.code().0),
    };
    [
        says("AutoSuggestBox", AutoSuggestBox::new().map(drop)),
        says("its style", load::<AutoSuggestBox>("<AutoSuggestBox/>").map(drop)),
        says("TextBox", load::<TextBox>("<TextBox/>").map(drop)),
        says("ComboBox", load::<ComboBox>("<ComboBox/>").map(drop)),
    ]
    .join("; ")
}

pub fn close() {
    if let Some(window) = current() {
        // SAFETY: the window is open.
        unsafe { SendMessageW(window.handle, WM_CLOSE, 0, 0) };
    }
}

thread_local! {
    static KEEPS_OUT: Cell<bool> = const { Cell::new(false) };
}

/// Leaves these windows and the small ones out of pictures and recordings of the screen, those that come later too.
pub fn keep_out(keeps: bool) {
    KEEPS_OUT.set(keeps);
    current().iter().for_each(|window| leave_out(window.handle));
    crate::small::all().into_iter().for_each(leave_out);
}

/// Only the title is in the bar. The taskbar still shows the icon.
pub(crate) fn hide_icon(handle: HWND) {
    let no_icon = WTA_OPTIONS { dwFlags: WTNCA_NODRAWICON, dwMask: WTNCA_NODRAWICON };
    // SAFETY: the window is open, and the size is that of the options.
    unsafe { SetWindowThemeAttribute(handle, WTA_NONCLIENT, (&raw const no_icon).cast(), size_of::<WTA_OPTIONS>() as u32) };
}

pub(crate) fn leave_out(handle: HWND) {
    // SAFETY: the window belongs to this thread.
    unsafe { SetWindowDisplayAffinity(handle, if KEEPS_OUT.get() { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
}

/// The window, for dialogs of the app that belong to it.
pub fn handle() -> Option<isize> {
    current().map(|window| window.handle as isize)
}

/// Something is different that the window did not do itself: a setting, a fact, an install, or a text of the app.
pub fn refresh() {
    reported(with(Window::refresh));
}

/// The language and "Disable animations", for all windows here. The small ones know neither, and open without the settings
/// too, so the app says this at its start and when one of them changes.
pub fn follow(language: &str, is_still: bool) {
    use_language(language);
    motion::turn_off(is_still);
    reported(with(Window::hold_still));
    crate::small::hold_still_all();
}

fn use_language(language: &str) {
    match look::use_language(language) {
        Ok(true) => crate::small::build_all(),
        Ok(false) => {}
        Err(error) => reported(Err(error)),
    }
}

/// True when the message was for the controls. It is done then.
pub fn takes(message: &MSG) -> bool {
    let mut taken = 0;
    if let Some(window) = current() {
        if window.drag_takes(message) {
            return true;
        }
        // SAFETY: both live until the call is done.
        let _ = unsafe { window.hosted.takes(message, &mut taken) };
        // Tab only ever moves. As a character it would land in the search field, or make Windows beep.
        // SAFETY: only compares windows.
        let is_here = || unsafe { message.hwnd == window.handle || IsChild(window.handle, message.hwnd) != 0 };
        if message.message == WM_CHAR && message.wParam == 9 && is_here() {
            taken = 1;
        }
    }
    taken != 0
}

/// Where a new window begins, so that it gets the monitor with the pointer and its scaling.
pub(crate) fn pointed_at() -> (i32, i32) {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: only writes the place and what is known of its monitor, a structure that has its size.
    unsafe {
        GetCursorPos(&mut at);
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        // Not at the pointer itself: at an edge most of the window would be on the next one.
        GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY), &mut monitor);
        (monitor.rcWork.left, monitor.rcWork.top)
    }
}

/// The room that the monitor of this window has, without the taskbar.
pub(crate) fn free_area(handle: HWND) -> RECT {
    // SAFETY: the window is open, and the structure has its size.
    unsafe {
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(handle, MONITOR_DEFAULTTOPRIMARY), &mut monitor);
        monitor.rcWork
    }
}

/// The start and the size of a window in one direction, with some room to both edges of the monitor.
pub(crate) fn kept_inside(start: i32, size: i32, (from, to): (i32, i32), dots: f64) -> (i32, i32) {
    let edge = (EDGE * dots).round() as i32;
    let size = size.min(to - from - 2 * edge).max(1);
    (start.min(to - edge - size).max(from + edge), size)
}

/// How large the window is at first, and the least it can be. `free` is what the monitor has, and all are in its dots.
fn sizes(free: (i32, i32), dots: f64, scale: f64) -> [(i32, i32); 2] {
    let most = (f64::from(free.0) / dots - 2.0 * EDGE, f64::from(free.1) / dots - 2.0 * EDGE);
    let height = (f64::from(free.1) / dots * 0.75).clamp(HEIGHTS.0, HEIGHTS.1);
    let fits = |(width, height): (f64, f64)| ((width.min(most.0) * dots).round() as i32, (height.min(most.1) * dots).round() as i32);
    let least = (f64::from(SMALLEST.0).max(320.0 / scale), f64::from(SMALLEST.1).max(240.0 / scale));
    [fits((f64::from(WIDTH) * scale, height * scale)), fits((least.0 * scale, least.1 * scale))]
}

fn sizes_of(handle: HWND, scale: f64) -> [(i32, i32); 2] {
    let free = free_area(handle);
    // SAFETY: the window is open.
    let dots = f64::from(unsafe { GetDpiForWindow(handle) }) / 96.0;
    sizes((free.right - free.left, free.bottom - free.top), dots, scale)
}

fn scale_of(values: &Values) -> f64 {
    values.number("UiScale").clamp(0.8, 1.4)
}

/// In the middle of its monitor. Before there are controls in it: they would all be arranged again.
fn place(handle: HWND, scale: f64) {
    let (free, [(width, height), _]) = (free_area(handle), sizes_of(handle, scale));
    let at = (free.left + (free.right - free.left - width) / 2, free.top + (free.bottom - free.top - height) / 2);
    // SAFETY: the window is open.
    unsafe { SetWindowPos(handle, null_mut(), at.0, at.1, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
}

pub fn is_dark() -> bool {
    let (key, name) = (wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), wide("AppsUseLightTheme"));
    // Dark when Windows does not say.
    let (mut light, mut size) = (0u32, 4u32);
    // SAFETY: the value is a number of four bytes, and nothing longer is written.
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut light).cast(), &mut size)
    };
    light == 0
}

unsafe extern "system" fn on_message(handle: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let window = current().filter(|window| window.handle == handle);
    // SAFETY: Windows gives what belongs to each message, and the window is open.
    unsafe {
        match (message, window) {
            (WM_GETMINMAXINFO, Some(window)) => {
                let [_, (x, y)] = window.sizes();
                (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x, y };
            }
            (WM_DPICHANGED, Some(_)) => {
                let to = &*(l as *const RECT);
                let size = (to.right - to.left, to.bottom - to.top);
                SetWindowPos(handle, null_mut(), to.left, to.top, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            (WM_SIZE, Some(window)) => reported(window.fit()),
            (WM_SETFOCUS, Some(window)) => {
                SetFocus(window.inside);
            }
            // Until the controls are drawn.
            (WM_ERASEBKGND, Some(window)) => {
                let mut area = RECT::default();
                GetClientRect(handle, &mut area);
                let brush = CreateSolidBrush(window.look.get().back());
                FillRect(w as HDC, &area, brush);
                DeleteObject(brush);
                return 1;
            }
            (WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED, Some(window)) => {
                reported(look::fix_accent());
                reported(window.look_again().and_then(|()| window.hold_still()));
            }
            // Windows does not always tell that light and dark changed.
            (WM_ACTIVATE, Some(window)) if w & 0xFFFF != 0 => {
                reported(look::fix_accent());
                reported(window.look_again().and_then(|()| window.hold_still()));
            }
            // Another program came during a drag. Letting go there means nothing here.
            (WM_ACTIVATE, Some(window)) => {
                reported(window.drop_tool(false).and_then(|()| window.drop_button(false)));
                reported(look::close_list().and_then(|()| window.close_results()));
            }
            (history::MAIL, Some(window)) => {
                window.mail.open(&window);
                return 0;
            }
            (WM_TIMER, Some(window)) => {
                KillTimer(handle, w);
                reported(window.timer(w));
                return 0;
            }
            (WM_CLOSE, Some(window)) => {
                reported(window.keep_texts());
                DestroyWindow(handle);
                return 0;
            }
            (WM_DESTROY, Some(window)) => {
                OPEN.set(None);
                forget_later();
                window.start.app.opened(None);
                // The button only hears later that it lost the keyboard, and nobody is there then. All keys with Windows
                // would do nothing any more.
                if window.hearing.take().is_some() {
                    crate::keys::listens(false);
                }
                let _ = window.source.Close();
            }
            _ => {}
        }
        DefWindowProcW(handle, message, w, l)
    }
}

/// The controls can be used on this thread from now on.
pub fn start_controls() -> Result<()> {
    if CONTROLS.with_borrow(Option::is_none) {
        CONTROLS.set(Some(ManuallyDrop::new(WindowsXamlManager::InitializeForCurrentThread()?)));
        let styles: ResourceDictionary = XamlReader::Load(&HSTRING::from(look::resources()))?.cast()?;
        Application::Current()?.SetResources(&styles)?;
        look::use_styles()?;
        reported(look::fix_accent());
    }
    Ok(())
}

pub fn has_controls() -> bool {
    CONTROLS.with_borrow(Option::is_some)
}

/// Puts room for controls in a window: the window of Windows inside of it, and what belongs to that.
pub fn host(handle: HWND) -> Result<(HWND, DesktopWindowXamlSource, Hosted)> {
    start_controls()?;
    let source = DesktopWindowXamlSource::new()?;
    let hosted: Hosted = source.cast()?;
    let mut inside = null_mut();
    // SAFETY: the window is open, and `inside` lives until the call is done.
    unsafe {
        hosted.attach(handle).ok()?;
        hosted.window(&mut inside).ok()?;
    }
    thread_local! {
        static GIVES_BACK: Cell<bool> = const { Cell::new(false) };
    }
    // After the last control comes the first one again. When there is none that can have the keyboard, such as while a question
    // closes, Windows asks again at once, before this is done. Without an end to that the stack is full and OddSnap is gone.
    source.TakeFocusRequested(&TypedEventHandler::new(
        |source: windows_core::Ref<DesktopWindowXamlSource>, asked: windows_core::Ref<DesktopWindowXamlSourceTakeFocusRequestedEventArgs>| {
            if GIVES_BACK.replace(true) {
                return Ok(());
            }
            let given = source.ok().and_then(|source| source.NavigateFocus(&asked.ok()?.Request()?));
            GIVES_BACK.set(false);
            given.map(|_| ())
        },
    ))?;
    Ok((inside, source, hosted))
}

/// Dark or light, also for the bar at the top.
pub fn colour(handle: HWND, root: &FrameworkElement, look: Look) -> Result<()> {
    root.SetRequestedTheme(if look.is_dark { ElementTheme::Dark } else { ElementTheme::Light })?;
    let set = |what: i32, value: u32| {
        // SAFETY: every value here is four bytes. Windows 10 knows no colours and says no.
        unsafe { DwmSetWindowAttribute(handle, what as u32, (&raw const value).cast(), 4) };
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(look.is_dark));
    set(DWMWA_CAPTION_COLOR, look.bar());
    // SAFETY: the window is open.
    unsafe { InvalidateRect(handle, null(), 1) };
    Ok(())
}

impl Window {
    fn new(start: Start, handle: HWND, look: Look) -> Result<Rc<Self>> {
        let (inside, source, hosted) = host(handle)?;
        let window = Self {
            root: RefCell::new(load("<Grid/>")?),
            room: Room::new()?,
            start,
            handle,
            inside,
            source,
            hosted,
            built: RefCell::default(),
            waiting: RefCell::default(),
            more: RefCell::default(),
            lists: RefCell::default(),
            page: Cell::new(0),
            language: Cell::new(""),
            look: Cell::new(look),
            is_still: Cell::new(false),
            held: Held::default(),
            ahead: Cell::new(None),
            filling: Cell::new(false),
            slid: Cell::new(None),
            filled: RefCell::default(),
            hearing: RefCell::new(None),
            picked: Cell::new(None),
            moving: Cell::new(None),
            pointed: Cell::new(None),
            found: RefCell::default(),
            in_results: Cell::new(false),
            history: RefCell::new(None),
            mail: Mail::new(handle),
            drag: RefCell::new(None),
            wave: RefCell::default(),
            scale: Cell::new(1.0),
            mark: RefCell::new(None),
        };
        window.scale.set(window.wanted_scale());
        Ok(Rc::new(window))
    }

    pub fn texts(&self) -> Rc<Texts> {
        self.start.app.texts()
    }

    pub fn values(&self) -> std::cell::Ref<'_, Values> {
        self.start.values.borrow()
    }

    pub fn is_dark(&self) -> bool {
        self.look.get().is_dark
    }

    /// Windows can have other colours now.
    fn look_again(&self) -> Result<()> {
        let (old, new) = (self.look.get(), Look::now(self.start.dark));
        if old == new {
            return Ok(());
        }
        self.look.set(new);
        if old.is_dark == new.is_dark {
            return colour(self.handle, &self.root.borrow(), new);
        }
        // Some logos are other pictures now.
        self.keep_texts()?;
        self.fill(self.page.get())
    }

    /// Whether things move can have changed, here or for all of Windows.
    fn hold_still(&self) -> Result<()> {
        let is_still = motion::is_off();
        if self.is_still.replace(is_still) == is_still {
            return Ok(());
        }
        if !is_still {
            return self.held.let_go();
        }
        self.held.hold(&*self.root.borrow())?;
        let shown = self.page.get();
        let others: Vec<_> = self.built.borrow().iter().filter(|(p, _)| **p != shown).map(|(_, page)| page.clone()).collect();
        others.iter().try_for_each(|page| self.held.hold(page))
    }

    fn wanted_scale(&self) -> f64 {
        scale_of(&self.values())
    }

    pub fn set_timer(&self, id: usize, milliseconds: u32) {
        // SAFETY: the window is open, and it hears of it in `on_message`.
        unsafe { SetTimer(self.handle, id, milliseconds, None) };
    }

    fn timer(&self, id: usize) -> Result<()> {
        match id {
            TEXT => self.keep_written(false),
            SLIDER => self.keep_slider(),
            MARK => self.remove_mark(),
            wave::FRAME => self.draw_wave(),
            AHEAD => self.make_ahead(),
            drag::FRAME => self.drag_timer(),
            id => self.history_timer(id),
        }
    }

    fn sizes(&self) -> [(i32, i32); 2] {
        sizes_of(self.handle, self.scale.get())
    }

    fn soon(&self, p: usize) {
        if p < pages().len() && !self.built.borrow().contains_key(&p) {
            self.ahead.set(Some(p));
            self.set_timer(AHEAD, AHEAD_MS);
        }
    }

    /// The clock of Windows only comes when nothing else waits, so the menu shows first that the pointer is there.
    fn make_ahead(&self) -> Result<()> {
        let Some(p) = self.ahead.get().filter(|p| !self.built.borrow().contains_key(p)) else { return Ok(()) };
        if self.drag.borrow().is_some() || !self.start.app.is_ready() {
            self.set_timer(AHEAD, NOT_READY_MS);
            return Ok(());
        }
        self.ahead.set(None);
        let page = self.build(p)?;
        self.filling.set(true);
        let done = self.fill_page(p, &page);
        self.filling.set(false);
        done?;
        let room: FrameworkElement = find(&self.root.borrow(), "page")?;
        page.Measure(Size { Width: room.ActualWidth()? as f32, Height: room.ActualHeight()? as f32 })
    }

    /// The window gets as much larger as everything in it, around the same middle.
    fn rescale(&self) {
        let (old, new) = (self.scale.get(), self.wanted_scale());
        if old == new {
            return;
        }
        self.scale.set(new);
        let (free, [_, least], mut now) = (free_area(self.handle), self.sizes(), RECT::default());
        // SAFETY: the window is open.
        let dots = f64::from(unsafe { GetDpiForWindow(self.handle) }) / 96.0;
        // SAFETY: the window is open.
        unsafe {
            if IsZoomed(self.handle) != 0 || IsIconic(self.handle) != 0 {
                return;
            }
            GetWindowRect(self.handle, &mut now);
            let other = |start: i32, end: i32, least: i32, room: (i32, i32)| {
                let size = ((f64::from(end - start) * new / old).round() as i32).max(least);
                kept_inside((start + end - size) / 2, size, room, dots)
            };
            let (left, width) = other(now.left, now.right, least.0, (free.left, free.right));
            let (top, height) = other(now.top, now.bottom, least.1, (free.top, free.bottom));
            SetWindowPos(self.handle, null_mut(), left, top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Everything around the pages, in the language that is set.
    fn fill(&self, page: usize) -> Result<()> {
        let texts = self.texts();
        self.language.set(texts.language.code);
        use_language(texts.language.code);
        motion::turn_off(self.values().is_on("DisableAnimations"));
        self.is_still.set(motion::is_off());
        let root: FrameworkElement = load(&shell(&texts))?;
        root.SetFlowDirection(if texts.language.right_to_left { FlowDirection::RightToLeft } else { FlowDirection::LeftToRight })?;
        self.built.borrow_mut().clear();
        self.waiting.borrow_mut().clear();
        forget_later();
        self.lists.borrow_mut().clear();
        self.history.replace(None);
        self.held.forget();
        self.held.hold(&root)?;
        self.root.replace(root.clone());
        self.room.hold(&root)?;
        self.source.SetContent(&self.room.canvas)?;
        // SAFETY: the window is open.
        unsafe { SetWindowTextW(self.handle, wide(&texts.translate(words::SETTINGS)).as_ptr()) };

        set_text(&find(&root, "version")?, &self.start.version)?;
        let menu: Selector = find(&root, "menu")?;
        menu.SelectionChanged(&SelectionChangedEventHandler::new(|sender, _| {
            let chosen = sender.ok()?.cast::<Selector>()?.SelectedIndex()?;
            reported(with(|window| window.show_page(usize::try_from(chosen).unwrap_or(0))));
            Ok(())
        }))?;
        for p in 0..pages().len() {
            find::<UIElement>(&root, &format!("m{p}"))?.PointerEntered(&PointerEventHandler::new(move |_, _| {
                with(|window| {
                    window.soon(p);
                    Ok(())
                })
            }))?;
        }
        on_click(&find(&root, "open")?, |_| {
            with(|window| {
                let root = window.root.borrow().clone();
                find::<SplitView>(&root, "split")?.SetIsPaneOpen(true)?;
                // Windows would take the one that had the keyboard last, which can be another page.
                root.UpdateLayout()?;
                let menu: Selector = find(&root, "menu")?;
                match menu.ContainerFromIndex(menu.SelectedIndex()?).and_then(|row| row.cast::<Control>()) {
                    Ok(row) => focus(&row),
                    Err(_) => focus(&menu.cast()?),
                }
            })
        })?;
        on_click(&find(&root, "find")?, |_| {
            with(|window| {
                let root = window.root.borrow().clone();
                find::<SplitView>(&root, "split")?.SetIsPaneOpen(true)?;
                focus(&find(&root, "search")?)
            })
        })?;
        let search: AutoSuggestBox = find(&root, "search")?;
        search.PreviewKeyDown(&KeyEventHandler::new(|_, key: windows_core::Ref<KeyRoutedEventArgs>| {
            let key = key.ok()?;
            let key_code = key.Key()?.0 as u16;
            if key_code == VK_ESCAPE {
                key.SetHandled(true)?;
                reported(with(Self::leave_search));
            } else {
                reported(with(|window| {
                    window.in_results.set(matches!(key_code, VK_UP | VK_DOWN) && !window.found.borrow().is_empty());
                    Ok(())
                }));
            }
            Ok(())
        }))?;
        search.TextChanged(&TypedEventHandler::new(
            |_, change: windows_core::Ref<AutoSuggestBoxTextChangedEventArgs>| {
                if change.ok()?.Reason()? == AutoSuggestionBoxTextChangeReason::UserInput {
                    reported(with(Self::look_for));
                }
                Ok(())
            },
        ))?;
        search.QuerySubmitted(&TypedEventHandler::new(
            |_, query: windows_core::Ref<AutoSuggestBoxQuerySubmittedEventArgs>| {
                let chosen = query.ok()?.ChosenSuggestion().ok();
                reported(with(|window| window.go_to_found(chosen)));
                Ok(())
            },
        ))?;
        colour(self.handle, &self.root.borrow(), self.look.get())?;
        menu.SetSelectedIndex(page as i32)?;
        self.fit()
    }

    /// The controls fill the window, in the size that the user chose for everything of OddSnap.
    fn fit(&self) -> Result<()> {
        let mut area = RECT::default();
        // SAFETY: both windows are open.
        let dots = unsafe {
            GetClientRect(self.handle, &mut area);
            SetWindowPos(self.inside, null_mut(), 0, 0, area.right, area.bottom, SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE);
            GetDpiForWindow(self.handle)
        };
        let scale = self.scale.get();
        let root = self.root.borrow().clone();
        let size = |dotted: i32| f64::from(dotted) * 96.0 / f64::from(dots);
        self.room.fit(size(area.right), size(area.bottom), scale)?;

        let narrow = size(area.right) / scale < f64::from(NARROW);
        let split: SplitView = find(&root, "split")?;
        let mode = if narrow { SplitViewDisplayMode::Overlay } else { SplitViewDisplayMode::Inline };
        if split.DisplayMode()? != mode {
            split.SetDisplayMode(mode)?;
            split.SetIsPaneOpen(!narrow)?;
            show(&find::<UIElement>(&root, "back")?, narrow)?;
            show(&find::<UIElement>(&root, "open")?, narrow)?;
            show(&find::<UIElement>(&root, "find")?, narrow)?;
        }
        Ok(())
    }

    pub fn go_to_page(&self, title: &str) -> Result<()> {
        let index = pages().iter().position(|page| page.title == title).unwrap_or(0);
        let root = self.root.borrow().clone();
        find::<Selector>(&root, "menu")?.SetSelectedIndex(index as i32)?;
        let page = self.built.borrow().get(&index).cloned();
        if let Some(viewer) = page.and_then(|page| page.cast::<ScrollViewer>().ok()) {
            viewer.ScrollToVerticalOffset(0.0)?;
        }
        Ok(())
    }

    fn show_page(&self, p: usize) -> Result<()> {
        self.drop_button(false)?;
        self.drop_tool(false)?;
        self.keep_texts()?;
        self.say_problem("")?;
        self.picked.set(None);
        let old = self.page.replace(p);
        self.start.app.opened(Some(pages()[p].title));
        let root = self.root.borrow().clone();
        let built = self.built.borrow().get(&p).cloned();
        let page = match built {
            Some(page) => page,
            None => self.build(p)?,
        };
        let host: Panel = find(&root, "page")?;
        host.Children()?.Clear()?;
        host.Children()?.Append(&page)?;
        set_text(&find(&root, "title")?, &self.texts().translate(pages()[p].title))?;
        let split: SplitView = find(&root, "split")?;
        if split.DisplayMode()? == SplitViewDisplayMode::Overlay {
            split.SetIsPaneOpen(false)?;
        }
        self.refresh()?;
        self.history_shown(p)?;
        // SAFETY: the window is open.
        if old != p && unsafe { IsWindowVisible(self.handle) } != 0 {
            self.move_to(&page, old, p)?;
            let menu: ItemsControl = find(&root, "menu")?;
            let focus = menu.ContainerFromIndex(p as i32).and_then(|item| item.cast::<Control>()?.FocusState());
            let has_keys = focus.is_ok_and(|focus| focus == FocusState::Keyboard);
            if has_keys {
                self.soon(if p > old { p + 1 } else { p.wrapping_sub(1) });
            }
        }
        Ok(())
    }

    /// The page comes from where it is in the menu, and the bar in the menu goes there too.
    fn move_to(&self, page: &FrameworkElement, old: usize, new: usize) -> Result<()> {
        motion::slide(page, if new > old { motion::From::Below } else { motion::From::Above })?;
        let menu: ItemsControl = find(&self.root.borrow(), "menu")?;
        // An item that is not there yet has no place to go from.
        let (Ok(old), Ok(new)) = (menu.ContainerFromIndex(old as i32), menu.ContainerFromIndex(new as i32)) else { return Ok(()) };
        motion::move_bar(&old, &new, 'Y')
    }

    fn build(&self, p: usize) -> Result<FrameworkElement> {
        let (texts, app) = (self.texts(), &self.start.app);
        let writer = Writer { texts: &texts, more: &|more| app.more(more) };
        let is_history = history::is_there(p);
        let here = app.here();
        // What can be opened is closed at first.
        let is_seen = |g: usize| pages()[p].groups[g].fold.is_none() && pages()[p].groups[g].shown.holds(&self.values(), &here);
        let waiting: HashSet<_> = (0..pages()[p].groups.len()).filter(|g| !is_seen(*g)).collect();
        let mut text = writer.page(&pages()[p], &|g| !waiting.contains(&g));
        if is_history {
            text = cards::frame(&text, &texts);
        }
        let page: FrameworkElement = load(&text)?;
        reported(wheel::listen(&page));
        self.listen_to(&page, p, &|g| !waiting.contains(&g));
        reported(self.held.hold(&page));
        self.waiting.borrow_mut().retain(|(of, _)| *of != p);
        self.waiting.borrow_mut().extend(waiting.into_iter().map(|g| (p, g)));
        for (g, group) in pages()[p].groups.iter().enumerate() {
            let starts_fold = group.fold.is_some() && (g == 0 || pages()[p].groups[g - 1].fold != group.fold);
            if starts_fold {
                on_click(&find(&page, &format!("f{g}"))?, move |_| {
                    let page = current().and_then(|window| window.built.borrow().get(&p).cloned());
                    page.map_or(Ok(()), |page| unfold(&page, g, None))?;
                    with(Self::refresh)
                })?;
            }
        }
        self.built.borrow_mut().insert(p, page.clone());
        if is_history {
            self.start_history(&page)?;
        }
        Ok(page)
    }

    /// Makes a group that is seen for the first time.
    fn build_part(&self, page: &FrameworkElement, p: usize, g: usize) -> Result<()> {
        let (texts, app) = (self.texts(), &self.start.app);
        let writer = Writer { texts: &texts, more: &|more| app.more(more) };
        let part: FrameworkElement = load(&writer.part(&pages()[p], g))?;
        add_part(page, g, part.clone())?;
        self.listen_to(page, p, &|other| other == g);
        self.held.hold(&part)
    }

    /// The controls of these groups, and their logos.
    fn listen_to(&self, page: &FrameworkElement, p: usize, is_in: &dyn Fn(usize) -> bool) {
        let app = &self.start.app;
        for (at, row, control) in controls(&pages()[p]).filter(|(at, ..)| is_in(at.0)) {
            if let Kind::Choice { more: Some(more), .. } = control.kind {
                self.more.borrow_mut().insert((p, at), app.more(more));
            }
            // A control that is missing must not take the page with it.
            reported(self.listen(page, p, at, control));
            if let Some(address) = page::web_of(row) {
                let link = find(page, &format!("w{}_{}", at.0, at.1));
                reported(link.and_then(|link| {
                    on_click(&link, move |_| {
                        with(|window| {
                            window.start.app.open_web(address);
                            Ok(())
                        })
                    })
                }));
            }
        }
        reported(fill_logos(page, &pages()[p], is_in, self.is_dark()));
    }

    /// Tells us when the user changes or presses it.
    fn listen(&self, page: &FrameworkElement, p: usize, at: At, control: &'static Setting) -> Result<()> {
        let name = name(at);
        let changed = move || with(|window| window.changed(p, at, control));
        match &control.kind {
            Kind::Switch => {
                let switch = find::<ToggleSwitch>(page, &name)?;
                count_every_click(&switch)?;
                switch.Toggled(&routed(move |_| {
                    with(|window| match window.built.borrow().get(&p) {
                        Some(page) => window.say_switch(page, at),
                        None => Ok(()),
                    })?;
                    changed()
                }))?;
            }
            Kind::Choice { filter: true, .. } => {
                filter::listen(
                    page,
                    name,
                    move || {
                        let window = current()?;
                        let page = window.built.borrow().get(&p).cloned()?;
                        Some((page, window.labels(p, at, control)))
                    },
                    move |place| with(|window| window.choose(p, at, control, place)),
                )?;
            }
            Kind::Choice { .. } => {
                look::stay_flat(&find(page, &name)?)?;
                find::<Selector>(page, &name)?.SelectionChanged(&SelectionChangedEventHandler::new(move |_, _| {
                    reported(changed());
                    Ok(())
                }))?;
            }
            Kind::Slider { .. } => {
                find::<RangeBase>(page, &name)?.ValueChanged(&RangeBaseValueChangedEventHandler::new(move |_, _| {
                    reported(with(|window| window.moved_slider(p, at, control)));
                    Ok(())
                }))?;
            }
            Kind::Number { .. } | Kind::Text { .. } | Kind::Secret => {
                find::<UIElement>(page, &name)?.LostFocus(&routed(move |_| changed()))?;
                if let Kind::Text { tags, .. } = &control.kind {
                    if !tags.is_empty() {
                        self.listen_to_tags(page, p, at, control, tags)?;
                    }
                    find::<TextBox>(page, &name)?.TextChanged(&TextChangedEventHandler::new(move |_, _| {
                        reported(with(|window| window.written(p, &crate::page::name(at))));
                        Ok(())
                    }))?;
                } else if matches!(control.kind, Kind::Secret) {
                    find::<PasswordBox>(page, &name)?.PasswordChanged(&routed(move |_| with(|window| window.written(p, &crate::page::name(at)))))?;
                }
            }
            Kind::Shortcut => {
                if let oddsnap_pages::Setting::Shortcut(tool) = control.setting {
                    self.listen_for_shortcut(&find(page, &name)?, tool)?;
                    on_click(&find(page, &format!("{name}clear"))?, move |_| with(|window| window.clear_shortcut(tool)))?;
                }
            }
            Kind::Button { .. } | Kind::Folder(_) | Kind::Link(_) => {
                on_click(&find(page, &name)?, move |_| with(|window| window.pressed(control)))?;
            }
            Kind::List(_) | Kind::Colour => {}
        }
        Ok(())
    }

    /// Someone writes. Not when the window filled the box itself.
    fn written(&self, p: usize, name: &str) -> Result<()> {
        if let Some(page) = self.built.borrow().get(&p).cloned() {
            self.show_example(&page, name)?;
        }
        if !self.filling.get() {
            self.set_timer(TEXT, TEXT_RESTS_MS);
        }
        Ok(())
    }

    /// The choices of a long list, each with its code.
    fn labels(&self, p: usize, at: At, control: &Setting) -> filter::Choices {
        let Kind::Choice { choices, .. } = &control.kind else { return Vec::new() };
        let (more, texts) = (self.more.borrow(), self.texts());
        let all = self.choices(&more, p, at, choices).into_iter();
        all.map(|choice| (page::label_of(choice, &texts), choice.value.as_str().unwrap_or("").to_owned())).collect()
    }

    fn choose(&self, p: usize, at: At, control: &Setting, place: usize) -> Result<()> {
        let Kind::Choice { choices, .. } = &control.kind else { return Ok(()) };
        let value = self.choices(&self.more.borrow(), p, at, choices).get(place).map(|choice| choice.value.clone());
        value.map_or(Ok(()), |value| self.change_of(title(p, at), |values| values.write(control.setting, value)))
    }

    fn pressed(&self, control: &'static Setting) -> Result<()> {
        let app = &self.start.app;
        match &control.kind {
            Kind::Link(address) => app.open_web(address),
            Kind::Folder(_) => {
                let old = self.values().read(control.setting);
                if let Some(folder) = choose_folder(self.handle as isize, old.as_str().unwrap_or(""))? {
                    self.change(|values| values.write(control.setting, json!(folder)))?;
                }
            }
            Kind::Button { action, later, questions, .. } => {
                let state = app.button(action);
                let asks = if state.label == later.len() { &questions[..] } else { &[] };
                let asks = asks.iter().map(|q| oddsnap_pages::ask(q, &self.texts(), &[&state.about])).collect();
                self.ask(asks, true, move |window| {
                    let mut done = false;
                    window.change(|values| {
                        done = values.act(action);
                        done
                    })?;
                    if !done {
                        window.start.app.act(action);
                    }
                    window.refresh()
                })?;
            }
            _ => {}
        }
        Ok(())
    }

    fn choices<'a>(&self, more: &'a HashMap<(usize, At), Vec<Choice>>, p: usize, at: At, own: &'a [Choice]) -> Vec<&'a Choice> {
        own.iter().chain(more.get(&(p, at)).into_iter().flatten()).collect()
    }

    /// Writes what the control shows. Nothing when that is what is set already.
    /// The number follows at once.
    fn moved_slider(&self, p: usize, at: At, control: &'static Setting) -> Result<()> {
        if self.filling.get() {
            return Ok(());
        }
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        if let (Kind::Slider { unit, .. }, Some(number)) = (&control.kind, self.value_in(p, &page, at, control)?) {
            set_text(&find(&page, &format!("{}text", name(at)))?, &format!("{number}{unit}"))?;
        }
        self.slid.set(Some((p, at, control)));
        self.set_timer(SLIDER, SLIDER_RESTS_MS);
        Ok(())
    }

    fn keep_slider(&self) -> Result<()> {
        self.slid.take().map_or(Ok(()), |(p, at, control)| self.changed(p, at, control))
    }

    pub fn changed(&self, p: usize, at: At, control: &Setting) -> Result<()> {
        let before = self.values().read(control.setting);
        self.keep(p, &[(at, control)])?;
        let next = self.values().next_after(control.setting).filter(|_| self.values().read(control.setting) != before);
        let next = next.and_then(|next| controls(&pages()[p]).find(|(.., other)| other.setting == next));
        let Some((at, ..)) = next else { return Ok(()) };
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        self.root.borrow().UpdateLayout()?;
        focus(&find(&page, &name(at))?)
    }

    /// Reads all of them before it saves one: after that, every control shows what is saved.
    fn keep(&self, p: usize, controls: &[(At, &Setting)]) -> Result<()> {
        if self.filling.get() {
            return Ok(());
        }
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        let (mut new, mut changed) = (Vec::new(), None);
        for (at, control) in controls {
            let Some(value) = self.value_in(p, &page, *at, control)? else { return self.refresh() };
            if self.shown(control) != Some(value.clone()) {
                new.push((control.setting, value));
                changed.get_or_insert(title(p, *at));
            }
        }
        if new.is_empty() {
            // What was typed can be no value, and then the old one comes back.
            return self.refresh();
        }
        let app = self.start.app.clone();
        let (what, mut is_kept) = (changed.unwrap_or(words::SETTINGS), true);
        self.change_of(what, |values| {
            // One that cannot be saved does not stop the others.
            new.into_iter().fold(false, |any, (setting, value)| {
                any | match setting {
                    oddsnap_pages::Setting::Key(key) if setting.is_secret() => {
                        let is_new = values.set_secret(key, value.as_str().unwrap_or(""), app.secrets());
                        is_kept &= is_new;
                        is_new
                    }
                    setting => values.write(setting, value),
                }
            })
        })?;
        if is_kept { Ok(()) } else { self.not_saved(what) }
    }

    /// What the control says now. `None` when that is no value, like letters in a number.
    fn value_in(&self, p: usize, page: &FrameworkElement, at: At, control: &Setting) -> Result<Option<Value>> {
        let name = name(at);
        Ok(match &control.kind {
            Kind::Switch => Some(json!(find::<ToggleSwitch>(page, &name)?.IsOn()?)),
            Kind::Slider { .. } => Some(json!(find::<RangeBase>(page, &name)?.Value()?.round() as i64)),
            Kind::Choice { choices, .. } => {
                let index = find::<Selector>(page, &name)?.SelectedIndex()?;
                self.choices(&self.more.borrow(), p, at, choices).get(index as usize).map(|choice| choice.value.clone())
            }
            Kind::Number { min, max } => {
                let number = find::<TextBox>(page, &name)?.Text()?.to_string().trim().parse::<i64>();
                // Letters in a number: it stays what it was.
                Some(number.map_or_else(|_| self.shown(control).unwrap_or_default(), |number| json!(number.clamp(*min, *max))))
            }
            Kind::Secret => Some(json!(find::<PasswordBox>(page, &name)?.Password()?.to_string())),
            // Windows ends the lines of a text box its own way.
            _ => Some(json!(find::<TextBox>(page, &name)?.Text()?.to_string().replace("\r\n", "\n").replace('\r', "\n"))),
        })
    }

    /// The value of a setting. A secret that cannot be read is empty, and stays until there is a new one.
    fn shown(&self, control: &Setting) -> Option<Value> {
        let values = self.values();
        match control.setting {
            oddsnap_pages::Setting::Key(key) if control.setting.is_secret() => {
                Some(json!(values.secret(key, self.start.app.secrets()).unwrap_or_default()))
            }
            setting => Some(values.read(setting)),
        }
    }

    /// Saves what `edit` does, or takes it back.
    pub fn change(&self, edit: impl FnOnce(&mut Values) -> bool) -> Result<()> {
        self.change_of(words::SETTINGS, edit)
    }

    /// `what` is changed, in English.
    fn change_of(&self, what: &str, edit: impl FnOnce(&mut Values) -> bool) -> Result<()> {
        let mut new = self.values().clone();
        if edit(&mut new) {
            match self.start.app.save(&mut new) {
                Saving::Done => {
                    self.start.values.replace(new);
                    self.say_problem("")?;
                }
                Saving::Failed => self.not_saved(what)?,
                Saving::Asks => {}
            }
        }
        self.refresh()
    }

    fn not_saved(&self, what: &str) -> Result<()> {
        let texts = self.texts();
        self.say_problem(&texts.format(words::NOT_SAVED, &[(&*texts.translate(what)).into()]))
    }

    /// Above the page. Nothing takes it away.
    fn say_problem(&self, text: &str) -> Result<()> {
        let problem: TextBlock = find(&self.root.borrow(), "problem")?;
        show(&problem, !text.is_empty())?;
        set_text(&problem, text)
    }

    /// Text is written when the keyboard leaves it, which does not happen when the window or the page goes away.
    fn keep_texts(&self) -> Result<()> {
        self.keep_slider()?;
        self.keep_written(true)
    }

    /// Not the numbers while someone still writes: half of one is another number.
    fn keep_written(&self, with_numbers: bool) -> Result<()> {
        let p = self.page.get();
        if !self.built.borrow().contains_key(&p) {
            return Ok(());
        }
        let is_text = |control: &Setting| matches!(control.kind, Kind::Text { .. } | Kind::Secret) || with_numbers && matches!(control.kind, Kind::Number { .. });
        let texts: Vec<_> = controls(&pages()[p])
            .filter(|(at, _, control)| is_text(control) && self.filled.borrow().contains(at))
            .map(|(at, _, control)| (at, control))
            .collect();
        self.keep(p, &texts)
    }

    /// Fills, shows and hides everything on the page that is open. It is quick enough to do after every change.
    pub fn refresh(&self) -> Result<()> {
        self.rescale();
        if self.texts().language.code != self.language.get() {
            return self.fill(self.page.get());
        }
        motion::turn_off(self.values().is_on("DisableAnimations"));
        self.hold_still()?;
        let p = self.page.get();
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        self.filling.set(true);
        let done = self.fill_page(p, &page);
        self.filling.set(false);
        self.fit()?;
        self.draw_wave()?;
        self.history_follows()?;
        done
    }

    fn fill_page(&self, p: usize, page: &FrameworkElement) -> Result<()> {
        let (here, texts) = (self.start.app.here(), self.texts());
        let mut fold_start = 0;
        let mut fold_shown = false;
        // One that is made ahead is not open.
        let is_open = p == self.page.get();
        if is_open {
            self.filled.borrow_mut().clear();
        }
        for (g, group) in pages()[p].groups.iter().enumerate() {
            let shown = group.shown.holds(&self.values(), &here);
            show(&find::<UIElement>(page, &format!("g{g}"))?, shown)?;
            if group.fold.is_some() {
                if g == 0 || pages()[p].groups[g - 1].fold != group.fold {
                    (fold_start, fold_shown) = (g, false);
                }
                fold_shown |= shown;
                show(&find::<UIElement>(page, &format!("f{fold_start}"))?, fold_shown)?;
                if let Ok(title) = find::<UIElement>(page, &format!("f{fold_start}title")) {
                    show(&title, fold_shown)?;
                }
            }
            if !shown || group.fold.is_some() && find::<UIElement>(page, &format!("p{fold_start}"))?.Visibility()? == Visibility::Collapsed {
                continue;
            }
            if self.waiting.borrow_mut().remove(&(p, g)) {
                self.build_part(page, p, g)?;
            }
            for (r, row) in group.rows.iter().enumerate() {
                let whole = if page::is_button(row) { name((g, r, 0)) } else { format!("r{g}_{r}") };
                let shown = row.shown.holds(&self.values(), &here);
                show(&find::<UIElement>(page, &whole)?, shown)?;
                if !shown {
                    continue;
                }
                if let Ok(description) = find::<TextBlock>(page, &format!("d{g}_{r}")) {
                    let says = self.says(row, &here, &texts);
                    let parts = page::web_of(row).and_then(|_| page::around_link(&says, &texts));
                    show(&description, !says.is_empty() && parts.is_none())?;
                    if page::web_of(row).is_some() {
                        show(&find::<UIElement>(page, &format!("v{g}_{r}"))?, parts.is_some())?;
                    }
                    if let Some(parts) = parts {
                        for (end, part) in ["before", "version", "after"].iter().zip(&parts) {
                            set_text(&find::<TextBlock>(page, &format!("d{g}_{r}{end}"))?, part)?;
                        }
                        let link: DependencyObject = find(page, &format!("w{g}_{r}"))?;
                        AutomationProperties::SetName(&link, &HSTRING::from(format!("{} {}", texts.translate(row.title), parts[1])))?;
                    }
                    set_text(&description, &says)?;
                }
                for (c, control) in row.controls.iter().enumerate() {
                    if !matches!(control.kind, Kind::List(_) | Kind::Colour) {
                        self.fill_control(p, page, (g, r, c), control, &here, &texts)?;
                        if is_open {
                            self.filled.borrow_mut().insert((g, r, c));
                        }
                    }
                }
                if let Some(list) = page::list_of(row) {
                    self.fill_list(p, page, &format!("l{g}_{r}"), list)?;
                }
            }
        }
        Ok(())
    }

    fn says(&self, row: &Row, here: &Here, texts: &Texts) -> String {
        if let Some(says) = row.live.and_then(|name| self.start.app.live(name)) {
            return says;
        }
        // The folder is what there is to say about it.
        if let [Setting { kind: Kind::Folder(_), setting, .. }] = row.controls[..] {
            return self.values().read(setting).as_str().unwrap_or("").to_owned();
        }
        texts.translate(row.says(&self.values(), here)).into_owned()
    }

    fn fill_control(&self, p: usize, page: &FrameworkElement, at: At, control: &Setting, here: &Here, texts: &Texts) -> Result<()> {
        let name = name(at);
        let element: Control = find(page, &name)?;
        let mut enabled = control.enabled.holds(&self.values(), here);
        if !matches!(control.kind, Kind::Link(_)) && !page::is_button(&pages()[p].groups[at.0].rows[at.1]) {
            show(&element, control.shown.holds(&self.values(), here))?;
        }
        let value = self.shown(control).unwrap_or(Value::Null);
        let writing = element.FocusState()? != FocusState::Unfocused;
        match &control.kind {
            Kind::Switch => {
                let switch: ToggleSwitch = element.cast()?;
                if switch.IsOn()? != (value == true) {
                    switch.SetIsOn(value == true)?;
                }
                self.say_switch(page, at)?;
            }
            Kind::Choice { filter: true, choices, .. } => {
                let all = self.labels(p, at, control);
                let more = self.more.borrow();
                let index = self.choices(&more, p, at, choices).iter().position(|choice| choice.value == value).unwrap_or(0);
                filter::show_chosen(page, &name, all.get(index).map_or("", |(label, _)| label))?;
            }
            Kind::Choice { choices, .. } => {
                let more = self.more.borrow();
                let all = self.choices(&more, p, at, choices);
                let index = control.kind.chosen(&value).or_else(|| all.iter().position(|choice| choice.value == value));
                let index = index.unwrap_or(0).min(all.len().wrapping_sub(1)) as i32;
                let list: Selector = element.cast()?;
                if list.SelectedIndex()? != index {
                    list.SetSelectedIndex(index)?;
                }
            }
            // Someone still moves it.
            Kind::Slider { .. } if self.slid.get().is_some() => {}
            Kind::Slider { unit, .. } => {
                let number = value.as_f64().unwrap_or(0.0);
                element.cast::<RangeBase>()?.SetValue(number)?;
                set_text(&find(page, &format!("{name}text"))?, &format!("{number}{unit}"))?;
            }
            Kind::Secret => {
                let secret: PasswordBox = element.cast()?;
                let text = value.as_str().unwrap_or("");
                if !writing && secret.Password()? != text {
                    secret.SetPassword(&HSTRING::from(text))?;
                }
            }
            Kind::Number { .. } | Kind::Text { .. } => {
                let text = value.as_str().map_or_else(|| value.to_string(), |text| text.replace('\n', "\r"));
                let field: TextBox = element.cast()?;
                if !writing && field.Text()? != text {
                    field.SetText(&HSTRING::from(text))?;
                }
                self.show_example(page, &name)?;
            }
            Kind::Shortcut => {
                if let oddsnap_pages::Setting::Shortcut(tool) = control.setting {
                    show(&find::<UIElement>(page, &format!("{name}clear"))?, self.values().shortcut(tool).1 != 0)?;
                    self.show_shortcut(&element.cast()?, tool, texts)?;
                }
            }
            Kind::Button { label, action, later, .. } => {
                let state = self.start.app.button(action);
                enabled &= state.enabled;
                if !label.is_empty() {
                    let label = state.label.checked_sub(1).and_then(|n| later.get(n)).unwrap_or(label);
                    element.cast::<ContentControl>()?.SetContent(&boxed(&texts.translate(label))?)?;
                }
            }
            Kind::Folder(_) | Kind::Link(_) | Kind::List(_) | Kind::Colour => {}
        }
        if element.IsEnabled()? != enabled {
            element.SetIsEnabled(enabled)?;
        }
        Ok(())
    }

    /// The word before a switch.
    fn say_switch(&self, page: &FrameworkElement, at: At) -> Result<()> {
        let name = name(at);
        let word = if find::<ToggleSwitch>(page, &name)?.IsOn()? { words::ON } else { words::OFF };
        find::<TextBlock>(page, &format!("{name}word"))?.SetText(&HSTRING::from(&*self.texts().translate(word)))
    }

    pub fn show_shortcut(&self, button: &ContentControl, tool: &str, texts: &Texts) -> Result<()> {
        if self.hearing.borrow().as_ref().is_some_and(|hearing| hearing.button == *button) {
            return Ok(());
        }
        let (modifiers, key) = self.values().shortcut(tool);
        let text = key_names::shortcut(modifiers, key, HERE).unwrap_or_else(|| texts.translate(words::ADD_SHORTCUT).into_owned());
        show_keys(button, &text)
    }

    fn look_for(&self) -> Result<()> {
        let root = self.root.borrow().clone();
        let search_box: AutoSuggestBox = find(&root, "search")?;
        let texts = self.texts();
        let typed = search_box.Text()?.to_string();
        let found = search(&typed, &texts, &self.values(), &self.start.app.here());
        let mut lines = Vec::new();
        for one in found {
            let title = page::quoted(&texts.translate(one.title));
            let mut place = texts.translate(one.page.title).into_owned();
            if !one.group.is_empty() {
                place += &format!(" \u{203a} {}", texts.translate(one.group));
            }
            let place = page::quoted(&place);
            let line: IInspectable = load(&format!(
                "<StackPanel Margin=\"0,6,0,8\" AutomationProperties.Name=\"{title}, {place}\">\
                 <TextBlock Style=\"{{StaticResource Text}}\" Text=\"{title}\"/>\
                 <TextBlock Style=\"{{StaticResource Small}}\" Text=\"{place}\"/></StackPanel>"
            ))?;
            let p = pages().iter().position(|p| std::ptr::eq(p, one.page)).unwrap_or(0);
            lines.push((line, p, one.hit));
        }
        let mut items: Vec<_> = lines.iter().map(|(line, ..)| Some(line.clone())).collect();
        if items.is_empty() && typed.trim().chars().count() > 1 {
            // It leads nowhere, because it is not in `found`.
            let none = page::quoted(&texts.translate(NOTHING_FOUND));
            items.push(Some(load(&format!("<TextBlock Style=\"{{StaticResource Small}}\" Margin=\"0,8\" Text=\"{none}\"/>"))?));
        }
        let is_open = !items.is_empty();
        search_box.SetItemsSource(&IVectorView::<IInspectable>::from(items))?;
        search_box.SetIsSuggestionListOpen(is_open)?;
        look::flatten(&search_box)?;
        self.found.replace(lines);
        Ok(())
    }

    /// They would stay over the window that was clicked.
    fn close_results(&self) -> Result<()> {
        let root = self.root.borrow().clone();
        let search_box: AutoSuggestBox = find(&root, "search")?;
        search_box.SetIsSuggestionListOpen(false)
    }

    /// From the results it goes back to what was typed, and from there it empties the field.
    fn leave_search(&self) -> Result<()> {
        if !self.in_results.take() {
            return self.empty_search();
        }
        self.found.take();
        let root = self.root.borrow().clone();
        let search_box: AutoSuggestBox = find(&root, "search")?;
        search_box.SetIsSuggestionListOpen(false)?;
        search_box.SetItemsSource(None)
    }

    fn empty_search(&self) -> Result<()> {
        self.in_results.set(false);
        let root = self.root.borrow().clone();
        let search_box: AutoSuggestBox = find(&root, "search")?;
        self.found.take();
        search_box.SetText(&HSTRING::new())?;
        search_box.SetIsSuggestionListOpen(false)?;
        search_box.SetItemsSource(None)
    }

    /// Goes to the one that was chosen, or to the best one after Enter.
    fn go_to_found(&self, chosen: Option<IInspectable>) -> Result<()> {
        let found = self.found.take();
        let Some((_, p, hit)) = found.into_iter().find(|(line, ..)| chosen.as_ref().is_none_or(|chosen| chosen == line)) else {
            return Ok(());
        };
        self.empty_search()?;
        self.go_to_page(pages()[p].title)?;
        self.show_hit(p, &hit)
    }

    /// Scrolls to it, and gives it the keyboard: the frame around the control says where it is.
    fn show_hit(&self, p: usize, hit: &Hit) -> Result<()> {
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        self.root.borrow().UpdateLayout()?;
        match hit {
            Hit::Page => Ok(()),
            Hit::Tool(id) => {
                self.show_tool(id)?;
                self.put_mark(&self.in_list(id)?, &self.in_list(&format!("{id}inside"))?)
            }
            Hit::Row(row) => {
                let groups = &pages()[p].groups;
                let of = |g: usize| groups[g].rows.iter().position(|r| std::ptr::eq(r, *row)).map(|r| (g, r));
                let Some((g, r)) = (0..groups.len()).find_map(of) else { return Ok(()) };
                if history::is_there(p) {
                    history::show_settings(&page, true)?;
                }
                if groups[g].fold.is_some() {
                    let first = (0..=g).rev().take_while(|n| groups[*n].fold == groups[g].fold).last().unwrap_or(g);
                    unfold(&page, first, Some(true))?;
                    self.refresh()?;
                }
                let whole = if page::is_button(row) { name((g, r, 0)) } else { format!("r{g}_{r}") };
                self.root.borrow().UpdateLayout()?;
                for c in 0..row.controls.len() {
                    let Ok(control) = find::<Control>(&page, &name((g, r, c))) else { continue };
                    if control.Visibility()? == Visibility::Visible && control.IsEnabled()? {
                        focus(&control)?;
                        break;
                    }
                }
                to_middle(&find(&page, &whole)?)?;
                self.put_mark(&find(&page, &whole)?, &find(&page, &format!("i{g}_{r}"))?)
            }
        }
    }

    /// A frame around a row for a moment. `inside` is what fills the row.
    fn put_mark(&self, row: &FrameworkElement, inside: &Panel) -> Result<()> {
        self.remove_mark()?;
        self.root.borrow().UpdateLayout()?;
        let (width, height) = (row.ActualWidth()?, row.ActualHeight()?);
        // It is larger than what it is in, and must not make that larger.
        let out = width.max(height);
        let mark: UIElement = load(&format!(
            "<Border Width=\"{width}\" Height=\"{height}\" Margin=\"-{out}\" Grid.ColumnSpan=\"9\" Grid.RowSpan=\"9\" HorizontalAlignment=\"Center\" \
             VerticalAlignment=\"Center\" CornerRadius=\"4\" BorderThickness=\"2\" BorderBrush=\"{{ThemeResource Accent}}\" IsHitTestVisible=\"False\"/>"
        ))?;
        inside.Children()?.Append(&mark)?;
        self.mark.replace(Some((inside.clone(), mark)));
        self.set_timer(MARK, MARK_MS);
        Ok(())
    }

    fn remove_mark(&self) -> Result<()> {
        let Some((inside, mark)) = self.mark.take() else { return Ok(()) };
        let (all, mut place) = (inside.Children()?, 0);
        if all.IndexOf(&mark, &mut place)? { all.RemoveAt(place) } else { Ok(()) }
    }
}

/// What the control is called in a sentence, in English.
fn title(p: usize, (g, r, c): At) -> &'static str {
    let row = &pages()[p].groups[g].rows[r];
    if row.title.is_empty() { row.controls[c].name } else { row.title }
}

fn fill_logos(root: &FrameworkElement, page: &'static Page, is_in: &dyn Fn(usize) -> bool, dark: bool) -> Result<()> {
    for (g, group) in page.groups.iter().enumerate().filter(|(g, _)| is_in(*g)) {
        if let Some(logo) = group.logo() {
            logos::fill(root, &format!("g{g}logo"), logo, dark)?;
        }
    }
    for (at, _, control) in controls(page).filter(|(at, ..)| is_in(at.0)) {
        let Kind::Choice { choices, .. } = &control.kind else { continue };
        for (n, choice) in choices.iter().enumerate() {
            if let Some(Picture::Logo(logo)) = picture_of(control.setting, &choice.value) {
                logos::fill(root, &format!("{}logo{n}", name(at)), logo, dark)?;
            }
        }
    }
    Ok(())
}

fn shell(texts: &Texts) -> String {
    let mut shell = include_str!("shell.xaml").replace("MENU", &page::menu(pages(), texts)).replace("LOGO", oddsnap_pages::LOGO);
    for (place, text) in
        [("FIND", words::FIND), ("SEARCH", words::SEARCH), ("OPEN", words::OPEN_MENU), ("SETTINGS", words::SETTINGS)]
    {
        shell = shell.replace(&format!("\"{place}\""), &format!("\"{}\"", page::quoted(&texts.translate(text))));
    }
    shell
}

/// Makes the controls of a page without a window, for tests. Gives how many have a name.
#[doc(hidden)]
pub fn try_page(page: &'static Page, texts: &Texts, dark: bool) -> Result<usize> {
    start_controls()?;
    load::<FrameworkElement>(&shell(texts))?;
    let writer = Writer { texts, more: &|_| Vec::new() };
    let whole: FrameworkElement = load(&writer.page(page, &|_| true))?;
    fill_logos(&whole, page, &|_| true, dark)?;
    let found = try_controls(&whole, page)?;
    // And when every group comes later.
    let empty: FrameworkElement = load(&writer.page(page, &|_| false))?;
    for g in 0..page.groups.len() {
        add_part(&empty, g, load(&writer.part(page, g))?)?;
    }
    let later = fill_logos(&empty, page, &|_| true, dark).and_then(|()| try_controls(&empty, page));
    forget_later();
    assert_eq!(later?, found);
    use oddsnap_pages::List::{MoreTools, OtherShortcuts, ToolbarTools};
    [ToolbarTools, MoreTools, OtherShortcuts].into_iter().try_for_each(|list| crate::lists::try_menu(list, texts))?;
    Ok(found)
}

fn add_part(page: &FrameworkElement, g: usize, part: FrameworkElement) -> Result<()> {
    find::<Panel>(page, &format!("g{g}"))?.Children()?.Append(&part)?;
    came_later(page, part);
    Ok(())
}

fn try_controls(root: &FrameworkElement, page: &'static Page) -> Result<usize> {
    let mut found = 0;
    for (at, row, control) in controls(page) {
        let name = name(at);
        if page::list_of(row).is_some() {
            continue;
        }
        find::<UIElement>(root, &name)?;
        found += 1;
        if let Kind::Choice { filter: true, .. } = control.kind {
            filter::listen(root, name.clone(), || None, |_| Ok(()))?;
            filter::show_chosen(root, &name, "x")?;
        }
    }
    root.Measure(Size { Width: 600.0, Height: f32::INFINITY })?;
    Ok(found)
}

/// A screen reader says the name of the tool, and then this.
pub fn show_keys(button: &ContentControl, text: &str) -> Result<()> {
    button.SetContent(&boxed(text)?)?;
    AutomationProperties::SetHelpText(button, &HSTRING::from(text))
}

/// Opens or closes a part of the page. `None` does what the button says.
fn unfold(page: &FrameworkElement, g: usize, open: Option<bool>) -> Result<()> {
    let button: ToggleButton = find(page, &format!("f{g}"))?;
    let panel: UIElement = find(page, &format!("p{g}"))?;
    let open = open.unwrap_or(panel.Visibility()? == Visibility::Collapsed);
    show(&panel, open)?;
    set_text(&find(page, &format!("f{g}arrow"))?, if open { "\u{e70e}" } else { "\u{e70d}" })?;
    button.SetIsChecked(&PropertyValue::CreateBoolean(open)?.cast::<IReference<bool>>()?)
}

fn controls(page: &'static Page) -> impl Iterator<Item = (At, &'static Row, &'static Setting)> {
    page.groups.iter().enumerate().flat_map(|(g, group)| {
        group.rows.iter().enumerate().flat_map(move |(r, row)| {
            row.controls.iter().enumerate().map(move |(c, control)| ((g, r, c), row, control))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_grows_with_the_scale_and_stays_on_the_monitor() {
        assert_eq!(sizes((1920, 1040), 1.0, 1.0), [(800, 634), (500, 440)]);
        assert_eq!(sizes((1920, 1040), 1.0, 1.4), [(1120, 888), (700, 616)]);
        assert_eq!(sizes((3840, 2080), 2.0, 1.0), [(1600, 1268), (1000, 880)]);
        assert_eq!(sizes((1280, 680), 1.0, 1.0), [(800, 510), (500, 440)]);
        assert_eq!(sizes((1024, 600), 1.0, 1.4), [(1000, 576), (700, 576)]);
    }

    #[test]
    fn a_window_that_grew_keeps_away_from_the_edges() {
        assert_eq!(kept_inside(300, 800, (0, 1920), 1.0), (300, 800));
        assert_eq!(kept_inside(1200, 800, (0, 1920), 1.0), (1108, 800));
        assert_eq!(kept_inside(-1930, 800, (-1920, 0), 1.0), (-1908, 800));
        assert_eq!(kept_inside(-50, 1200, (0, 1024), 1.0), (12, 1000));
        assert_eq!(kept_inside(3000, 1600, (0, 3840), 2.0), (2216, 1600));
    }
}
