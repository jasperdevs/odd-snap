//! The windows of the previews. What they show and when comes from `oddsnap_core::preview`.

use crate::screen::{Monitor, Picture};
use crate::text::WindowsFonts;
use crate::{clipboard, drag, files, screen, share};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_core::message::{self, Message};
use oddsnap_core::preview::{self, Behavior, Position, Press, Preview, EDGE, STACK_GAP};
use oddsnap_core::preview_buttons::{Button, Buttons};
use oddsnap_core::settings::Settings;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::MK_LBUTTON;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Those that work already. The others stay hidden, so no button does nothing.
const WORKING: [Button; 17] = [
    Button::Edit,
    Button::Float,
    Button::Close,
    Button::Pin,
    Button::Save,
    Button::Copy,
    Button::Delete,
    Button::Folder,
    Button::CopyPath,
    Button::Upload,
    Button::Ai,
    Button::CopyText,
    Button::Pdf,
    Button::Share,
    Button::Office,
    Button::Print,
    Button::Smaller,
];

/// What the other buttons do comes from the app.
type Pressed = fn(HWND, Button, Rc<Image>, Option<PathBuf>);
/// Why something could not be dragged, in English, and its file.
type NotDragged = fn(&str, Option<PathBuf>);

struct Open {
    window: HWND,
    preview: Preview,
    /// None for a message.
    image: Option<Rc<Image>>,
    act: Option<Box<dyn FnOnce()>>,
    path: Option<PathBuf>,
    /// For dragging one that is not saved. It is made when someone points at it.
    temporary: Option<Rc<drag::TemporaryFile>>,
    /// The page that a click opens.
    link: Option<String>,
    shown: Picture,
    /// Where it stays, in pixels of the screen.
    home: Point,
    monitor: Monitor,
    position: Position,
    settings: Settings,
    /// Of a message.
    kind: Option<message::Kind>,
}

thread_local! {
    /// From the oldest to the newest. All but the last are pinned.
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    static PRESSED: Cell<Option<Pressed>> = const { Cell::new(None) };
    static NOT_DRAGGED: Cell<Option<NotDragged>> = const { Cell::new(None) };
    static ICONS: RefCell<IconCache> = RefCell::default();
    static FONTS: RefCell<WindowsFonts> = RefCell::default();
}

pub fn set_press(pressed: Pressed, not_dragged: NotDragged) {
    PRESSED.set(Some(pressed));
    NOT_DRAGGED.set(Some(not_dragged));
}

fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

pub fn animations_are_on() -> bool {
    let mut on = 1i32;
    // SAFETY: Windows writes one BOOL.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0) };
    on != 0
}

/// Shows a capture. The result is for `saved`, once its file is there.
pub fn show(image: Rc<Image>, settings: &Settings, pinned: bool) -> Option<HWND> {
    let monitor = Monitor::under_pointer()?;
    let (look, behavior) = usual(&monitor, settings);
    let preview = Preview::new(&image, &buttons(settings), look, behavior, pinned, now());
    open(preview, Some(image), None, monitor, look, settings)
}

/// With a title and more text under it. Both are in the language of the user.
pub fn show_titled(image: Rc<Image>, text: (&str, &str), settings: &Settings, pinned: bool) -> Option<HWND> {
    let monitor = Monitor::under_pointer()?;
    let (look, behavior) = usual(&monitor, settings);
    let preview = FONTS.with_borrow_mut(|fonts| Preview::titled(&image, text, &buttons(settings), look, behavior, pinned, now(), fonts));
    open(preview, Some(image), None, monitor, look, settings)
}

fn buttons(settings: &Settings) -> Buttons {
    Buttons(settings.buttons.0.iter().copied().filter(|(b, _)| WORKING.contains(b) && (*b != Button::Share || share::is_supported())).collect())
}

fn usual(monitor: &Monitor, settings: &Settings) -> (Look, Behavior) {
    let behavior = Behavior {
        position: settings.preview_position,
        seconds: settings.preview_seconds,
        fade: settings.preview_fade,
        animations: settings.animations && animations_are_on(),
    };
    (screen::look(monitor.scale * settings.ui_scale), behavior)
}

