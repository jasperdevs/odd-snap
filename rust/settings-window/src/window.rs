//! The window itself, its menu and its pages. There is one at a time, on the thread that opened it.

use crate::bindings::*;
use crate::cards;
use crate::page::{self, name, At, Writer};
use crate::xaml::{boxed, find, focus, load, on_click, reported, routed, set_text, show, to_middle};
use crate::dialogs::choose_folder;
use crate::history::{self, Gallery, Mail};
use crate::look;
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::preview_buttons::Button;
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, search, words, App, Choice, Control as Setting, Here, Hit, Kind, Page, Row, Value, Values};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_collections::IVectorView;
use windows_core::{interface, IInspectable, IUnknown, IUnknown_Vtbl, Interface, Result, HRESULT, HSTRING};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The sizes of the C# window. In a window narrower than this the menu opens over the page.
const NARROW: i32 = 760;
const SIZE: (i32, i32) = (800, 640);
const SMALLEST: (i32, i32) = (500, 440);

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
    pub built: RefCell<HashMap<usize, FrameworkElement>>,
    /// Choices that only the app knows, as they were when their page was made.
    more: RefCell<HashMap<(usize, At), Vec<Choice>>>,
    /// What is in every list now, by its page and its name.
    pub lists: RefCell<HashMap<(usize, String), String>>,
    pub page: Cell<usize>,
    language: Cell<&'static str>,
    dark: Cell<bool>,
    /// Controls change because of us and not because of the user.
    filling: Cell<bool>,
    pub hearing: RefCell<Option<Hearing>>,
    /// The button of a preview that gets another place.
    pub picked: Cell<Option<Button>>,
    /// What is under the search field: the line that shows it, its page and where it is there.
    found: RefCell<Vec<(IInspectable, usize, Hit)>>,
    /// The captures, once someone looked at them.
    pub history: RefCell<Option<Rc<Gallery>>>,
    pub mail: Mail,
}

thread_local! {
    static OPEN: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
    /// The controls work as long as this is there. It stays, so the next time opens quicker.
    static CONTROLS: RefCell<Option<WindowsXamlManager>> = const { RefCell::new(None) };
}

fn current() -> Option<Rc<Window>> {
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
    let dark = start.dark.unwrap_or_else(is_dark);
    // SAFETY: the texts live until the calls are done, and the class is only made once.
    let handle = unsafe {
        // It fails when the thread was started in another way, and then the next line says so.
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let class = wide("OddSnapSettings");
        let instance = GetModuleHandleW(null());
        let look = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            // The first icon of the program.
            hIcon: LoadIconW(instance, std::ptr::dangling()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&look);
        let title = wide(&start.app.texts().translate(words::WINDOW));
        let handle = CreateWindowExW(
            0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0,
            null_mut(), null_mut(), instance, null(),
        );
        if handle.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        handle
    };
    let page = start.page.and_then(|title| pages().iter().position(|p| p.title == title)).unwrap_or(0);
    let made = Window::new(start, handle, dark).and_then(|window| {
        OPEN.set(Some(window.clone()));
        window.fill(page)
    });
    if let Err(error) = made {
        // SAFETY: it was just made.
        unsafe { DestroyWindow(handle) };
        return Err(error);
    }
    place(handle);
    // SAFETY: the window is open.
    unsafe {
        ShowWindow(handle, SW_SHOWNORMAL);
        SetForegroundWindow(handle);
    }
    Ok(())
}

pub fn close() {
    if let Some(window) = current() {
        // SAFETY: the window is open.
        unsafe { SendMessageW(window.handle, WM_CLOSE, 0, 0) };
    }
}

/// The window, for dialogs of the app that belong to it.
pub fn handle() -> Option<isize> {
    current().map(|window| window.handle as isize)
}

/// Something is different that the window did not do itself: a setting, a fact, an install, or a text of the app.
pub fn refresh() {
    reported(with(Window::refresh));
}

