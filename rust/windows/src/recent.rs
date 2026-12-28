//! The window with the recent captures. What is in it and what a click means comes from `oddsnap_gallery::Recent`.

use crate::{drag, menu};
use crate::screen::{self, Monitor, Picture};
use crate::text::WindowsFonts;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::look::Look;
use oddsnap_gallery::{Action, Hit, Key, Menu, Question, Recent, RecentAction, Source, Thumbnails};
use oddsnap_history::Entry;
use oddsnap_languages::Texts;
use oddsnap_settings_window::WindowsDates;
use std::cell::RefCell;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

type Answer = Result<Vec<Arc<Entry>>, String>;

/// What the window needs of the app. Nothing here is borrowed while it is called.
pub trait App {
    fn texts(&self) -> Rc<Texts>;
    /// The size that the user chose for everything of OddSnap.
    fn ui_scale(&self) -> f32;
    /// Reads history on its own thread and gives all entries to `answer`, from any thread.
    fn load(&self, answer: Box<dyn FnOnce(Answer) + Send>);
    fn pictures(&self) -> Arc<dyn Source>;
    /// The captures, folders and windows that the buttons at the top and at the bottom open.
    fn act(&self, action: RecentAction);
    /// Does something with a capture. For one that cannot be edited `Action::Edit` opens it. The error is shown.
    fn run(&self, action: Action, entry: &Arc<Entry>) -> Result<(), String>;
    /// Asks before something is deleted. This window is its owner.
    /// `then` is called after a yes, which can be later.
    fn confirm(&self, owner: HWND, question: Question, then: Box<dyn FnOnce()>);
}

/// History was read.
const LOADED: u32 = WM_APP + 1;
/// There is another small picture.
const PICTURE: u32 = WM_APP + 2;

struct Open {
    window: HWND,
    /// Without it the window would be in the taskbar.
    owner: HWND,
    tip: HWND,
    app: Rc<dyn App>,
    recent: Recent,
    shown: Option<Picture>,
    thumbnails: Thumbnails,
    loaded: Arc<Mutex<Option<Answer>>>,
    least: (i32, i32),
    widest: i32,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static ICONS: RefCell<IconCache> = RefCell::default();
    static FONTS: RefCell<WindowsFonts> = RefCell::default();
}

fn with<T>(act: impl FnOnce(&mut Open) -> T) -> Option<T> {
    OPEN.with(|open| open.try_borrow_mut().ok()?.as_mut().map(act))
}

/// The tray menu and the shortcut open it, and close it when it is there.
pub fn toggle(app: &Rc<dyn App>) {
    if with(|open| is_visible(open.window)) == Some(true) {
        close();
    } else {
        show(app, true);
    }
}

fn is_visible(window: HWND) -> bool {
    // SAFETY: only asks about a window.
    unsafe { IsWindowVisible(window) != 0 }
}

pub fn close() {
    if let Some(window) = with(|open| open.window) {
        // SAFETY: the window belongs to this thread, and nothing is borrowed while it goes.
        unsafe { DestroyWindow(window) };
    }
}

/// History changed.
pub fn refresh() {
    if with(|open| is_visible(open.window)) == Some(true) {
        load();
    }
}

/// `activate`: the keyboard goes there too. After a capture it stays where it is.
pub fn show(app: &Rc<dyn App>, activate: bool) {
    let window = with(|open| open.window).or_else(|| create(app));
    let Some(window) = window else { return };
    load();
    // SAFETY: the window belongs to this thread.
    unsafe {
        ShowWindow(window, if activate { SW_SHOWNORMAL } else { SW_SHOWNOACTIVATE });
        if activate {
            SetForegroundWindow(window);
        }
    }
}

fn load() {
    let Some((app, loaded, window)) = with(|open| (open.app.clone(), open.loaded.clone(), open.window as isize)) else { return };
    app.load(Box::new(move |answer| {
        *loaded.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(answer);
        // SAFETY: a window that is gone only makes this fail.
        unsafe { PostMessageW(window as HWND, LOADED, 0, 0) };
    }));
}

const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_CLIPCHILDREN;