/// Shows text in the same place. `act` runs when someone clicks its button.
pub fn tell(message: &Message, settings: &Settings, act: Option<Box<dyn FnOnce()>>) -> Option<HWND> {
    let monitor = Monitor::under_pointer()?;
    let (look, behavior) = usual(&monitor, settings);
    let can_close = settings.buttons.0.iter().any(|(button, _)| *button == Button::Close);
    let card = FONTS.with_borrow_mut(|fonts| ICONS.with_borrow_mut(|icons| message::draw(message, &look, fonts, icons, can_close)));
    let mut made = Preview::message(card, look, behavior, now());
    let (w, h) = made.size();
    // One message after another in the same window, so nothing moves while something counts down.
    let last = OPEN.with_borrow(|all| {
        all.last().filter(|o| o.kind == Some(message.kind) && shares_stack(o, &monitor, settings.preview_position)).map(|o| o.window)
    });
    if let (Some(window), Some(shown)) = (last, Picture::new(w, h)) {
        made.skip_entry();
        with(window, |open| (open.preview, open.shown, open.act, open.path) = (made, shown, act, None));
        stack(&monitor, settings.preview_position);
        return Some(window);
    }
    let window = open(made, None, act, monitor, look, settings)?;
    with(window, |open| open.kind = Some(message.kind));
    Some(window)
}

/// For a capture, so no message is in its way or in the picture.
pub fn close_messages() {
    close_where(|open| open.preview.is_message());
}

fn open(
    preview: Preview, image: Option<Rc<Image>>, act: Option<Box<dyn FnOnce()>>, monitor: Monitor, look: Look, settings: &Settings,
) -> Option<HWND> {
    let position = settings.preview_position;
    let (w, h) = preview.size();
    let shown = Picture::new(w, h)?;

    // Only one that is pinned stays when the next one comes.
    close_where(|open| !open.preview.is_pinned());
    let edge = look.px(EDGE);
    let same: Vec<(HWND, i32)> = OPEN.with_borrow(|all| {
        all.iter().filter(|o| shares_stack(o, &monitor, position)).map(|o| (o.window, o.preview.size().1)).collect()
    });
    let heights: Vec<i32> = same.iter().map(|(_, h)| *h).collect();
    let old = preview::too_many(&heights, h, monitor.work.h - edge * 2, look.px(STACK_GAP));
    close_where(|open| same[..old].iter().any(|(window, _)| *window == open.window));

    let class = crate::wide("OddSnapRustPreview");
    // SAFETY: the class name lives until the window is made.
    let window = unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        // It never takes the keyboard from what the user is doing.
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(style, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, w, h, null_mut(), null_mut(), module, null())
    };
    if window.is_null() {
        return None;
    }
    let open = Open {
        kind: None,
        window, preview, image, act, path: None, temporary: None, link: None, shown, home: Point::default(), monitor,
        position, settings: settings.clone(),
    };
    OPEN.with_borrow_mut(|all| all.push(open));
    stack(&monitor, position);
    // SAFETY: the window belongs to this thread.
    unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    Some(window)
}

/// The file of a preview is there, or it could not be saved. Then the preview stays: there is no other copy.
/// False when it was closed already.
pub fn saved(window: HWND, path: Option<PathBuf>) -> bool {
    let is_open = with(window, |open| {
        open.preview.set_has_file(path.is_some());
        open.preview.set_recording(path.as_deref().is_some_and(|path| oddsnap_pictures::save::format_of(path).is_none()));
        if path.is_none() {
            open.preview.set_pinned(true, now());
        }
        open.path = path;
        open.temporary = None;
    })
    .is_some();
    update(window);
    is_open
}

fn shares_stack(open: &Open, monitor: &Monitor, position: Position) -> bool {
    open.monitor.handle == monitor.handle && open.position == position && !open.preview.is_leaving()
}

/// Puts all previews of one corner above each other.
fn stack(monitor: &Monitor, position: Position) {
    let windows = OPEN.with_borrow_mut(|all| {
        let mut below = 0;
        let mut windows = Vec::new();
        for open in all.iter_mut().filter(|open| shares_stack(open, monitor, position)) {
            let (w, h) = open.preview.size();
            let scale = monitor.scale * open.settings.ui_scale;
            let px = |n: i32| (n as f32 * scale).round() as i32;
            open.home = preview::place(position, w, h, monitor.work, px(EDGE), below);
            let out = open.preview.way_out();
            let end = Rect::new(open.home.x + out.x, open.home.y + out.y, w, h);
            // It would slide over another screen, or over the previews before it.
            open.preview.way_out_is_clear = (out.y == 0 || below == 0) && !screen::is_on_a_monitor(end);
            below += h + px(STACK_GAP);
            windows.push(open.window);
        }
        windows
    });
    windows.into_iter().for_each(update);
}

fn close_where(which: impl Fn(&Open) -> bool) {
    let closed: Vec<Open> = OPEN.with_borrow_mut(|all| {
        let (closed, open) = std::mem::take(all).into_iter().partition(|o| which(o));
        *all = open;
        closed
    });
    for open in &closed {
        // SAFETY: the window belongs to this thread, and nothing is borrowed while it goes.
        unsafe { DestroyWindow(open.window) };
    }
    for open in &closed {
        stack(&open.monitor, open.position);
    }
}