/// True when the message was for the controls. It is done then.
pub fn takes(message: &MSG) -> bool {
    let mut taken = 0;
    if let Some(window) = current() {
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

/// In the middle of the monitor it is on, for the dots of that monitor.
fn place(handle: HWND) {
    // SAFETY: the window is open, and the structure has its size.
    unsafe {
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(handle, MONITOR_DEFAULTTOPRIMARY), &mut monitor);
        let (free, dots) = (monitor.rcWork, GetDpiForWindow(handle) as i32);
        let (width, height) = (free.right - free.left, free.bottom - free.top);
        let size = ((SIZE.0 * dots / 96).min(width), (SIZE.1 * dots / 96).min(height));
        let at = (free.left + (width - size.0) / 2, free.top + (height - size.1) / 2);
        SetWindowPos(handle, null_mut(), at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub fn is_dark() -> bool {
    let (key, name) = (wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), wide("AppsUseLightTheme"));
    let (mut light, mut size) = (1u32, 4u32);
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
            (WM_GETMINMAXINFO, _) => {
                let dots = GetDpiForWindow(handle) as i32;
                (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: SMALLEST.0 * dots / 96, y: SMALLEST.1 * dots / 96 };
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
                let brush = CreateSolidBrush(look::window_colour(window.dark.get()));
                FillRect(w as HDC, &area, brush);
                DeleteObject(brush);
                return 1;
            }
            (WM_SETTINGCHANGE, Some(window)) if window.start.dark.is_none() && window.dark.get() != is_dark() => {
                window.dark.set(is_dark());
                reported(colour(handle, &window.root.borrow(), window.dark.get()));
            }
            (history::MAIL, Some(window)) => {
                window.mail.open(&window);
                return 0;
            }
            (WM_TIMER, Some(window)) => {
                KillTimer(handle, w);
                reported(window.history_timer(w));
                return 0;
            }
            (WM_CLOSE, Some(window)) => {
                reported(window.keep_texts());
                DestroyWindow(handle);
                return 0;
            }
            (WM_DESTROY, Some(window)) => {
                OPEN.set(None);
                window.start.app.opened(None);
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
        CONTROLS.set(Some(WindowsXamlManager::InitializeForCurrentThread()?));
        let styles: ResourceDictionary = XamlReader::Load(&HSTRING::from(look::resources()))?.cast()?;
        Application::Current()?.SetResources(&styles)?;
    }
    Ok(())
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
    // After the last control comes the first one again.
    source.TakeFocusRequested(&TypedEventHandler::new(
        |source: windows_core::Ref<DesktopWindowXamlSource>, asked: windows_core::Ref<DesktopWindowXamlSourceTakeFocusRequestedEventArgs>| {
            source.ok()?.NavigateFocus(&asked.ok()?.Request()?)?;
            Ok(())
        },
    ))?;
    Ok((inside, source, hosted))
}

/// Dark or light, also for the bar at the top.
pub fn colour(handle: HWND, root: &FrameworkElement, dark: bool) -> Result<()> {
    root.SetRequestedTheme(if dark { ElementTheme::Dark } else { ElementTheme::Light })?;
    let set = |what: i32, value: u32| {
        // SAFETY: every value here is four bytes. Windows 10 knows no colours and says no.
        unsafe { DwmSetWindowAttribute(handle, what as u32, (&raw const value).cast(), 4) };
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    set(DWMWA_CAPTION_COLOR, look::window_colour(dark));
    // SAFETY: the window is open.
    unsafe { InvalidateRect(handle, null(), 1) };
    Ok(())
}

impl Window {
    fn new(start: Start, handle: HWND, dark: bool) -> Result<Rc<Self>> {
        let (inside, source, hosted) = host(handle)?;
        let window = Self {
            root: RefCell::new(load("<Grid/>")?),
            start,
            handle,
            inside,
            source,
            hosted,
            built: RefCell::default(),
            more: RefCell::default(),
            lists: RefCell::default(),
            page: Cell::new(0),
            language: Cell::new(""),
            dark: Cell::new(dark),
            filling: Cell::new(false),
            hearing: RefCell::new(None),
            picked: Cell::new(None),
            found: RefCell::default(),
            history: RefCell::new(None),
            mail: Mail::new(handle),
        };
        Ok(Rc::new(window))
    }

    pub fn texts(&self) -> Rc<Texts> {
        self.start.app.texts()
    }

    pub fn values(&self) -> std::cell::Ref<'_, Values> {
        self.start.values.borrow()
    }

    /// Everything around the pages, in the language that is set.
    fn fill(&self, page: usize) -> Result<()> {
        let texts = self.texts();
        self.language.set(texts.language.code);
        let mut shell = include_str!("shell.xaml").replace("MENU", &page::menu(pages(), &texts)).replace("LOGO", oddsnap_pages::LOGO);
        for (place, text) in
            [("FIND", words::FIND), ("SEARCH", words::SEARCH), ("OPEN", words::OPEN_MENU), ("SETTINGS", words::SETTINGS)]
        {
            shell = shell.replace(&format!("\"{place}\""), &format!("\"{}\"", page::quoted(&texts.translate(text))));
        }
        let root: FrameworkElement = load(&shell)?;
        root.SetFlowDirection(if texts.language.right_to_left { FlowDirection::RightToLeft } else { FlowDirection::LeftToRight })?;
        self.built.borrow_mut().clear();
        self.lists.borrow_mut().clear();
        self.history.replace(None);
        self.root.replace(root.clone());
        self.source.SetContent(&root)?;
        // SAFETY: the window is open.
        unsafe { SetWindowTextW(self.handle, wide(&texts.translate(words::WINDOW)).as_ptr()) };

        set_text(&find(&root, "version")?, &self.start.version)?;
        let menu: Selector = find(&root, "menu")?;
        menu.SelectionChanged(&SelectionChangedEventHandler::new(|sender, _| {
            let chosen = sender.ok()?.cast::<Selector>()?.SelectedIndex()?;
            reported(with(|window| window.show_page(usize::try_from(chosen).unwrap_or(0))));
            Ok(())
        }))?;
        on_click(&find(&root, "open")?, |_| {
            with(|window| {
                let root = window.root.borrow().clone();
                find::<SplitView>(&root, "split")?.SetIsPaneOpen(true)?;
                focus(&find(&root, "menu")?)
            })
        })?;
        let search: AutoSuggestBox = find(&root, "search")?;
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
        colour(self.handle, &self.root.borrow(), self.dark.get())?;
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
        let scale = self.values().number("UiScale").clamp(0.8, 1.4);
        let root = self.root.borrow().clone();
        let size = |dotted: i32| f64::from(dotted) * 96.0 / f64::from(dots) / scale;
        root.SetWidth(size(area.right))?;
        root.SetHeight(size(area.bottom))?;
        root.SetRenderTransform(&load::<Transform>(&format!("<ScaleTransform ScaleX=\"{scale}\" ScaleY=\"{scale}\"/>"))?)?;

        let narrow = size(area.right) < f64::from(NARROW);
        let split: SplitView = find(&root, "split")?;
        let mode = if narrow { SplitViewDisplayMode::Overlay } else { SplitViewDisplayMode::Inline };
        if split.DisplayMode()? != mode {
            split.SetDisplayMode(mode)?;
            split.SetIsPaneOpen(!narrow)?;
            show(&find::<UIElement>(&root, "back")?, narrow)?;
            show(&find::<UIElement>(&root, "open")?, narrow)?;
        }
        Ok(())
    }

    pub fn go_to_page(&self, title: &str) -> Result<()> {
        let index = pages().iter().position(|page| page.title == title).unwrap_or(0);
        let root = self.root.borrow().clone();
        find::<Selector>(&root, "menu")?.SetSelectedIndex(index as i32)
    }

    fn show_page(&self, p: usize) -> Result<()> {
        self.keep_texts()?;
        self.picked.set(None);
        self.page.set(p);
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
        self.history_shown(p)
    }

    fn build(&self, p: usize) -> Result<FrameworkElement> {
        let (texts, app) = (self.texts(), &self.start.app);
        let writer = Writer { texts: &texts, more: &|more| app.more(more) };
        let is_history = history::is_there(p);
        let mut text = writer.page(&pages()[p]);
        if is_history {
            text = cards::frame(&text, &texts);
        }
        let page: FrameworkElement = load(&text)?;
        for (at, row, control) in controls(&pages()[p]) {
            if let Kind::Choice { more: Some(more), .. } = control.kind {
                self.more.borrow_mut().insert((p, at), app.more(more));
            }
            // A control that is missing must not take the page with it.
            reported(self.listen(&page, p, at, control));
            if let Some(address) = row.web {
                reported(on_click(&find(&page, &format!("w{}_{}", at.0, at.1))?, move |_| {
                    with(|window| {
                        window.start.app.open_web(address);
                        Ok(())
                    })
                }));
            }
        }
        for (g, group) in pages()[p].groups.iter().enumerate() {
            let starts_fold = group.fold.is_some() && (g == 0 || pages()[p].groups[g - 1].fold != group.fold);
            if starts_fold {
                on_click(&find(&page, &format!("f{g}"))?, move |_| {
                    let page = current().and_then(|window| window.built.borrow().get(&p).cloned());
                    page.map_or(Ok(()), |page| unfold(&page, g, None))
                })?;
            }
        }
        self.built.borrow_mut().insert(p, page.clone());
        if is_history {
            self.start_history(&page)?;
        }
        Ok(page)
    }

    /// Tells us when the user changes or presses it.
    fn listen(&self, page: &FrameworkElement, p: usize, at: At, control: &'static Setting) -> Result<()> {
        let name = name(at);
        let changed = move || with(|window| window.changed(p, at, control));
        match &control.kind {
            Kind::Switch => {
                find::<ToggleSwitch>(page, &name)?.Toggled(&routed(move |_| changed()))?;
            }
            Kind::Choice { .. } => {
                find::<Selector>(page, &name)?.SelectionChanged(&SelectionChangedEventHandler::new(move |_, _| {
                    reported(changed());
                    Ok(())
                }))?;
            }
            Kind::Slider { .. } => {
                find::<RangeBase>(page, &name)?.ValueChanged(&RangeBaseValueChangedEventHandler::new(move |_, _| {
                    reported(changed());
                    Ok(())
                }))?;
            }
            Kind::Number { .. } | Kind::Text { .. } | Kind::Secret => {
                find::<UIElement>(page, &name)?.LostFocus(&routed(move |_| changed()))?;
                if let Kind::Text { tags, .. } = control.kind {
                    for (n, (tag, _)) in tags.iter().enumerate() {
                        on_click(&find(page, &format!("{name}tag{n}"))?, move |_| with(|window| window.add_tag(p, at, control, tag)))?;
                    }
                }
            }
            Kind::Shortcut => {
                if let oddsnap_pages::Setting::Shortcut(tool) = control.setting {
                    self.listen_for_shortcut(&find(page, &name)?, tool)?;
                }
            }
            Kind::Button { .. } | Kind::Folder(_) | Kind::Link(_) => {
                on_click(&find(page, &name)?, move |_| with(|window| window.pressed(control)))?;
            }
            Kind::List(_) | Kind::Colour => {}
        }
        Ok(())
    }

    /// Where the cursor is.
    fn add_tag(&self, p: usize, at: At, control: &Setting, tag: &str) -> Result<()> {
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        find::<TextBox>(&page, &name(at))?.SetSelectedText(&HSTRING::from(tag))?;
        self.changed(p, at, control)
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
    fn changed(&self, p: usize, at: At, control: &Setting) -> Result<()> {
        self.keep(p, &[(at, control)])
    }

    /// Reads all of them before it saves one: after that, every control shows what is saved.
    fn keep(&self, p: usize, controls: &[(At, &Setting)]) -> Result<()> {
        if self.filling.get() {
            return Ok(());
        }
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        let mut new = Vec::new();
        for (at, control) in controls {
            let Some(value) = self.value_in(p, &page, *at, control)? else { return self.refresh() };
            if self.shown(control) != Some(value.clone()) {
                new.push((control.setting, value));
            }
        }
        if new.is_empty() {
            // What was typed can be no value, and then the old one comes back.
            return self.refresh();
        }
        let app = self.start.app.clone();
        self.change(|values| {
            // One that cannot be saved does not stop the others.
            new.into_iter().fold(false, |any, (setting, value)| {
                any | match setting {
                    oddsnap_pages::Setting::Key(key) if setting.is_secret() => {
                        values.set_secret(key, value.as_str().unwrap_or(""), app.secrets())
                    }
                    setting => values.write(setting, value),
                }
            })
        })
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
        let mut new = self.values().clone();
        if edit(&mut new) && self.start.app.save(&mut new) {
            self.start.values.replace(new);
        }
        self.refresh()
    }

    /// Text is written when the keyboard leaves it, which does not happen when the window or the page goes away.
    fn keep_texts(&self) -> Result<()> {
        let p = self.page.get();
        if !self.built.borrow().contains_key(&p) {
            return Ok(());
        }
        let is_text = |control: &Setting| matches!(control.kind, Kind::Text { .. } | Kind::Secret | Kind::Number { .. });
        let texts: Vec<_> = controls(&pages()[p]).filter(|(.., control)| is_text(control)).map(|(at, _, control)| (at, control)).collect();
        self.keep(p, &texts)
    }

    /// Fills, shows and hides everything on the page that is open. It is quick enough to do after every change.
    pub fn refresh(&self) -> Result<()> {
        if self.texts().language.code != self.language.get() {
            return self.fill(self.page.get());
        }
        let p = self.page.get();
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        self.filling.set(true);
        let done = self.fill_page(p, &page);
        self.filling.set(false);
        self.fit()?;
        self.history_follows()?;
        done
    }

    fn fill_page(&self, p: usize, page: &FrameworkElement) -> Result<()> {
        let (here, texts) = (self.start.app.here(), self.texts());
        let mut fold_start = 0;
        let mut fold_shown = false;
        for (g, group) in pages()[p].groups.iter().enumerate() {
            let shown = group.shown.holds(&self.values(), &here);
            show(&find::<UIElement>(page, &format!("g{g}"))?, shown)?;
            if group.fold.is_some() {
                if g == 0 || pages()[p].groups[g - 1].fold != group.fold {
                    (fold_start, fold_shown) = (g, false);
                }
                fold_shown |= shown;
                show(&find::<UIElement>(page, &format!("f{fold_start}"))?, fold_shown)?;
            }
            if !shown {
                continue;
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
                    show(&description, !says.is_empty())?;
                    set_text(&description, &says)?;
                }
                for (c, control) in row.controls.iter().enumerate() {
                    if !matches!(control.kind, Kind::List(_) | Kind::Colour) {
                        self.fill_control(p, page, (g, r, c), control, &here, &texts)?;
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
            }
            Kind::Shortcut => {
                if let oddsnap_pages::Setting::Shortcut(tool) = control.setting {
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
        let found = search(&search_box.Text()?.to_string(), &texts, &self.values(), &self.start.app.here());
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
        let items: Vec<_> = lines.iter().map(|(line, ..)| Some(line.clone())).collect();
        search_box.SetItemsSource(&IVectorView::<IInspectable>::from(items))?;
        search_box.SetIsSuggestionListOpen(!lines.is_empty())?;
        self.found.replace(lines);
        Ok(())
    }

    /// Goes to the one that was chosen, or to the best one after Enter.
    fn go_to_found(&self, chosen: Option<IInspectable>) -> Result<()> {
        let found = self.found.take();
        let Some((_, p, hit)) = found.into_iter().find(|(line, ..)| chosen.as_ref().is_none_or(|chosen| chosen == line)) else {
            return Ok(());
        };
        let root = self.root.borrow().clone();
        let search_box: AutoSuggestBox = find(&root, "search")?;
        search_box.SetText(&HSTRING::new())?;
        search_box.SetItemsSource(None)?;
        self.go_to_page(pages()[p].title)?;
        self.show_hit(p, &hit)
    }

    /// Scrolls to it, and gives it the keyboard: the frame around the control says where it is.
    fn show_hit(&self, p: usize, hit: &Hit) -> Result<()> {
        let Some(page) = self.built.borrow().get(&p).cloned() else { return Ok(()) };
        self.root.borrow().UpdateLayout()?;
        match hit {
            Hit::Page => Ok(()),
            Hit::Tool(id) => self.show_tool(id),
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
                to_middle(&find(&page, &whole)?)
            }
        }
    }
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