fn create(app: &Rc<dyn App>) -> Option<HWND> {
    let monitor = Monitor::under_pointer()?;
    let scale = monitor.scale * app.ui_scale();
    let place = Recent::place(monitor.work, scale);
    let texts = app.texts();
    let title = crate::wide(&texts.translate("Recent captures"));
    let class = crate::wide("OddSnapRustRecent");
    // SAFETY: the texts live until the windows are made.
    let (owner, window, tip) = unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hIcon: LoadIconW(module, std::ptr::dangling()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let nothing = crate::wide("STATIC");
        let owner = CreateWindowExW(0, nothing.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), module, null());
        let at = place.place;
        let window =
            CreateWindowExW(WS_EX_TOPMOST, class.as_ptr(), title.as_ptr(), STYLE, at.x, at.y, at.w, at.h, owner, null_mut(), module, null());
        if window.is_null() {
            DestroyWindow(owner);
            return None;
        }
        let tip = CreateWindowExW(
            WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP, 0, 0, 0, 0, window, null_mut(), module, null(),
        );
        (owner, window, tip)
    };
    let look = screen::look(scale);
    let size = inside(window);
    let recent = FONTS.with_borrow_mut(|fonts| Recent::new(look, texts, size, fonts));
    let to = window as isize;
    // SAFETY: a window that is gone only makes this fail.
    let thumbnails = Thumbnails::new(app.pictures(), move |_| unsafe {
        PostMessageW(to as HWND, PICTURE, 0, 0);
    });
    OPEN.set(Some(Open {
        window, owner, tip, app: app.clone(), recent, shown: Picture::new(size.0, size.1), thumbnails, loaded: Arc::default(),
        least: place.least, widest: place.widest,
    }));
    colour(window, &look);
    // SAFETY: the text only has to live as long as the call.
    unsafe { SendMessageW(tip, TTM_ADDTOOLW, 0, &tool(window, Rect::EMPTY, &mut [0]) as *const _ as LPARAM) };
    Some(window)
}

fn inside(window: HWND) -> (i32, i32) {
    let mut area = RECT::default();
    // SAFETY: fills in the rectangle.
    unsafe { GetClientRect(window, &mut area) };
    (area.right.max(1), area.bottom.max(1))
}

/// The bar with the title looks like the rest.
fn colour(window: HWND, look: &Look) {
    let (dark, s) = (u32::from(look.text.r > 128), look.surface);
    let title = u32::from(s.b) << 16 | u32::from(s.g) << 8 | u32::from(s.r);
    for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, dark), (DWMWA_CAPTION_COLOR, title)] {
        // SAFETY: both values are four bytes. Windows 10 knows no colours and says no.
        unsafe { DwmSetWindowAttribute(window, what as u32, (&raw const value).cast(), 4) };
    }
}

fn tool(window: HWND, area: Rect, text: &mut [u16]) -> TTTOOLINFOW {
    // SAFETY: all of it can be zero.
    let mut tool: TTTOOLINFOW = unsafe { std::mem::zeroed() };
    tool.cbSize = size_of::<TTTOOLINFOW>() as u32;
    (tool.uFlags, tool.hwnd, tool.uId, tool.lpszText) = (TTF_SUBCLASS, window, 1, text.as_mut_ptr());
    tool.rect = RECT { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() };
    tool
}

/// What the button under the pointer does. A row says it all itself.
fn show_tip() {
    let Some((window, tip, area, text)) = with(|open| {
        let hit = open.recent.hovered().filter(|hit| !matches!(hit, Hit::Row(_) | Hit::New | Hit::History));
        (open.window, open.tip, hit.map_or(Rect::EMPTY, |hit| open.recent.area_of(hit)), hit.map_or(String::new(), |hit| open.recent.tip(hit)))
    }) else {
        return;
    };
    let mut text = crate::wide(&text);
    let tool = tool(window, area, &mut text);
    // SAFETY: the tip copies the text.
    unsafe {
        SendMessageW(tip, TTM_POP, 0, 0);
        SendMessageW(tip, TTM_UPDATETIPTEXTW, 0, &tool as *const _ as LPARAM);
        SendMessageW(tip, TTM_NEWTOOLRECTW, 0, &tool as *const _ as LPARAM);
    }
}