fn with<T>(window: HWND, act: impl FnOnce(&mut Open) -> T) -> Option<T> {
    // Windows can send a message while another one is handled. That one is missed, which only costs a frame.
    OPEN.with(|all| all.try_borrow_mut().ok()?.iter_mut().find(|o| o.window == window).map(act))
}

/// Shows how it is now, and comes back when that changes.
fn update(window: HWND) {
    let gone = with(window, |open| {
        let now = now();
        let frame = open.preview.frame(now);
        ICONS.with_borrow_mut(|icons| open.preview.draw(open.shown.pixels_mut(), icons, now));
        let (w, h) = open.preview.size();
        let at = POINT { x: open.home.x + frame.offset.x, y: open.home.y + frame.offset.y };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (frame.opacity * 255.0 + 0.5) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the picture is as large as the window.
        unsafe {
            UpdateLayeredWindow(
                window, null_mut(), &at, &SIZE { cx: w, cy: h }, open.shown.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA,
            );
            match frame.again_in {
                Some(wait) => SetTimer(window, 1, (wait.ceil() as u32).max(10), None) as i32,
                None => KillTimer(window, 1),
            };
        }
        frame.gone
    });
    if gone == Some(true) {
        close_where(|open| open.window == window);
    }
}

fn press(window: HWND, what: Press) {
    if what == Press::Action {
        let act = with(window, |open| open.act.take()).flatten();
        close_where(|open| open.window == window);
        if let Some(act) = act {
            act();
        }
        return;
    }
    let Some((image, path, link)) = with(window, |open| (open.image.clone(), open.path.clone(), open.link.clone())) else { return };
    let close = || close(window);
    match what {
        Press::Picture if link.as_deref().is_some_and(files::open) => {}
        Press::Picture => match &path {
            Some(path) if path.exists() => files::show_in_folder(path),
            // Whoever listens says that it is gone.
            Some(_) => {
                if let (Some(pressed), Some(image)) = (PRESSED.get(), image) {
                    pressed(window, Button::Folder, image, path);
                }
            }
            None => {
                with(window, |open| open.preview.dismiss(now()));
            }
        },
        Press::Button(Button::Close) => close(),
        Press::Button(Button::Pin) => {
            with(window, |open| open.preview.toggle_pin(now()));
        }
        Press::Button(Button::Copy) => {
            let worked = image.is_some_and(|image| clipboard::copy(window, &image, path.as_deref().filter(|path| path.exists())));
            if worked && with(window, |open| open.settings.close_after_copy) == Some(true) {
                return close();
            }
            with(window, |open| open.preview.show_copied(worked, now()));
        }
        Press::Button(button) => {
            if let (Some(pressed), Some(image)) = (PRESSED.get(), image) {
                pressed(window, button, image, path);
            }
        }
        Press::Action => {}
    }
    update(window);
}

/// Whether it stays. Gives what it was before, or nothing when it is gone.
pub fn pin(window: HWND, pinned: bool) -> Option<bool> {
    let was = with(window, |open| {
        let was = open.preview.is_pinned();
        if was != pinned {
            open.preview.set_pinned(pinned, now());
        }
        was
    });
    update(window);
    was
}

/// Lets go of what is dragged, or gives it to an app. It waits until then.
fn drag(window: HWND) {
    let Some((image, path, temporary)) = with(window, |open| (open.image.clone(), open.path.clone(), open.temporary.clone())) else { return };
    // SAFETY: Windows takes the pointer itself now.
    unsafe { ReleaseCapture() };
    let made = temporary.filter(|_| path.is_none());
    let file = match (&path, &made) {
        (Some(path), _) if path.exists() => Ok(path.clone()),
        (Some(_), _) => Err("The saved file is no longer on disk.".into()),
        (None, Some(made)) => made.path(),
        (None, None) => Err("No preview file is available to drag.".into()),
    };
    let result = file.and_then(|file| drag::start(&file, image.as_deref()));
    let was_dropped = result == Ok(true);
    if let Some(made) = made.filter(|_| was_dropped) {
        made.was_dropped();
    }
    let mut pointer = POINT { x: 0, y: 0 };
    // SAFETY: Windows writes one point.
    unsafe { GetCursorPos(&mut pointer) };
    with(window, |open| {
        let (w, h) = open.preview.size();
        let is_over = Rect::new(open.home.x, open.home.y, w, h).contains(Point { x: pointer.x, y: pointer.y });
        open.preview.drag_ended(was_dropped, is_over, now());
    });
    update(window);
    if let (Err(why), Some(tell)) = (result, NOT_DRAGGED.get()) {
        tell(&why, path);
    }
}

