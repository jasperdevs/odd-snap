//! The small windows: `oddsnap-panels` says what is in them, and this draws it with the controls of Windows.

use crate::bindings::*;
use crate::dialogs;
use crate::filter;
use crate::keys::{is_modifier, modifiers, SHIFT};
use crate::look::{self, stay_flat, Look};
use crate::motion::{self, Held};
use crate::page::{own_picture, quoted};
use crate::window::{colour, free_area, host, kept_inside, pointed_at, wide, Hosted};
use crate::xaml::{boxed, find, focus, load, on_click, reported, set_text, show, Room};
use oddsnap_core::image::Image as Picture;
use oddsnap_panels::{Control as Shown, Event, Field, Panel, Part, Press, View};
use std::cell::{Cell, OnceCell, RefCell};
use std::fmt::Write;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::Instant;
use windows_core::{interface, IUnknown, IUnknown_Vtbl, Interface, Ref, Result, HRESULT, HSTRING};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN, VK_SNAPSHOT, VK_TAB};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TICK: usize = 1;
/// Another window came to the front. By now it is known whether it stays there.
const LEFT: u32 = WM_APP;
/// Another timer, from when it has the keyboard for the first time.
const SETTLE: usize = 2;
const SETTLES: u32 = 60;
/// So often it is looked whether the first text box really got the keyboard. Now and then XAML takes it away again.
const LOOKS: u8 = 10;
/// Around all that is in it.
const EDGE: i32 = 24;

/// `robuffer.h`. It is in no metadata.
#[interface("905a0fef-bc53-11df-8c49-001e4fc686da")]
unsafe trait Bytes: IUnknown {
    fn start(&self, bytes: *mut *mut u8) -> HRESULT;
}

pub struct Small {
    /// The name of the window. There is only one of each.
    pub id: &'static str,
    pub panel: Rc<dyn Panel>,
    pub is_right_to_left: bool,
    /// What a shortcut says while it waits, in the language of the user.
    pub press_keys: String,
    /// The size for everything of OddSnap, 1 is normal.
    pub scale: f64,
    /// `None` follows Windows.
    pub dark: Option<bool>,
}

struct Window {
    start: Small,
    handle: HWND,
    inside: HWND,
    source: DesktopWindowXamlSource,
    hosted: Hosted,
    root: OnceCell<FrameworkElement>,
    room: OnceCell<Room>,
    /// What the page shows now, in `root`. Its controls are only found from here: it was loaded on its own.
    whole: RefCell<Option<FrameworkElement>>,
    /// What the controls show now. A control that says something else was changed by the user.
    shown: RefCell<View>,
    opened: Instant,
    look: Cell<Look>,
    is_still: Cell<bool>,
    /// What Windows moves in the controls, while it should not.
    held: Held,
    /// As it was asked for, or less when the monitor is too small for that.
    scale: Cell<f64>,
    is_right_to_left: Cell<bool>,
    press_keys: RefCell<String>,
    wanted_scale: Cell<f64>,
    hearing: RefCell<Option<(&'static str, ContentControl)>>,
    /// The first text box gets the keyboard as soon as the window has it.
    is_new: Cell<bool>,
    looks: Cell<u8>,
    picture: RefCell<Option<(WriteableBitmap, i32, i32)>>,
}

thread_local! {
    static OPEN: RefCell<Vec<Rc<Window>>> = const { RefCell::new(Vec::new()) };
}

fn get(is_it: impl Fn(&Window) -> bool) -> Option<Rc<Window>> {
    OPEN.with_borrow(|open| open.iter().find(|window| is_it(window)).cloned())
}

/// For what the controls call: they never keep the window alive.
fn with(id: &'static str, run: impl FnOnce(&Window) -> Result<()>) -> Result<()> {
    get(|window| window.start.id == id).map_or(Ok(()), |window| run(&window))
}

/// Shows it, or brings the one that is open to the front.
pub fn open(start: Small) -> Result<()> {
    if let Some(window) = get(|window| window.start.id == start.id) {
        // SAFETY: the window is open.
        unsafe { SetForegroundWindow(window.handle) };
        return Ok(());
    }
    let view = start.panel.view();
    let (id, quiet) = (start.id, view.is_in_corner);
    let look = Look::now(start.dark);
    // SAFETY: the texts live until the calls are done, and the class is only made once.
    let handle = unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let class = wide("OddSnapSmall");
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hIcon: LoadIconW(instance, std::ptr::dangling()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let style = if view.smallest.is_some() { WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX } else { WS_CAPTION | WS_SYSMENU };
        let more = if view.stays_on_top { WS_EX_TOPMOST } else { 0 } | if quiet { WS_EX_TOOLWINDOW } else { 0 };
        let title = wide(&view.title);
        let (x, y) = pointed_at();
        let handle = CreateWindowExW(
            more, class.as_ptr(), title.as_ptr(), style | WS_CLIPCHILDREN, x, y, 1, 1, null_mut(), null_mut(),
            instance, null(),
        );
        if handle.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        handle
    };
    let made = Window::new(start, handle, look).and_then(|window| {
        OPEN.with_borrow_mut(|open| open.push(window.clone()));
        window.build(view)?;
        window.place()
    });
    if let Err(error) = made {
        // SAFETY: it was just made.
        unsafe { DestroyWindow(handle) };
        return Err(error);
    }
    crate::window::leave_out(handle);
    crate::window::hide_icon(handle);
    with(id, |window| {
        window.is_new.set(!quiet);
        Ok(())
    })?;
    crate::appear::once_drawn(handle);
    // SAFETY: the window is open.
    unsafe {
        ShowWindow(handle, if quiet { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL });
        if !quiet {
            SetForegroundWindow(handle);
        }
    }
    with(id, |window| {
        window.tick()?;
        // The window is there, also when this fails.
        if let Some(why) = (!quiet).then(|| window.focus_first()).and_then(Result::err) {
            eprintln!("{id}: nothing has the keyboard: {why}");
        }
        Ok(())
    })
}

/// Without asking.
pub fn close(id: &str) {
    if let Some(window) = get(|window| window.start.id == id) {
        // SAFETY: the window is open.
        unsafe { DestroyWindow(window.handle) };
    }
}

pub fn handle(id: &str) -> Option<isize> {
    get(|window| window.start.id == id).map(|window| window.handle as isize)
}

pub(crate) fn all() -> Vec<HWND> {
    OPEN.with_borrow(|open| open.iter().map(|window| window.handle).collect())
}

/// Shows what is different now.
pub fn refresh(id: &'static str) {
    reported(with(id, |window| {
        window.fill()?;
        window.tick()
    }));
}

/// The language or the size for everything of OddSnap is another one. Everything that is open is made again.
pub fn restyle_all(is_right_to_left: bool, press_keys: &str, scale: f64) {
    for window in OPEN.with_borrow(Clone::clone) {
        let view = window.start.panel.view();
        // SAFETY: the window is open.
        unsafe { SetWindowTextW(window.handle, wide(&view.title).as_ptr()) };
        window.is_right_to_left.set(is_right_to_left);
        window.press_keys.replace(press_keys.to_owned());
        let is_resized = window.wanted_scale.replace(scale) != scale;
        reported(window.build(view).and_then(|()| if is_resized { window.place() } else { window.fit() }).and_then(|()| window.focus_first()));
    }
}

/// The fonts are others now.
pub(crate) fn build_all() {
    for window in OPEN.with_borrow(Clone::clone) {
        reported(window.build(window.start.panel.view()).and_then(|()| window.fit()));
    }
}

/// Whether things move can have changed.
pub(crate) fn hold_still_all() {
    OPEN.with_borrow(Clone::clone).iter().for_each(|window| reported(window.hold_still()));
}

/// Asks in this window. `then` comes after a yes to all. Each is a title, a text, yes and no.
pub fn ask(id: &'static str, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() + 'static) {
    reported(with(id, |window| {
        dialogs::ask(window.root(), questions, danger, move || {
            then();
            Ok(())
        })
    }));
}

pub fn takes(message: &MSG) -> bool {
    // SAFETY: only compares windows.
    let is_in = |window: &Window| unsafe { message.hwnd == window.handle || IsChild(window.handle, message.hwnd) != 0 };
    let Some(window) = get(is_in) else { return false };
    let mut taken = 0;
    // SAFETY: both live until the call is done.
    let _ = unsafe { window.hosted.takes(message, &mut taken) };
    // As a character, Tab would make Windows beep.
    taken != 0 || message.message == WM_CHAR && message.wParam == 9
}

/// For a shortcut that the app has taken from Windows. False when nobody waits for one.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    let Some(window) = get(|window| window.hearing.borrow().is_some()) else { return false };
    reported(window.heard_all(modifiers, key));
    true
}