fn draw_again() {
    if let Some(window) = with(|open| open.window) {
        screen::invalidate(window, Rect::EMPTY);
    }
}

fn loaded() {
    with(|open| {
        let answer = open.loaded.lock().unwrap_or_else(|broken| broken.into_inner()).take();
        match answer {
            Some(Ok(entries)) => open.recent.set_entries(&entries, &WindowsDates),
            Some(Err(why)) => open.recent.set_error("Could not load recent captures", &why),
            None => return,
        }
        pictures(open);
    });
    draw_again();
}

/// Takes what is there and asks for the others.
fn pictures(open: &mut Open) {
    for entry in open.recent.wanted() {
        if let Some(small) = open.thumbnails.get(&entry) {
            open.recent.set_picture(&entry, &small);
        }
    }
    open.thumbnails.want(open.recent.wanted());
}

fn run_if_any(action: Option<RecentAction>) {
    if let Some(action) = action {
        run(action);
    }
}

fn run(action: RecentAction) {
    let Some((window, app, look)) = with(|open| (open.window, open.app.clone(), screen::look(scale_of(open.window, &*open.app)))) else { return };
    let texts = app.texts();
    match action {
        RecentAction::Close => close(),
        RecentAction::AskCapture(area) => {
            let items = [("Screenshot", "rect"), ("Record", "_record")].map(|(text, tool)| (texts.translate(text).into_owned(), tool));
            let list: Vec<_> = items.iter().enumerate().map(|(i, (text, _))| menu::Item { id: i + 1, text: text.clone(), ..Default::default() }).collect();
            if let Some(chosen) = ask(window, &list, area, &look) {
                app.act(RecentAction::Capture(items[chosen - 1].1));
            }
        }
        RecentAction::AskMore(entry, area) => {
            let (list, actions) = flat(&Recent::menu(&entry, &texts));
            if let Some(chosen) = ask(window, &list, area, &look) {
                run(RecentAction::Do(actions[chosen - 1], entry));
            }
        }
        RecentAction::Do(action, entry) => {
            let act = {
                let (app, entry) = (app.clone(), entry.clone());
                move || {
                    let result = app.run(action, &entry);
                    with(|open| match result {
                        Ok(()) if matches!(action, Action::CopyCapture | Action::CopyPath) => open.recent.copied(),
                        Ok(()) => {}
                        Err(why) => open.recent.set_error(&why, ""),
                    });
                    draw_again();
                }
            };
            if action == Action::Delete { app.confirm(window, Recent::ask_delete(&entry, &texts), Box::new(act)) } else { act() }
        }
        other => app.act(other),
    }
}

/// The menus of Windows in `menu.rs` have no second level, so what is in one says so itself.
fn flat(menu: &[Menu]) -> (Vec<menu::Item>, Vec<Action>) {
    let (mut list, mut actions) = (Vec::new(), Vec::new());
    let mut add = |text: String, action| {
        actions.push(action);
        menu::Item { id: actions.len(), text, ..Default::default() }
    };
    for one in menu {
        match one {
            Menu::Item(item) => list.push(add(item.label.clone(), item.action)),
            Menu::Under(label, items) => list.extend(items.iter().map(|item| add(format!("{label} \u{203a} {}", item.label), item.action))),
            Menu::Line => list.push(menu::Item::default()),
        }
    }
    (list, actions)
}

/// Below a button, or at the pointer.
fn ask(window: HWND, list: &[menu::Item], area: Rect, look: &Look) -> Option<usize> {
    let mut at = POINT { x: if area.is_empty() { area.x } else { area.right() }, y: area.bottom() };
    // SAFETY: changes the point.
    unsafe { ClientToScreen(window, &mut at) };
    menu::show(window, list, Point { x: at.x, y: at.y }, if area.is_empty() { TPM_LEFTALIGN } else { TPM_RIGHTALIGN }, look)
}

fn scale_of(window: HWND, app: &dyn App) -> f32 {
    // SAFETY: only asks about a window.
    unsafe { GetDpiForWindow(window) as f32 / 96.0 * app.ui_scale() }
}