/// Under this button, in pixels of the screen.
pub fn under(window: HWND, button: Button) -> Option<Point> {
    with(window, |open| open.preview.place_of(button).map(|place| Point { x: open.home.x + place.x, y: open.home.y + place.bottom() })).flatten()
}

pub fn is_open(window: HWND) -> bool {
    with(window, |_| ()).is_some()
}

pub fn dismiss(window: HWND) {
    with(window, |open| open.preview.dismiss(now()));
    update(window);
}

pub fn close(window: HWND) {
    close_where(|open| open.window == window);
}

/// A click opens this page from now on.
pub fn set_link(window: HWND, address: &str) {
    with(window, |open| open.link = Some(address.to_owned()));
}

/// Its picture goes into a page that was just opened: it is copied, and stays so it can be dragged there. False when it
/// is gone.
pub fn hand_over(window: HWND, address: &str) -> bool {
    let Some((image, path)) = with(window, |open| (open.image.clone(), open.path.clone())) else { return false };
    let Some(image) = image else { return false };
    let is_copied = clipboard::copy(window, &image, path.as_deref());
    with(window, |open| open.preview.show_copied(is_copied, now()));
    set_link(window, address);
    pin(window, true).is_some()
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = Point { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
    match message {
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
            TrackMouseEvent(&mut track);
            let starts = with(window, |open| {
                open.preview.pointer_moved(p, now());
                if let (None, None, Some(image)) = (&open.path, &open.temporary, &open.image) {
                    open.temporary = Some(Rc::new(drag::TemporaryFile::prepare(image)));
                }
                // Text without a file has nothing to give.
                w & MK_LBUTTON as usize != 0 && (open.image.is_some() || open.path.is_some()) && open.preview.starts_drag(p, now())
            });
            update(window);
            if starts == Some(true) {
                drag(window);
            }
        }
        WM_MOUSELEAVE => {
            with(window, |open| open.preview.pointer_left(now()));
            update(window);
        }
        WM_LBUTTONDOWN => {
            SetCapture(window);
            with(window, |open| open.preview.pointer_pressed(p));
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            if let Some(Some(what)) = with(window, |open| open.preview.pointer_released(p)) {
                press(window, what);
            }
        }
        WM_TIMER => update(window),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

/// For the test.
pub fn windows() -> Vec<(HWND, Rect, Vec<u32>)> {
    OPEN.with_borrow(|all| {
        all.iter().map(|o| {
            let (w, h) = o.preview.size();
            (o.window, Rect::new(o.home.x, o.home.y, w, h), o.shown.pixels().to_vec())
        }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::look::Color;

    /// Writes pictures to look at, without a window: `ODDSNAP_PICTURES` is the folder.
    #[test]
    #[ignore = "only for looking at"]
    fn how_it_looks() {
        let folder = PathBuf::from(std::env::var("ODDSNAP_PICTURES").unwrap());
        let pixels = (0..1280 * 720).map(|i| 0xFF00_0000 | (i % 1280 / 5) << 16 | (i / 1280 / 3) << 8 | 90).collect();
        let image = Image { pixels, width: 1280, height: 720 };
        let texts = [
            ("Video recorded", "File copied to clipboard"),
            ("AI Redirect Ready", "Opened ChatGPT. This toast is pinned so you can drag the image in or press Ctrl+V."),
            ("\u{5d4}\u{5e7}\u{5dc}\u{5d8}\u{5d4} \u{5e0}\u{5e9}\u{5de}\u{5e8}\u{5d4}", "\u{5d4}\u{5e7}\u{5d5}\u{5d1}\u{5e5} \u{5d4}\u{5d5}\u{5e2}\u{5ea}\u{5e7}"),
        ];
        for (i, text) in texts.into_iter().enumerate() {
            for (name, dark, scale) in [("dark", true, 1.0), ("light", false, 1.5)] {
                let look = Look::new(dark, Color::rgb(76, 194, 255), scale);
                let behavior = Behavior { position: Position::Right, seconds: 4.0, fade: None, animations: false };
                let buttons = Buttons(vec![]);
                let preview = Preview::titled(&image, text, &buttons, look, behavior, true, 0.0, &mut WindowsFonts::default());
                let (width, height) = preview.size();
                let mut pixels = vec![0; (width * height) as usize];
                preview.draw(&mut pixels, &mut IconCache::default(), 0.0);
                let png = Image { pixels, width, height }.png().unwrap();
                std::fs::write(folder.join(format!("titled {i} {name}.png")), png).unwrap();
            }
        }
    }
}