unsafe extern "system" fn on_message(handle: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let window = get(|window| window.handle == handle);
    // SAFETY: Windows gives what belongs to each message, and the window is open.
    unsafe {
        match (message, window) {
            (WM_GETMINMAXINFO, Some(window)) => {
                if let Some((width, height)) = window.shown.borrow().smallest {
                    let size = window.outside(width, height);
                    (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: size.0, y: size.1 };
                }
            }
            (WM_DPICHANGED, Some(window)) => {
                let to = &*(l as *const RECT);
                SetWindowPos(handle, null_mut(), to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
                reported(window.show_picture());
            }
            (WM_SIZE, Some(window)) => reported(window.fit()),
            (WM_SETFOCUS, Some(window)) => {
                SetFocus(window.inside);
                if window.is_new.take() {
                    window.looks.set(LOOKS);
                    SetTimer(handle, SETTLE, 1, None);
                }
            }
            (WM_TIMER, Some(window)) if w == SETTLE => {
                let left = window.looks.get().saturating_sub(1);
                window.looks.set(left);
                match left {
                    0 => KillTimer(handle, SETTLE),
                    _ => SetTimer(handle, SETTLE, SETTLES, None) as i32,
                };
                if GetForegroundWindow() == handle {
                    reported(window.focus_first());
                }
                return 0;
            }
            (WM_ACTIVATE, Some(_)) if w & 0xFFFF == WA_INACTIVE as usize => {
                reported(look::close_list());
                PostMessageW(handle, LEFT, 0, 0);
            }
            (LEFT, Some(window)) => {
                if GetForegroundWindow() != handle && IsIconic(handle) == 0 {
                    window.tell("", Event::Left);
                }
                return 0;
            }
            (WM_TIMER, Some(window)) if w == TICK => {
                reported(window.fill().and_then(|()| window.tick()));
                return 0;
            }
            (WM_ERASEBKGND, Some(window)) => {
                let mut area = RECT::default();
                GetClientRect(handle, &mut area);
                let brush = CreateSolidBrush(window.look.get().back());
                FillRect(w as HDC, &area, brush);
                DeleteObject(brush);
                return 1;
            }
            (WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED, Some(window)) => {
                reported(crate::look::fix_accent());
                let new = Look::now(window.start.dark);
                if window.look.replace(new) != new {
                    reported(colour(handle, window.root(), new));
                }
                reported(window.hold_still());
            }
            // The app decides, and then calls `close`.
            (WM_CLOSE, Some(window)) => {
                window.tell("", Event::Closing);
                return 0;
            }
            (WM_DESTROY, Some(window)) => {
                OPEN.with_borrow_mut(|open| open.retain(|other| other.handle != handle));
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

impl Window {
    fn new(start: Small, handle: HWND, look: Look) -> Result<Rc<Self>> {
        let (inside, source, hosted) = host(handle)?;
        let (scale, is_right_to_left, press_keys) = (start.scale, start.is_right_to_left, start.press_keys.clone());
        Ok(Rc::new(Self {
            start,
            handle,
            inside,
            source,
            hosted,
            root: OnceCell::new(),
            room: OnceCell::new(),
            whole: RefCell::default(),
            shown: RefCell::default(),
            scale: Cell::new(scale),
            wanted_scale: Cell::new(scale),
            is_right_to_left: Cell::new(is_right_to_left),
            press_keys: RefCell::new(press_keys),
            opened: Instant::now(),
            look: Cell::new(look),
            is_still: Cell::new(false),
            held: Held::default(),
            hearing: RefCell::new(None),
            is_new: Cell::new(false),
            looks: Cell::new(0),
            picture: RefCell::new(None),
        }))
    }

    /// What everything is in. It stays when the page changes.
    fn root(&self) -> &FrameworkElement {
        self.root.get().expect("it is made before the window is shown")
    }

    fn whole(&self) -> FrameworkElement {
        self.whole.borrow().clone().expect("it is made before the window is shown")
    }

    fn hold_still(&self) -> Result<()> {
        let is_still = motion::is_off();
        match self.root.get() {
            Some(root) if self.is_still.replace(is_still) != is_still => if is_still { self.held.hold(root) } else { self.held.let_go() },
            _ => Ok(()),
        }
    }

    /// Tells the app, and shows what became of it. The app can close the window meanwhile.
    fn tell(&self, id: &str, event: Event) {
        self.shown.borrow_mut().was_used(id, &event);
        self.start.panel.event(id, event);
        refresh(self.start.id);
    }

    fn dots(&self) -> f64 {
        // SAFETY: the window is open.
        f64::from(unsafe { GetDpiForWindow(self.handle) }) / 96.0 * self.scale.get()
    }

    /// How large the window is around this much room.
    fn outside(&self, width: i32, height: i32) -> (i32, i32) {
        let dots = self.dots();
        let mut area = RECT { left: 0, top: 0, right: (f64::from(width) * dots) as i32, bottom: (f64::from(height) * dots) as i32 };
        // SAFETY: the window is open.
        unsafe {
            let style = |which| GetWindowLongPtrW(self.handle, which) as u32;
            AdjustWindowRectExForDpi(&mut area, style(GWL_STYLE), 0, style(GWL_EXSTYLE), GetDpiForWindow(self.handle));
        }
        (area.right - area.left, area.bottom - area.top)
    }

    /// In the middle of its monitor or in the corner, as large as it wants to be.
    fn place(&self) -> Result<()> {
        let (width, height, in_corner) = {
            let view = self.shown.borrow();
            (view.width, view.height, view.is_in_corner)
        };
        let free = free_area(self.handle);
        let height = match height {
            Some(height) => height,
            None => {
                let root = self.root();
                root.SetWidth(f64::from(width))?;
                root.SetHeight(f64::NAN)?;
                root.Measure(Size { Width: width as f32, Height: f32::INFINITY })?;
                root.DesiredSize()?.Height.ceil() as i32
            }
        };
        let dots = self.dots() / self.scale.get();
        self.scale.set(scale_that_fits(self.wanted_scale.get(), dots, height, free.bottom - free.top));
        let (width, height) = self.outside(width, height);
        let edge = (16.0 * self.dots()) as i32;
        let at = if in_corner {
            (free.right - width - edge, free.bottom - height - edge)
        } else {
            (free.left + (free.right - free.left - width) / 2, free.top + (free.bottom - free.top - height) / 2)
        };
        let (left, width) = kept_inside(at.0, width, (free.left, free.right), dots);
        let (top, height) = kept_inside(at.1, height, (free.top, free.bottom), dots);
        // SAFETY: the window is open.
        unsafe { SetWindowPos(self.handle, null_mut(), left, top, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
        self.fit()
    }

    fn fit(&self) -> Result<()> {
        let mut area = RECT::default();
        // SAFETY: both windows are open.
        unsafe {
            GetClientRect(self.handle, &mut area);
            SetWindowPos(self.inside, null_mut(), 0, 0, area.right, area.bottom, SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let Some(room) = self.room.get() else { return Ok(()) };
        let scale = self.scale.get();
        let size = |dotted: i32| f64::from(dotted) / self.dots() * scale;
        room.fit(size(area.right), size(area.bottom), scale)
    }

    /// Everything of a page.
    fn build(&self, view: View) -> Result<()> {
        if self.hearing.take().is_some() {
            crate::keys::listens(false);
        }
        self.picture.replace(None);
        let whole: FrameworkElement = load(&write_view(&view))?;
        self.held.forget();
        self.is_still.set(motion::is_off());
        self.held.hold(&whole)?;
        if self.root.get().is_none() {
            let root: FrameworkElement = load("<Grid Background=\"{ThemeResource WindowFill}\"/>")?;
            let _ = self.root.set(root);
            colour(self.handle, self.root(), self.look.get())?;
            let room = Room::new()?;
            room.hold(self.root())?;
            self.source.SetContent(&room.canvas)?;
            let _ = self.room.set(room);
            let id = self.start.id;
            if view.moves_anywhere {
                moves(self.root(), id)?;
            }
            // What a control has no use for.
            self.root().KeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
                let key = key.ok()?;
                let pressed = key.Key()?.0 as u16;
                if key.Handled()? || pressed != VK_ESCAPE && pressed != VK_RETURN {
                    return Ok(());
                }
                key.SetHandled(true)?;
                reported(with(id, |window| {
                    let main = window.shown.borrow().buttons.iter().find(|button| button.is_main && !button.is_off).map(|button| button.id);
                    match main {
                        _ if pressed == VK_ESCAPE && window.shown.borrow().moves_anywhere => {} // The setup is not left by accident.
                        _ if pressed == VK_ESCAPE => window.tell("", Event::Closing),
                        Some(main) => window.tell(main, Event::Pressed),
                        None => {}
                    }
                    Ok(())
                }));
                Ok(())
            }))?;
        }
        let is_turned = self.is_right_to_left.get() && !view.is_left_to_right;
        self.root().SetFlowDirection(if is_turned { FlowDirection::RightToLeft } else { FlowDirection::LeftToRight })?;
        let children = self.root().cast::<crate::bindings::Panel>()?.Children()?;
        children.Clear()?;
        children.Append(&whole.cast::<UIElement>()?)?;
        self.whole.replace(Some(whole.clone()));
        if view.moves_anywhere {
            // What scrolls keeps every press for itself, so it has to be heard inside of that.
            if let Ok(page) = find::<FrameworkElement>(&whole, "held") {
                moves(&page, self.start.id)?;
            }
        }
        // Lists tell what they are filled with while that happens. Compared with what was there before, it would look like a
        // choice of the user, and this would start again without an end.
        self.shown.replace(view.clone());
        // Not the texts and switches: the controls are made with nothing in them, and `show_part` fills all of them.
        for (name, part) in parts(&view) {
            self.wire(&whole, &name, part)?;
            show_part(None, &whole, &name, None, part)?;
        }
        for button in &view.buttons {
            self.press(&whole, button.id)?;
            show_button(&whole, None, button)?;
        }
        set_text(&find(&whole, "note")?, &view.note)?;
        self.show_picture()
    }

    /// Only what is different.
    fn fill(&self) -> Result<()> {
        let view = self.start.panel.view();
        if view.page != self.shown.borrow().page || parts(&view).len() != parts(&self.shown.borrow()).len() {
            let (old, new) = (self.shown.borrow().page, view.page);
            self.build(view)?;
            if new != old {
                motion::slide(&find::<FrameworkElement>(&self.whole(), "page")?, if new > old { motion::From::End } else { motion::From::Start })?;
            }
            return self.focus_first();
        }
        let old = self.shown.replace(view.clone());
        let root = &self.whole();
        let hearing = self.hearing.borrow().as_ref().map(|(id, _)| *id);
        for ((name, part), (_, was)) in parts(&view).iter().zip(parts(&old)) {
            if *part != was {
                show_part(hearing, root, name, Some(was), part)?;
            }
        }
        for (button, was) in view.buttons.iter().zip(&old.buttons) {
            if button != was {
                show_button(root, Some(was), button)?;
            }
        }
        if view.note != old.note {
            set_text(&find(root, "note")?, &view.note)?;
        }
        self.show_picture()
    }

    /// Comes back when something moves or counts by itself.
    fn tick(&self) -> Result<()> {
        // SAFETY: the window is open.
        unsafe {
            match self.start.panel.changes_in(self.opened.elapsed().as_secs_f64()) {
                Some(seconds) => SetTimer(self.handle, TICK, (seconds * 1000.0).max(10.0) as u32, None),
                None => KillTimer(self.handle, TICK) as usize,
            };
        }
        Ok(())
    }

    fn focus_first(&self) -> Result<()> {
        let first = {
            let view = self.shown.borrow();
            let field = parts(&view).into_iter().find(|(_, part)| matches!(part, Part::Field(_) | Part::Short { .. })).map(|(name, _)| name);
            field.or_else(|| view.buttons.iter().find(|button| button.is_main).map(|button| button.id.to_owned()))
        };
        self.root().UpdateLayout()?;
        let Some(name) = first else { return Ok(()) };
        let control: Control = find(&self.whole(), &name)?;
        if control.FocusState()? != FocusState::Unfocused {
            return Ok(());
        }
        focus(&control)?;
        // Below a long text one goes on writing at its end.
        if let Some((text, true)) = control.cast::<TextBox>().ok().map(|text| (text.clone(), text.AcceptsReturn().unwrap_or(false))) {
            text.SetSelectionStart(text.Text()?.len() as i32)?;
        }
        Ok(())
    }

    fn show_picture(&self) -> Result<()> {
        let view = self.shown.borrow();
        let Some((name, _)) = parts(&view).into_iter().find(|(_, part)| matches!(part, Part::Picture(_))) else { return Ok(()) };
        let width = f64::from(view.width - 2 * EDGE) * self.dots();
        let Some(picture) = self.start.panel.picture(width as i32, self.opened.elapsed().as_secs_f64()) else { return Ok(()) };
        let mut kept = self.picture.borrow_mut();
        if kept.as_ref().is_none_or(|(_, width, height)| (*width, *height) != (picture.width, picture.height)) {
            let bitmap = WriteableBitmap::CreateInstanceWithDimensions(picture.width, picture.height)?;
            find::<Image>(&self.whole(), &name)?.SetSource(&bitmap.cast::<ImageSource>()?)?;
            *kept = Some((bitmap, picture.width, picture.height));
        }
        let (bitmap, ..) = kept.as_ref().expect("it was just made");
        put(&picture, bitmap)
    }

    fn press(&self, root: &FrameworkElement, id: &'static str) -> Result<()> {
        let window = self.start.id;
        on_click(&find(root, id)?, move |_| {
            with(window, |window| {
                window.tell(id, Event::Pressed);
                Ok(())
            })
        })
    }

    /// What the controls of a part tell. They are named after its id.
    fn wire(&self, root: &FrameworkElement, name: &str, part: &Part) -> Result<()> {
        match part {
            Part::Row { id, control, .. } => self.wire_control(root, id, control),
            Part::Line(items) => items.iter().try_for_each(|item| self.wire_control(root, item.id, &item.control)),
            Part::Link { id, .. } | Part::Step { id, .. } => self.press(root, id),
            Part::Presets(all) => all.iter().try_for_each(|button| self.press(root, button.id)),
            Part::Field(Field { id, is_read_only: false, .. }) | Part::Short { id, .. } => {
                let (window, id, name) = (self.start.id, *id, name.to_owned());
                find::<TextBox>(root, &name)?.TextChanged(&TextChangedEventHandler::new(move |sender: Ref<windows_core::IInspectable>, _| {
                    // Half of an emoji: the other half comes next, and writing this back would lose both.
                    let Ok(text) = String::from_utf16(&sender.ok()?.cast::<TextBox>()?.Text()?) else { return Ok(()) };
                    reported(with(window, |window| {
                        let was = parts(&window.shown.borrow()).into_iter().find(|(other, _)| *other == name).map(|(_, part)| part.clone());
                        if !matches!(was, Some(Part::Field(Field { text: was, .. }) | Part::Short { text: was, .. }) if as_control(&was) == text) {
                            window.tell(id, Event::Typed(text.replace('\r', "\r\n")));
                        }
                        Ok(())
                    }));
                    Ok(())
                }))?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn wire_control(&self, root: &FrameworkElement, id: &'static str, control: &Shown) -> Result<()> {
        let window = self.start.id;
        match control {
            Shown::Button { .. } => self.press(root, id),
            Shown::Switch(_) => {
                let switch = find::<ToggleSwitch>(root, id)?;
                crate::xaml::count_every_click(&switch)?;
                switch.Toggled(&crate::xaml::routed(move |sender| {
                    let on = sender.cast::<ToggleSwitch>()?.IsOn()?;
                    with(window, |window| {
                        if !matches!(window.shows(id), Some(Shown::Switch(was)) if was == on) {
                            window.tell(id, Event::Switched(on));
                        }
                        Ok(())
                    })
                }))?;
                Ok(())
            }
            Shown::Languages { .. } => filter::listen(
                root,
                id.to_owned(),
                move || {
                    let window = get(|other| other.start.id == window)?;
                    let Some(Shown::Languages { items, codes, .. }) = window.shows(id) else { return None };
                    Some((window.whole(), items.into_iter().zip(codes.into_iter().map(str::to_owned)).collect()))
                },
                move |place| {
                    with(window, |window| {
                        window.tell(id, Event::Chosen(place));
                        Ok(())
                    })
                },
            ),
            Shown::Choice { .. } => {
                stay_flat(&find(root, id)?)?;
                find::<Selector>(root, id)?.SelectionChanged(&SelectionChangedEventHandler::new(move |sender, _| {
                    let index = sender.ok()?.cast::<Selector>()?.SelectedIndex()?;
                    reported(with(window, |window| {
                        let same = matches!(window.shows(id), Some(Shown::Choice { chosen, .. }) if chosen as i32 == index);
                        if index >= 0 && !same {
                            window.tell(id, Event::Chosen(index as usize));
                        }
                        Ok(())
                    }));
                    Ok(())
                }))?;
                Ok(())
            }
            Shown::Shortcut(_) => {
                let button: ButtonBase = find(root, id)?;
                on_click(&button, move |button| {
                    with(window, |window| {
                        window.stop_hearing()?;
                        let button: ContentControl = button.cast()?;
                        crate::window::show_keys(&button, &window.press_keys.borrow())?;
                        window.hearing.replace(Some((id, button)));
                        crate::keys::listens(true);
                        Ok(())
                    })
                })?;
                button.PreviewKeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
                    let key = key.ok()?;
                    let mut mine = false;
                    reported(with(window, |window| {
                        mine = window.heard(key.Key()?.0 as u16)?;
                        Ok(())
                    }));
                    key.SetHandled(mine)
                }))?;
                // Windows only tells that this key goes up.
                button.PreviewKeyUp(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
                    if key.ok()?.Key()?.0 as u16 == VK_SNAPSHOT {
                        reported(with(window, |window| window.heard(VK_SNAPSHOT).map(drop)));
                    }
                    Ok(())
                }))?;
                button.LostFocus(&crate::xaml::routed(move |_| with(window, Window::stop_hearing)))?;
                Ok(())
            }
        }
    }

    /// The control with this id, as it is shown now.
    fn shows(&self, id: &str) -> Option<Shown> {
        parts(&self.shown.borrow()).into_iter().find_map(|(_, part)| match part {
            Part::Row { id: other, control, .. } if *other == id => Some(control.clone()),
            Part::Line(items) => items.iter().find(|item| item.id == id).map(|item| item.control.clone()),
            _ => None,
        })
    }

    fn stop_hearing(&self) -> Result<()> {
        match self.hearing.take() {
            Some((id, button)) => {
                crate::keys::listens(false);
                match self.shows(id) {
                    Some(Shown::Shortcut(keys)) => crate::window::show_keys(&button, &keys),
                    _ => Ok(()),
                }
            }
            None => Ok(()),
        }
    }

    /// False when nobody waits for a key.
    fn heard(&self, key: u16) -> Result<bool> {
        if self.hearing.borrow().is_none() {
            return Ok(false);
        }
        let modifiers = modifiers();
        if is_modifier(key) {
            return Ok(true);
        }
        if key == VK_TAB && modifiers & !SHIFT == 0 {
            self.stop_hearing()?;
            return Ok(false);
        }
        if key == VK_ESCAPE {
            self.stop_hearing()?;
        } else {
            self.heard_all(modifiers, u32::from(key))?;
        }
        Ok(true)
    }

    fn heard_all(&self, modifiers: u32, key: u32) -> Result<()> {
        let id = self.hearing.borrow().as_ref().map(|(id, _)| *id);
        self.stop_hearing()?;
        if let Some(id) = id {
            self.tell(id, Event::Keys(modifiers, key));
        }
        Ok(())
    }
}

fn put(picture: &Picture, bitmap: &WriteableBitmap) -> Result<()> {
    let bytes: Bytes = bitmap.PixelBuffer()?.cast()?;
    let mut to = null_mut();
    // SAFETY: the buffer has four bytes for each of its pixels, and it is as large as the picture. Nothing in the
    // picture is see-through, so its colors are as Windows wants them.
    unsafe {
        bytes.start(&mut to).ok()?;
        std::ptr::copy_nonoverlapping(picture.pixels.as_ptr().cast(), to, picture.pixels.len() * 4);
    }
    bitmap.Invalidate()
}

/// Less than the scale of the user when the window would be higher than its monitor, but never less than normal.
fn scale_that_fits(wanted: f64, dots: f64, height: i32, free: i32) -> f64 {
    const AROUND: f64 = 56.0;
    let most = (f64::from(free) / dots - AROUND) / f64::from(height.max(1));
    if wanted > 1.0 { most.clamp(1.0, wanted) } else { wanted }
}

/// All parts in their order, also those inside of others, and the name of each.
fn parts(view: &View) -> Vec<(String, &Part)> {
    fn add<'a>(all: &'a [Part], into: &mut Vec<(String, &'a Part)>) {
        for part in all {
            into.push((format!("n{}", into.len()), part));
            if let Part::Middle(inner) = part {
                add(inner, into);
            }
        }
    }
    let mut into = Vec::new();
    add(&view.body, &mut into);
    into
}

/// A field ends its lines with this.
fn as_control(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

fn show_button(root: &FrameworkElement, was: Option<&Press>, button: &Press) -> Result<()> {
    let element: ContentControl = find(root, button.id)?;
    if was.is_none_or(|was| was.label != button.label) {
        element.SetContent(&boxed(&button.label)?)?;
    }
    if was.is_none_or(|was| was.is_off != button.is_off) {
        element.cast::<Control>()?.SetIsEnabled(!button.is_off)?;
    }
    show(&element, !button.is_hidden)
}

fn show_part(hearing: Option<&str>, root: &FrameworkElement, name: &str, was: Option<&Part>, part: &Part) -> Result<()> {
    match part {
        Part::Text(text) | Part::Heading(text) | Part::Title(text) | Part::Quiet(text) => set_text(&find(root, name)?, text),
        Part::Small(text) => {
            show(&find::<UIElement>(root, name)?, !text.is_empty())?;
            set_text(&find(root, name)?, text)
        }
        Part::Row { id, help, control, .. } => {
            if let Ok(block) = find::<TextBlock>(root, &format!("{name}help")) {
                show(&block, !help.is_empty())?;
                set_text(&block, help)?;
            }
            let was = if let Some(Part::Row { control, .. }) = was { Some(control) } else { None };
            show_control(hearing, root, id, was, control)
        }
        Part::Line(items) => {
            for (i, item) in items.iter().enumerate() {
                let was = if let Some(Part::Line(items)) = was { items.get(i) } else { None };
                show_control(hearing, root, item.id, was.map(|was| &was.control), &item.control)?;
                if was.is_none_or(|was| was.is_enabled != item.is_enabled) {
                    find::<Control>(root, item.id)?.SetIsEnabled(item.is_enabled)?;
                }
            }
            Ok(())
        }
        Part::Field(field) => {
            let text: TextBox = find(root, name)?;
            let new = as_control(&field.text);
            // Not while someone writes: then it already has the text, and the cursor would jump.
            if text.Text()? != *new {
                text.SetText(&HSTRING::from(new))?;
            }
            let status: TextBlock = find(root, &format!("{name}status"))?;
            show(&status, !field.status.is_empty())?;
            set_text(&status, &field.status)?;
            show(&find::<UIElement>(root, &format!("{name}busy"))?, field.is_busy)
        }
        Part::Presets(all) => {
            let was = if let Some(Part::Presets(was)) = was { &was[..] } else { &[] };
            all.iter().enumerate().try_for_each(|(i, button)| show_button(root, was.get(i), button))
        }
        Part::Short { text, is_enabled, .. } => {
            let field: TextBox = find(root, name)?;
            if field.Text()? != **text {
                field.SetText(&HSTRING::from(text))?;
            }
            field.cast::<Control>()?.SetIsEnabled(*is_enabled)
        }
        Part::Link { id, label } => find::<ContentControl>(root, id)?.SetContent(&boxed(label)?),
        Part::Step { is_marked, .. } => {
            for (end, shown) in [("on", *is_marked), ("back", *is_marked), ("off", !is_marked)] {
                show(&find::<UIElement>(root, &format!("{name}{end}"))?, shown)?;
            }
            Ok(())
        }
        // Their text is written with them and stays.
        Part::Logo | Part::Middle(_) | Part::Notes(..) | Part::Picture(_) => Ok(()),
    }
}

fn show_control(hearing: Option<&str>, root: &FrameworkElement, id: &str, was: Option<&Shown>, control: &Shown) -> Result<()> {
    if was == Some(control) {
        return Ok(());
    }
    match control {
        Shown::Switch(on) => find::<ToggleSwitch>(root, id)?.SetIsOn(*on),
        Shown::Languages { items, chosen, .. } => {
            filter::show_chosen(root, id, items.get(*chosen).map_or("", |item| item))
        }
        Shown::Choice { chosen, .. } => find::<Selector>(root, id)?.SetSelectedIndex(*chosen as i32),
        Shown::Button { label, .. } => find::<ContentControl>(root, id)?.SetContent(&boxed(label)?),
        Shown::Shortcut(keys) => {
            if hearing == Some(id) {
                return Ok(());
            }
            crate::window::show_keys(&find(root, id)?, keys)
        }
    }
}

/// Makes all controls of a view without a window and fills them, for tests. Gives how many have a name.
#[doc(hidden)]
pub fn try_view(view: &View) -> Result<usize> {
    crate::window::start_controls()?;
    let whole: FrameworkElement = load(&write_view(view))?;
    let mut found = 0;
    for (name, part) in parts(view) {
        let ids: Vec<&str> = match part {
            Part::Row { id, .. } | Part::Link { id, .. } | Part::Step { id, .. } => vec![id],
            Part::Line(items) => items.iter().map(|item| item.id).collect(),
            Part::Presets(all) => all.iter().map(|button| button.id).collect(),
            Part::Logo | Part::Middle(_) | Part::Notes(..) => Vec::new(),
            _ => vec![&name],
        };
        for id in ids {
            find::<UIElement>(&whole, id)?;
            found += 1;
        }
        show_part(None, &whole, &name, None, part)?;
    }
    for button in &view.buttons {
        show_button(&whole, None, button)?;
    }
    whole.Measure(Size { Width: view.width as f32, Height: f32::INFINITY })?;
    Ok(found)
}

/// Moves the window where it is pressed, except on a control. Not the way of Windows, as if the bar at the top was held:
/// that waits for messages of the mouse, and XAML gets those of pointers.
fn moves(on: &FrameworkElement, id: &'static str) -> Result<()> {
    thread_local! {
        /// From the pointer to the corner of the window, while it is held.
        static GRIP: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    }
    on.PointerPressed(&PointerEventHandler::new(move |pressed, pointer: Ref<PointerRoutedEventArgs>| {
        let pointer = pointer.ok()?;
        let is_left = pointer.GetCurrentPoint(None::<&UIElement>)?.Properties()?.IsLeftButtonPressed()?;
        if !is_left || pointer.Handled()? {
            return Ok(());
        }
        pointer.SetHandled(true)?;
        reported(with(id, |window| {
            let (mut at, mut area) = (POINT { x: 0, y: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
            // SAFETY: the window is open.
            unsafe {
                GetCursorPos(&mut at);
                GetWindowRect(window.handle, &mut area);
            }
            GRIP.set(Some((area.left - at.x, area.top - at.y)));
            Ok(())
        }));
        pressed.ok()?.cast::<UIElement>()?.CapturePointer(&pointer.Pointer()?)?;
        Ok(())
    }))?;
    on.PointerMoved(&PointerEventHandler::new(move |_, _| {
        let Some((x, y)) = GRIP.get() else { return Ok(()) };
        reported(with(id, |window| {
            let mut at = POINT { x: 0, y: 0 };
            // SAFETY: the window is open.
            unsafe {
                GetCursorPos(&mut at);
                SetWindowPos(window.handle, null_mut(), at.x + x, at.y + y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            Ok(())
        }));
        Ok(())
    }))?;
    on.PointerReleased(&PointerEventHandler::new(move |released, _| {
        GRIP.set(None);
        released.ok()?.cast::<UIElement>()?.ReleasePointerCaptures()
    }))?;
    on.PointerCaptureLost(&PointerEventHandler::new(move |_, _| {
        GRIP.set(None);
        Ok(())
    }))?;
    Ok(())
}

fn write_view(view: &View) -> String {
    let mut names = 0..;
    let grows = view.body.iter().any(|part| matches!(part, Part::Field(Field { grows: true, .. })));
    let in_middle = matches!(view.body[..], [Part::Middle(_)]);
    let mut body = String::new();
    let mut rows = String::new();
    for (row, part) in view.body.iter().enumerate() {
        let height = if matches!(part, Part::Field(Field { grows: true, .. })) { "*" } else { "Auto" };
        write!(rows, "<RowDefinition Height=\"{height}\"/>").unwrap();
        write!(body, "<Grid Grid.Row=\"{row}\">").unwrap();
        write_part(part, false, &mut names, &mut body);
        body += "</Grid>";
    }
    let inner = if in_middle {
        format!("<Grid VerticalAlignment=\"Center\" Margin=\"{EDGE}\">{body}</Grid>")
    } else {
        let fixed = view.height.is_none() || grows;
        let bottom = if fixed { 0 } else { 16 };
        let grid = format!("<Grid x:Name=\"held\" Background=\"Transparent\" Margin=\"{EDGE},16,{EDGE},{bottom}\"><Grid.RowDefinitions>{rows}</Grid.RowDefinitions>{body}</Grid>");
        if fixed { grid } else { format!("<ScrollViewer VerticalScrollBarVisibility=\"Auto\">{grid}</ScrollViewer>") }
    };
    let mut dots = String::new();
    if let Some((page, all)) = view.dots {
        for i in 0..all {
            let opacity = if i == page { "1" } else { "0.35" };
            write!(dots, "<Ellipse Width=\"8\" Height=\"8\" Opacity=\"{opacity}\" Fill=\"{{ThemeResource TextFirst}}\"/>").unwrap();
        }
    }
    let mut buttons = String::new();
    for button in &view.buttons {
        let style = if button.is_main { " Style=\"{StaticResource MainButton}\"" } else { "" };
        write!(buttons, "<Button x:Name=\"{}\" MinWidth=\"96\"{style}/>", button.id).unwrap();
    }
    format!(
        "<Grid><Grid.RowDefinitions><RowDefinition/><RowDefinition Height=\"Auto\"/></Grid.RowDefinitions><Grid x:Name=\"page\">{inner}</Grid>\
         <Grid Grid.Row=\"1\" Margin=\"{EDGE},16,{EDGE},20\"><Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition Width=\"Auto\"/>\
         </Grid.ColumnDefinitions><StackPanel Orientation=\"Horizontal\" Spacing=\"8\" VerticalAlignment=\"Center\">{dots}\
         <TextBlock x:Name=\"note\" Style=\"{{StaticResource Small}}\" TextWrapping=\"NoWrap\"/></StackPanel>\
         <StackPanel Grid.Column=\"1\" Orientation=\"Horizontal\" Spacing=\"8\">{buttons}</StackPanel></Grid></Grid>"
    )
}

fn logo(width: i32, height: i32, margin: &str) -> String {
    format!(
        "<Viewbox Width=\"{width}\" Height=\"{height}\" HorizontalAlignment=\"Left\" Margin=\"{margin}\">\
         <Path Width=\"40\" Height=\"36\" Fill=\"{{ThemeResource LogoFill}}\" Data=\"{}\"/></Viewbox>",
        oddsnap_pages::LOGO
    )
}

fn write_control(id: &str, name: &str, control: &Shown) -> String {
    let name = quoted(name);
    match control {
        Shown::Languages { none, .. } => {
            filter::write(id, &format!("x:Name=\"{id}\" AutomationProperties.Name=\"{name}\""), none)
        }
        Shown::Switch(_) => format!("<ToggleSwitch x:Name=\"{id}\" AutomationProperties.Name=\"{name}\" OnContent=\"\" OffContent=\"\" IsDoubleTapEnabled=\"False\"/>"),
        Shown::Choice { items, .. } => {
            let items: String = items.iter().map(|item| format!("<ComboBoxItem Content=\"{}\"/>", quoted(item))).collect();
            format!(
                "<ComboBox x:Name=\"{id}\" AutomationProperties.Name=\"{name}\" MinWidth=\"160\" MaxDropDownHeight=\"320\" \
                 HorizontalAlignment=\"Stretch\">{items}</ComboBox>"
            )
        }
        Shown::Button { is_main, .. } => {
            let style = if *is_main { " Style=\"{StaticResource MainButton}\"" } else { "" };
            format!("<Button x:Name=\"{id}\" MinWidth=\"96\"{style}/>")
        }
        Shown::Shortcut(_) => {
            format!("<Button x:Name=\"{id}\" AutomationProperties.Name=\"{name}\" MinWidth=\"160\" FlowDirection=\"LeftToRight\"/>")
        }
    }
}

fn write_part(part: &Part, in_middle: bool, names: &mut std::ops::RangeFrom<usize>, out: &mut String) {
    let name = format!("n{}", names.next().unwrap());
    let middle = if in_middle { " TextAlignment=\"Center\" HorizontalAlignment=\"Center\"" } else { "" };
    let text = |style: &str, more: &str| format!("<TextBlock x:Name=\"{name}\" Style=\"{{StaticResource {style}}}\" {more}{middle}/>");
    *out += &match part {
        Part::Logo => logo(56, 48, "0,0,0,12"),
        Part::Text(_) => text("Text", "Margin=\"0,0,0,8\""),
        Part::Presets(all) => {
            let all: String = all.iter().map(|button| format!("<Button x:Name=\"{}\"/>", button.id)).collect();
            format!("<StackPanel Orientation=\"Horizontal\" Spacing=\"8\" Margin=\"0,0,0,8\">{all}</StackPanel>")
        }
        Part::Short { name: says, after, most, .. } => format!(
            "<StackPanel Orientation=\"Horizontal\" Spacing=\"8\" Margin=\"0,0,0,8\"><TextBox x:Name=\"{name}\" Width=\"96\" MaxLength=\"{most}\" \
             AutomationProperties.Name=\"{}\"/><TextBlock Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\" Text=\"{}\"/></StackPanel>",
            quoted(says),
            quoted(after)
        ),
        Part::Heading(_) => text("Title", "AutomationProperties.HeadingLevel=\"Level1\""),
        Part::Title(_) => format!(
            "<Grid Margin=\"0,0,0,16\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/><ColumnDefinition/></Grid.ColumnDefinitions>{}\
             <TextBlock Grid.Column=\"1\" x:Name=\"{name}\" Style=\"{{StaticResource Section}}\" FontSize=\"20\" VerticalAlignment=\"Center\" \
             AutomationProperties.HeadingLevel=\"Level1\"/></Grid>",
            logo(36, 32, "0,0,12,0")
        ),
        Part::Quiet(_) => text("Text", if in_middle { "Margin=\"0,12,0,8\" Opacity=\"0.8\"" } else { "Margin=\"0,4,0,20\" Opacity=\"0.8\"" }),
        Part::Small(_) => text("Small", "Margin=\"0,4,0,8\" AutomationProperties.LiveSetting=\"Polite\""),
        Part::Row { id, title, control, .. } if title.is_empty() => {
            format!("<Grid HorizontalAlignment=\"Center\" Margin=\"0,8,0,0\">{}</Grid>", write_control(id, "", control))
        }
        Part::Row { id, icon, title, control, .. } => {
            let icon = icon.map_or(String::new(), |icon| format!("<Grid Margin=\"0,0,16,0\">{}</Grid>", own_picture(icon, 16)));
            format!(
                "<Border Style=\"{{StaticResource Card}}\" MinHeight=\"56\"><Grid ColumnSpacing=\"12\"><Grid.ColumnDefinitions>\
                 <ColumnDefinition Width=\"Auto\"/><ColumnDefinition/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>{icon}\
                 <StackPanel Grid.Column=\"1\" VerticalAlignment=\"Center\"><TextBlock Style=\"{{StaticResource Text}}\" Text=\"{}\"/>\
                 <TextBlock x:Name=\"{name}help\" Style=\"{{StaticResource Small}}\" TextWrapping=\"NoWrap\" TextTrimming=\"CharacterEllipsis\"/>\
                 </StackPanel><Grid Grid.Column=\"2\" VerticalAlignment=\"Center\">{}</Grid></Grid></Border>",
                quoted(title),
                write_control(id, title, control)
            )
        }
        // Two in each line, all as wide as they can be.
        Part::Line(items) => {
            let rows = "<RowDefinition Height=\"Auto\"/>".repeat(items.len().div_ceil(2));
            let mut cells = String::new();
            for (i, item) in items.iter().enumerate() {
                let control = write_control(item.id, &item.name, &item.control);
                write!(cells, "<Grid Grid.Row=\"{}\" Grid.Column=\"{}\">{control}</Grid>", i / 2, i % 2).unwrap();
            }
            format!(
                "<Grid ColumnSpacing=\"8\" RowSpacing=\"8\" Margin=\"0,12,0,12\"><Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/>\
                 </Grid.ColumnDefinitions><Grid.RowDefinitions>{rows}</Grid.RowDefinitions>{cells}</Grid>"
            )
        }
        Part::Field(field) => {
            let most = if field.most > 0 { format!(" MaxHeight=\"{}\"", field.most) } else { String::new() };
            format!(
                "<Grid><TextBox x:Name=\"{name}\" AutomationProperties.Name=\"{}\" AcceptsReturn=\"True\" TextWrapping=\"Wrap\" IsReadOnly=\"{}\" \
                 IsSpellCheckEnabled=\"False\" MinHeight=\"{}\"{most} VerticalAlignment=\"Stretch\" TextAlignment=\"DetectFromContent\" \
                 ScrollViewer.VerticalScrollBarVisibility=\"Auto\"/>\
                 <TextBlock x:Name=\"{name}status\" Style=\"{{StaticResource Small}}\" Margin=\"16,0\" TextAlignment=\"Center\" \
                 VerticalAlignment=\"Center\" IsHitTestVisible=\"False\" AutomationProperties.LiveSetting=\"Polite\" Visibility=\"Collapsed\"/>\
                 <ProgressBar x:Name=\"{name}busy\" IsIndeterminate=\"True\" VerticalAlignment=\"Bottom\" Margin=\"8,0,8,4\" Visibility=\"Collapsed\"/></Grid>",
                quoted(&field.name),
                if field.is_read_only { "True" } else { "False" },
                field.least
            )
        }
        Part::Middle(all) => {
            let mut inner = String::new();
            for part in all {
                write_part(part, true, names, &mut inner);
            }
            format!("<StackPanel HorizontalAlignment=\"Center\">{inner}</StackPanel>")
        }
        Part::Notes(notes, most) => {
            let mut lines = String::new();
            for (i, note) in notes.iter().enumerate() {
                let words = quoted(&note.text);
                if note.is_heading {
                    let above = if i == 0 { 0 } else { 8 };
                    write!(
                        lines,
                        "<TextBlock Style=\"{{StaticResource Section}}\" Margin=\"0,{above},0,8\" AutomationProperties.HeadingLevel=\"Level2\" \
                         Text=\"{words}\"/>"
                    )
                    .unwrap();
                    continue;
                }
                let label = if note.label.is_empty() { String::new() } else { format!("<Run FontWeight=\"SemiBold\" Text=\"{} \"/>", quoted(&note.label)) };
                write!(
                    lines,
                    "<Grid Margin=\"0,0,0,8\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"16\"/><ColumnDefinition/></Grid.ColumnDefinitions>\
                     <TextBlock Style=\"{{StaticResource Text}}\" Text=\"\u{2022}\"/>\
                     <TextBlock Grid.Column=\"1\" Style=\"{{StaticResource Text}}\">{label}<Run Text=\"{words}\"/></TextBlock></Grid>"
                )
                .unwrap();
            }
            format!(
                "<ScrollViewer MaxHeight=\"{most}\" VerticalScrollBarVisibility=\"Auto\" FlowDirection=\"LeftToRight\">\
                 <StackPanel Margin=\"0,0,12,0\">{lines}</StackPanel></ScrollViewer>"
            )
        }
        Part::Link { id, .. } => format!("<HyperlinkButton x:Name=\"{id}\" Margin=\"0,8,0,0\"/>"),
        Part::Picture(says) => format!(
            "<Border CornerRadius=\"8\" Margin=\"0,0,0,12\" FlowDirection=\"LeftToRight\"><Image x:Name=\"{name}\" Stretch=\"Uniform\" \
             AutomationProperties.Name=\"{}\"/></Border>",
            quoted(says)
        ),
        Part::Step { id, number, title, text, .. } => {
            let badge = |end: &str, fill: &str, ink: &str| {
                format!(
                    "<Border x:Name=\"{name}{end}\" Width=\"24\" Height=\"24\" CornerRadius=\"12\" Margin=\"0,0,12,0\" VerticalAlignment=\"Center\" \
                     Background=\"{{ThemeResource {fill}}}\"><TextBlock Text=\"{number}\" FontSize=\"12\" FontWeight=\"SemiBold\" \
                     HorizontalAlignment=\"Center\" VerticalAlignment=\"Center\" Foreground=\"{{ThemeResource {ink}}}\"/></Border>"
                )
            };
            let (title, text) = (quoted(title), quoted(text));
            format!(
                "<Grid Margin=\"0,0,0,2\"><Border x:Name=\"{name}back\" CornerRadius=\"4\" Background=\"{{ThemeResource CardFill}}\"/>\
                 <Button x:Name=\"{id}\" Background=\"Transparent\" BorderBrush=\"Transparent\" HorizontalAlignment=\"Stretch\" \
                 HorizontalContentAlignment=\"Stretch\" Padding=\"12,4\" AutomationProperties.Name=\"{number}. {title}\" \
                 AutomationProperties.HelpText=\"{text}\"><Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/><ColumnDefinition/>\
                 </Grid.ColumnDefinitions><Grid>{}{}</Grid><StackPanel Grid.Column=\"1\"><TextBlock Style=\"{{StaticResource Text}}\" Text=\"{title}\"/>\
                 <TextBlock Style=\"{{StaticResource Small}}\" Text=\"{text}\"/></StackPanel></Grid></Button></Grid>",
                badge("on", "Accent", "AccentText"),
                badge("off", "CardFillPointerOver", "TextSecond")
            )
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_languages::Texts;
    use oddsnap_pages::{Usual, Values};
    use oddsnap_panels::{News, Note, Reading, Setup};

    #[test]
    fn a_large_scale_gives_way_to_a_small_monitor() {
        assert_eq!(scale_that_fits(1.4, 1.0, 400, 1040), 1.4);
        assert_eq!(scale_that_fits(1.4, 1.0, 600, 776), 1.2);
        assert_eq!(scale_that_fits(1.4, 2.0, 600, 1000), 1.0);
        assert_eq!(scale_that_fits(0.8, 1.0, 2000, 700), 0.8);
    }

    /// Every part gets one name, and in the same order as the parts are looked for later.
    #[test]
    fn all_parts_can_be_found_again() {
        let (texts, values) = (Texts::new("en", "en"), Values::new(Usual { folder: "C:\\".into(), portable: false }));
        let mut setup = Setup::default();
        let mut views = vec![
            Reading::new("a\"<b>".into(), &values, "en").view(&texts, 0.0),
            News(vec![Note { text: "{a} & b".into(), label: "New".into(), is_heading: false }]).view(&texts),
        ];
        for _ in 0..4 {
            views.push(setup.view(&values, &texts, 0.0, true));
            setup.event("next", Event::Pressed, 0.0);
        }
        for view in views {
            let xaml = write_view(&view);
            for (name, part) in parts(&view) {
                let quoted = format!("x:Name=\"{name}");
                let expected = !matches!(part, Part::Logo | Part::Middle(_) | Part::Notes(..) | Part::Link { .. } | Part::Presets(_))
                    && !matches!(part, Part::Line(_)) && !matches!(part, Part::Row { title, .. } if title.is_empty());
                assert_eq!(xaml.contains(&format!("{quoted}\"")) || xaml.contains(&format!("{quoted}help\"")) || xaml.contains(&format!("{quoted}on\"")), expected, "{name} {part:?}");
            }
            for button in &view.buttons {
                assert_eq!(xaml.matches(&format!("x:Name=\"{}\"", button.id)).count(), 1);
            }
            // As many ends as beginnings, so nothing was left open.
            let count = |what: &str| xaml.matches(what).count();
            assert_eq!(count("<") - count("</") - count("/>"), count("</"), "{xaml}");
        }
    }
}