/// After another monitor, theme, size or language.
fn follow() {
    let window = with(|open| {
        let look = screen::look(scale_of(open.window, &*open.app));
        FONTS.with_borrow_mut(|fonts| open.recent.set_look(look, open.app.texts(), fonts));
        colour(open.window, &look);
        pictures(open);
        open.window
    });
    if let Some(window) = window {
        screen::invalidate(window, Rect::EMPTY);
    }
}

fn paint(window: HWND) {
    // SAFETY: what was begun is ended, and the picture lives until then.
    unsafe {
        let mut paint = std::mem::zeroed();
        let dc = BeginPaint(window, &mut paint);
        with(|open| {
            let Some(shown) = &mut open.shown else { return };
            ICONS.with_borrow_mut(|icons| FONTS.with_borrow_mut(|fonts| open.recent.draw(shown.pixels_mut(), icons, fonts)));
            screen::show(shown, dc, Rect::new(0, 0, shown.width, shown.height));
        });
        EndPaint(window, &paint);
    }
}

/// Until the button of the mouse is up. Others only ever get a copy.
fn drag_out(entry: &Entry) {
    let path = Path::new(&entry.path);
    if !path.exists() {
        with(|open| open.recent.missing());
    } else if let Err(why) = drag::start(path, None) {
        with(|open| open.recent.set_error(&why, ""));
    }
    draw_again();
}

fn key_of(key: u16) -> Option<Key> {
    // SAFETY: only reads which keys are down.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    Some(match key {
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_RETURN | VK_SPACE => Key::Enter,
        VK_DELETE => Key::Delete,
        VK_ESCAPE => Key::Escape,
        VK_TAB => Key::Tab { back: down(VK_SHIFT) },
        VK_C if down(VK_CONTROL) => Key::Copy,
        _ => return None,
    })
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
    match message {
        WM_PAINT => paint(window),
        WM_ERASEBKGND => return 1,
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            with(|open| {
                let size = inside(window);
                open.recent.set_size(size);
                open.shown = Picture::new(size.0, size.1);
            });
            draw_again();
        }
        WM_GETMINMAXINFO => {
            with(|open| {
                let limits = &mut *(l as *mut MINMAXINFO);
                limits.ptMinTrackSize = POINT { x: open.least.0, y: open.least.1 };
                limits.ptMaxTrackSize.x = open.widest;
            });
        }
        WM_DPICHANGED => {
            let to = &*(l as *const RECT);
            SetWindowPos(window, null_mut(), to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
            follow();
        }
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => follow(),
        // It is not in the taskbar, so it goes away and comes back from the tray.
        WM_SYSCOMMAND if w & 0xFFF0 == SC_MINIMIZE as usize => {
            ShowWindow(window, SW_HIDE);
        }
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
            TrackMouseEvent(&mut track);
            if with(|open| open.recent.pointer_moved(Some(p))) == Some(true) {
                show_tip();
                draw_again();
            }
            if let Some(entry) = with(|open| open.recent.drag(p)).flatten() {
                ReleaseCapture();
                drag_out(&entry);
            }
        }
        WM_MOUSELEAVE => {
            with(|open| open.recent.pointer_moved(None));
            draw_again();
        }
        WM_LBUTTONDOWN => {
            SetCapture(window);
            with(|open| open.recent.pointer_pressed(p));
            draw_again();
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let action = with(|open| open.recent.pointer_released(p)).flatten();
            draw_again();
            run_if_any(action);
        }
        WM_LBUTTONDBLCLK => {
            run_if_any(with(|open| open.recent.double_click(p)).flatten());
        }
        WM_RBUTTONUP => {
            let action = with(|open| open.recent.right_click(p)).flatten();
            draw_again();
            run_if_any(action);
        }
        WM_MOUSEWHEEL => {
            let turned = i32::from((w >> 16) as i16);
            with(|open| open.recent.scroll_by(-turned * open.recent.area_of(Hit::Row(0)).h / WHEEL_DELTA as i32));
            draw_again();
        }
        WM_KEYDOWN => {
            let Some(key) = key_of(w as u16) else { return 0 };
            let action = with(|open| open.recent.key(key)).flatten();
            draw_again();
            run_if_any(action);
        }
        // For the key that opens a menu.
        WM_CONTEXTMENU if l == -1 => {
            let action = with(|open| {
                let i = open.recent.rows().iter().position(|e| Some(e) == open.recent.selected())?;
                Some(RecentAction::AskMore(open.recent.rows()[i].clone(), open.recent.area_of(Hit::More(i))))
            });
            run_if_any(action.flatten());
        }
        LOADED => loaded(),
        PICTURE => {
            with(pictures);
            draw_again();
        }
        WM_DESTROY => {
            let open = OPEN.with(|open| open.try_borrow_mut().ok()?.take());
            if let Some(open) = open {
                // Not at once: this window still belongs to it.
                PostMessageW(open.owner, WM_CLOSE, 0, 0);
            }
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::image::Image;
    use oddsnap_core::look::Color;
    use oddsnap_history::{Kind, Moment};
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_menu_without_levels_keeps_its_actions() {
        let entry = made_up(0, Kind::Image);
        let (list, actions) = flat(&Recent::menu(&entry, &Texts::new("en", "en")));
        let of = |text: &str| list.iter().find(|item| item.text == text).map(|item| actions[item.id - 1]);
        assert_eq!((of("Copy"), of("Delete")), (Some(Action::CopyCapture), Some(Action::Delete)));
        assert_eq!(of("Open in \u{203a} Claude"), Some(Action::OpenIn(oddsnap_gallery::Ai::Claude)));
    }

    fn made_up(i: usize, kind: Kind) -> Arc<Entry> {
        let name = ["Quarterly report.png", "Screenshot 2026-07-30 at the very long meeting with everyone.png", "Recording.mp4", "Party.gif", "Sticker.png"][i % 5];
        Arc::new(Entry {
            file_name: name.into(), path: format!("C:\\made up\\{i}"), captured_at: Moment::local(SystemTime::now() - Duration::from_secs(i as u64 * 5000)),
            width: 640, height: 480, size: 2048, kind, upload_url: None, upload_provider: None, upload_error: None,
        })
    }

    /// Writes pictures of the window to look at, into the folder in ODDSNAP_PICTURES.
    #[test]
    fn draws_the_window_into_a_picture() {
        let entries: Vec<_> = (0..12).map(|i| made_up(i, if i % 5 == 2 { Kind::Video } else { Kind::Image })).collect();
        let mut fonts = WindowsFonts::default();
        for (name, dark, scale, code, size, count) in [
            ("dark", true, 1.0, "en", (384, 600), 12), ("light-150", false, 1.5, "de", (580, 900), 12), ("arabic", true, 1.25, "ar", (480, 500), 12),
            ("empty", false, 1.0, "en", (384, 320), 0),
        ] {
            let look = Look::new(dark, if dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 95, 184) }, scale);
            let mut recent = Recent::new(look, Rc::new(Texts::new(code, "en")), size, &mut fonts);
            recent.set_entries(&entries[..count], &WindowsDates);
            for (i, entry) in recent.wanted().iter().enumerate().filter(|(i, _)| *i != 3) {
                let pixels = (0..320 * 180).map(|n| 0xFF00_0000 | ((n % 320 * 255 / 320) << 16) | ((n / 320) << 8) | (i as u32 * 25)).collect();
                recent.set_picture(entry, &Image { pixels, width: 320, height: 180 });
            }
            let hovered = recent.area_of(Hit::Copy(2));
            recent.pointer_moved(Some(Point { x: hovered.x + 5, y: hovered.y + 5 }));
            if name == "light-150" {
                recent.key(Key::Down);
            }
            let mut pixels = vec![0; (size.0 * size.1) as usize];
            recent.draw(&mut pixels, &mut IconCache::default(), &mut fonts);
            assert!(pixels.iter().all(|p| p >> 24 == 255));
            if let Some(folder) = std::env::var_os("ODDSNAP_PICTURES") {
                std::fs::write(Path::new(&folder).join(format!("{name}.png")), Image { pixels, width: size.0, height: size.1 }.png().unwrap()).unwrap();
            }
        }
    }
}
