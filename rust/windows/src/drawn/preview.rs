//! The windows of the previews. What they show and when comes from `oddsnap_core::preview`.

use super::temporary::TemporaryFile;
use super::tip::Tip;
use super::{fonts, monitor_under_pointer, put};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_core::message::{self, Message};
use oddsnap_core::preview::{self, Behavior, Position, Press, Preview, EDGE, STACK_GAP};
use oddsnap_core::preview_buttons::{Button, Buttons};
use oddsnap_core::settings::Settings;
use oddsnap_desktop::screen::Monitor;
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{clipboard, files, input, open_with, screen, Handle};
use oddsnap_editor::{Cursor, MouseButton};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

/// Its timers: a change that is due, the next picture while it moves, and its tip.
const CHANGE: usize = 1;
const FRAME: usize = 2;
const TIP: usize = 3;

/// What the other buttons do comes from the app.
type Pressed = fn(Handle, Button, Rc<Image>, Option<PathBuf>);
/// Why something could not be dragged, in English, and its file.
type NotDragged = fn(&str, Option<PathBuf>);

/// What it is made of, to make it again when the look or the buttons change.
enum Made {
    Picture,
    /// With text under it.
    Titled(String, String),
    Message(Box<Message>),
}

struct Open {
    window: Handle,
    preview: Preview,
    made: Made,
    /// What it was made with.
    look: Look,
    buttons: Buttons,
    /// None for a message.
    image: Option<Rc<Image>>,
    act: Option<Box<dyn FnOnce()>>,
    path: Option<PathBuf>,
    /// For dragging one that is not saved. It is made when someone points at it.
    temporary: Option<Rc<TemporaryFile>>,
    /// The page that a click opens.
    link: Option<String>,
    /// Where it stays, in pixels of the screen.
    home: Point,
    monitor: Monitor,
    position: Position,
    settings: Settings,
    tip: Tip,
    /// The left button is held.
    is_pressed: bool,
    /// The next one comes above it, and not in its place.
    outlasts_next: bool,
}

thread_local! {
    /// From the oldest to the newest. Nearly always all but the last are pinned.
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    static PRESSED: Cell<Option<Pressed>> = const { Cell::new(None) };
    static NOT_DRAGGED: Cell<Option<NotDragged>> = const { Cell::new(None) };
    static TRANSLATE: Cell<fn(&str) -> String> = const { Cell::new(str::to_owned) };
    static ICONS: RefCell<IconCache> = RefCell::default();
}

/// `translate` gets English.
pub fn set_press(pressed: Pressed, not_dragged: NotDragged, translate: fn(&str) -> String) {
    TRANSLATE.set(translate);
    PRESSED.set(Some(pressed));
    NOT_DRAGGED.set(Some(not_dragged));
}

fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// Shows a capture. The result is for `saved`, once its file is there.
pub fn show(image: Rc<Image>, settings: &Settings, pinned: bool) -> Option<Handle> {
    open(Made::Picture, Some(image), None, settings, pinned)
}

/// With a title and more text under it. Both are in the language of the user.
pub fn show_titled(image: Rc<Image>, (title, body): (&str, &str), settings: &Settings, pinned: bool) -> Option<Handle> {
    open(Made::Titled(title.into(), body.into()), Some(image), None, settings, pinned)
}

fn buttons(settings: &Settings) -> Buttons {
    Buttons(settings.buttons.0.iter().copied().filter(|(b, _)| *b != Button::Share || open_with::can_share()).collect())
}

fn usual(monitor: &Monitor, settings: &Settings) -> (Look, Behavior) {
    let behavior = Behavior {
        position: settings.preview_position,
        seconds: settings.preview_seconds,
        fade: settings.preview_fade,
        animations: settings.animations && !screen::reduces_motion(),
    };
    (screen::look(monitor.scale * settings.ui_scale), behavior)
}

impl Made {
    fn make(&self, image: Option<&Image>, buttons: &Buttons, look: Look, behavior: Behavior, pinned: bool) -> Option<Preview> {
        Some(match self {
            Made::Picture => Preview::new(image?, buttons, look, behavior, pinned, now()),
            Made::Titled(title, body) => {
                let image = image?;
                Preview::titled(image, (title, body), buttons, look, behavior, pinned, now(), &mut *fonts().borrow_mut())
            }
            Made::Message(message) => {
                let can_close = buttons.0.iter().any(|(button, _)| *button == Button::Close);
                let card = ICONS.with_borrow_mut(|icons| message::draw(message, &look, &mut *fonts().borrow_mut(), icons, can_close));
                Preview::message(card, look, behavior, now())
            }
        })
    }

    /// Whether another message can take its place in the same window.
    fn is_like(&self, new: &Message) -> bool {
        matches!(self, Made::Message(old) if old.kind == new.kind && old.is_only_text() && new.is_only_text())
    }
}

/// Shows text in the same place. `act` runs when someone clicks its button.
pub fn tell(message: &Message, settings: &Settings, act: Option<Box<dyn FnOnce()>>) -> Option<Handle> {
    let monitor = monitor_under_pointer()?;
    let made = Made::Message(Box::new(message.clone()));
    // One message after another in the same window, so nothing moves while something counts down.
    let last = OPEN.with_borrow(|all| {
        all.last().filter(|o| o.made.is_like(message) && shares_stack(o, &monitor, settings.preview_position)).map(|o| o.window)
    });
    let Some(window) = last else { return open(made, None, act, settings, false) };
    with(window, |open| {
        let (look, behavior) = usual(&open.monitor, settings);
        let buttons = buttons(settings);
        let mut preview = made.make(None, &buttons, look, behavior, false)?;
        preview.follow(&open.preview, now());
        (open.preview, open.made, open.look, open.buttons, open.settings) = (preview, made, look, buttons, settings.clone());
        (open.act, open.path) = (act, None);
        Some(())
    })??;
    stack(&monitor, settings.preview_position);
    Some(window)
}

/// The newest message says something else than what comes right after it, so both have to be seen.
pub fn keep_for_next() {
    OPEN.with_borrow_mut(|all| {
        if let Some(open) = all.last_mut() {
            open.outlasts_next = true;
        }
    });
}

/// For a capture, so no message is in its way or in the picture.
pub fn close_messages() {
    close_where(|open| open.preview.is_message());
}

fn open(made: Made, image: Option<Rc<Image>>, act: Option<Box<dyn FnOnce()>>, settings: &Settings, pinned: bool) -> Option<Handle> {
    let monitor = monitor_under_pointer()?;
    let (look, behavior) = usual(&monitor, settings);
    let buttons = buttons(settings);
    let preview = made.make(image.as_deref(), &buttons, look, behavior, pinned)?;
    let position = settings.preview_position;
    let (w, h) = preview.size();

    // Only one that is pinned stays when the next one comes.
    close_where(|open| !open.preview.is_pinned() && !open.outlasts_next);
    OPEN.with_borrow_mut(|all| all.iter_mut().for_each(|open| open.outlasts_next = false));
    let edge = look.px(EDGE);
    let same: Vec<(Handle, i32)> = OPEN.with_borrow(|all| {
        all.iter().filter(|o| shares_stack(o, &monitor, position)).map(|o| (o.window, o.preview.size().1)).collect()
    });
    let heights: Vec<i32> = same.iter().map(|(_, h)| *h).collect();
    let old = preview::too_many(&heights, h, monitor.work.h - edge * 2, look.px(STACK_GAP));
    close_where(|open| same[..old].iter().any(|(window, _)| *window == open.window));

    let start = Start { kind: Kind::Float, area: Rect::new(0, 0, w, h), blends: true, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false };
    let window = surface::open(start, Rc::new(hears))?;
    surface::set_cursor(window, Some(Cursor::Hand));
    let open = Open {
        window, preview, made, look, buttons, image, act, path: None, temporary: None, link: None, home: Point::default(),
        monitor, position, settings: settings.clone(), tip: Tip::default(), is_pressed: false, outlasts_next: false,
    };
    OPEN.with_borrow_mut(|all| all.push(open));
    stack(&monitor, position);
    // It never takes the keyboard from what the user is doing.
    surface::show(window, false);
    Some(window)
}

/// The file of a preview is there, or it could not be saved. Then the preview stays: there is no other copy.
/// False when it was closed already.
pub fn saved(window: Handle, path: Option<PathBuf>) -> bool {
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
    // Some buttons are only there with a file.
    describe(window);
    is_open
}

/// Those that are open follow new settings, light and dark, and other screens or sizes.
pub fn refresh(settings: Option<&Settings>) {
    let stacks = OPEN.with(|all| {
        let Ok(mut all) = all.try_borrow_mut() else { return Vec::new() };
        if all.is_empty() {
            return Vec::new();
        }
        let screens = screen::monitors();
        let mut stacks: Vec<(Monitor, Position)> = Vec::new();
        for open in all.iter_mut() {
            open.follow(settings, &screens);
            if stacks.iter().all(|(monitor, position)| (monitor.id, *position) != (open.monitor.id, open.position)) {
                stacks.push((open.monitor, open.position));
            }
        }
        stacks
    });
    for (monitor, position) in stacks {
        stack(&monitor, position);
    }
}

impl Open {
    fn follow(&mut self, settings: Option<&Settings>, screens: &[Monitor]) {
        if let Some(settings) = settings {
            self.settings = settings.clone();
        }
        if self.preview.is_leaving() || self.preview.is_dragged() {
            return;
        }
        // Another one when its own is gone.
        let screen = screens.iter().find(|screen| screen.id == self.monitor.id).copied().or_else(monitor_under_pointer);
        self.monitor = screen.unwrap_or(self.monitor);
        // It stays in its corner. Only the next one comes in another.
        let (look, behavior) = usual(&self.monitor, &self.settings);
        let behavior = Behavior { position: self.position, ..behavior };
        self.preview.set_behavior(behavior);
        let buttons = buttons(&self.settings);
        if (look, &buttons) == (self.look, &self.buttons) {
            return;
        }
        let Some(mut new) = self.made.make(self.image.as_deref(), &buttons, look, behavior, false) else { return };
        std::mem::swap(&mut new, &mut self.preview);
        self.preview.take_over(new);
        (self.look, self.buttons) = (look, buttons);
    }

    /// Some buttons need the file, which can be gone by now.
    fn look_for_file(&mut self) {
        self.preview.set_has_file(self.path.as_deref().is_some_and(Path::exists));
    }
}

/// The tip of what is under the pointer, and what screen readers say.
fn describe(window: Handle) {
    let parts = with(window, |open| {
        let translate = TRANSLATE.get();
        open.tip.want(window, TIP, open.preview.tip(&translate));
        open.preview.readable(&translate)
    });
    if let Some(parts) = parts {
        surface::set_readable(window, parts);
    }
}

fn shares_stack(open: &Open, monitor: &Monitor, position: Position) -> bool {
    open.monitor.id == monitor.id && open.position == position && !open.preview.is_leaving()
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
            let (all, work) = (monitor.area, monitor.work);
            open.preview.behind = match position {
                Position::Right => all.right() - work.right(),
                Position::Left => work.x - all.x,
                Position::TopLeft | Position::TopRight => work.y - all.y,
            };
            let out = open.preview.way_out();
            let end = Rect::new(open.home.x + out.x, open.home.y + out.y, w, h);
            // It would slide over another screen, or over the previews before it.
            open.preview.way_out_is_clear = (out.y == 0 || below == 0) && !screen::monitors().iter().any(|monitor| !monitor.area.intersect(end).is_empty());
            below += h + px(STACK_GAP);
            windows.push(open.window);
        }
        windows
    });
    for window in windows {
        update(window);
        describe(window);
    }
}

/// When OddSnap ends. While the process is ending it would be too late to clean up.
pub fn end() {
    OPEN.with_borrow(|all| all.iter().filter_map(|open| open.temporary.as_ref()).for_each(|file| file.end()));
    close_where(|_| true);
}

fn close_where(which: impl Fn(&Open) -> bool) {
    let closed: Vec<Open> = OPEN.with_borrow_mut(|all| {
        let (closed, open) = std::mem::take(all).into_iter().partition(|o| which(o));
        *all = open;
        closed
    });
    for open in &closed {
        // Nothing is borrowed while it goes.
        surface::close(open.window);
    }
    for open in &closed {
        stack(&open.monitor, open.position);
    }
}

fn with<T>(window: Handle, act: impl FnOnce(&mut Open) -> T) -> Option<T> {
    // The system can say something while something else is handled. That is missed, which only costs a picture.
    OPEN.with(|all| all.try_borrow_mut().ok()?.iter_mut().find(|o| o.window == window).map(act))
}

/// Shows how it is now, and comes back when that changes.
fn update(window: Handle) {
    let shown = with(window, |open| {
        let now = now();
        let frame = open.preview.frame(now);
        let (width, height) = open.preview.size();
        let mut picture = Image { pixels: vec![0; width as usize * height as usize], width, height };
        ICONS.with_borrow_mut(|icons| open.preview.draw(&mut picture.pixels, icons, now));
        (frame, Point { x: open.home.x + frame.offset.x, y: open.home.y + frame.offset.y }, picture, open.look, open.preview.glass())
    });
    let Some((frame, at, picture, look, (glass, solid))) = shown else { return };
    if frame.gone {
        return close(window);
    }
    surface::set_opacity(window, frame.opacity);
    surface::set_glass(window, &look, glass, &solid);
    put(window, at, &picture);
    match frame.again_in {
        Some(wait) if wait > 0.0 => surface::set_timer(window, CHANGE, (wait.ceil() as u32).max(10)),
        still => {
            surface::stop_timer(window, CHANGE);
            if still.is_some() {
                surface::next_frame(window, FRAME);
            }
        }
    }
}

fn press(window: Handle, what: Press) {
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
            let worked = image.is_some_and(|image| clipboard::copy(&image, path.as_deref().filter(|path| path.exists())).is_ok());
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
    describe(window);
}

/// Whether it stays. Gives what it was before, or nothing when it is gone.
pub fn pin(window: Handle, pinned: bool) -> Option<bool> {
    let was = with(window, |open| {
        let was = open.preview.is_pinned();
        if was != pinned {
            open.preview.set_pinned(pinned, now());
        }
        was
    });
    update(window);
    describe(window);
    was
}

/// Lets go of what is dragged, or gives it to an app. It waits until then.
fn drag(window: Handle) {
    let Some((image, path, temporary)) = with(window, |open| (open.image.clone(), open.path.clone(), open.temporary.clone())) else { return };
    let made = temporary.filter(|_| path.is_none());
    let file = match (&path, &made) {
        (Some(path), _) if path.exists() => Ok(path.clone()),
        (Some(_), _) => Err("The saved file is no longer on disk.".into()),
        (None, Some(made)) => made.path(),
        (None, None) => Err("No preview file is available to drag.".into()),
    };
    let result = file.and_then(|file| surface::drag(window, &file, image.as_deref()));
    let was_dropped = result == Ok(true);
    if let Some(made) = made.filter(|_| was_dropped) {
        made.was_dropped();
    }
    let pointer = input::pointer();
    with(window, |open| {
        let (w, h) = open.preview.size();
        let is_over = Rect::new(open.home.x, open.home.y, w, h).contains(pointer);
        open.preview.drag_ended(was_dropped, is_over, now());
    });
    update(window);
    if let (Err(why), Some(tell)) = (result, NOT_DRAGGED.get()) {
        tell(&why, path);
    }
}

/// Under this button, in pixels of the screen.
pub fn under(window: Handle, button: Button) -> Option<Point> {
    with(window, |open| open.preview.place_of(button).map(|place| Point { x: open.home.x + place.x, y: open.home.y + place.bottom() })).flatten()
}

pub fn is_open(window: Handle) -> bool {
    with(window, |_| ()).is_some()
}

pub fn dismiss(window: Handle) {
    with(window, |open| open.preview.dismiss(now()));
    update(window);
}

pub fn close(window: Handle) {
    close_where(|open| open.window == window);
}

/// A click opens this page from now on.
pub fn set_link(window: Handle, address: &str) {
    with(window, |open| open.link = Some(address.to_owned()));
}

/// Its picture goes into a page that was just opened: it is copied, and stays so it can be dragged there. False when it
/// is gone.
pub fn hand_over(window: Handle, address: &str) -> bool {
    let Some((image, path)) = with(window, |open| (open.image.clone(), open.path.clone())) else { return false };
    let Some(image) = image else { return false };
    let is_copied = clipboard::copy(&image, path.as_deref()).is_ok();
    with(window, |open| open.preview.show_copied(is_copied, now()));
    set_link(window, address);
    pin(window, true).is_some()
}

fn hears(window: Handle, input: Input) -> bool {
    match input {
        Input::Move { at, .. } => {
            let starts = with(window, |open| {
                if !open.preview.is_pointed_at() {
                    open.look_for_file();
                }
                open.preview.pointer_moved(at, now());
                if let (None, None, Some(image)) = (&open.path, &open.temporary, &open.image) {
                    open.temporary = Some(Rc::new(TemporaryFile::prepare(image)));
                }
                // Text without a file has nothing to give.
                let starts = open.is_pressed && (open.image.is_some() || open.path.is_some()) && open.preview.starts_drag(at, now());
                open.is_pressed &= !starts;
                starts
            });
            update(window);
            describe(window);
            if starts == Some(true) {
                drag(window);
            }
        }
        Input::Leave => {
            with(window, |open| open.preview.pointer_left(now()));
            update(window);
            describe(window);
        }
        // Only a screen reader puts the keyboard here.
        Input::Focus(has_it) => {
            with(window, |open| {
                if has_it {
                    open.look_for_file();
                    open.preview.move_focus(false, now());
                } else {
                    open.preview.focus_left(now());
                }
            });
            update(window);
            describe(window);
        }
        Input::Key { code: code @ (0x09 | 0x25..=0x28), held, .. } => {
            let is_back = if code == 0x09 { held.shift } else { code <= 0x26 };
            with(window, |open| open.preview.move_focus(is_back, now()));
            update(window);
            describe(window);
            return true;
        }
        Input::Key { code: 0x0D | 0x20, .. } => {
            if let Some(Some(what)) = with(window, |open| open.preview.focused()) {
                press(window, what);
            }
            return true;
        }
        Input::Press { button: MouseButton::Left, at, .. } => {
            with(window, |open| {
                open.is_pressed = true;
                open.tip.hide(window, TIP);
                open.preview.pointer_pressed(at);
            });
        }
        Input::Release { button: MouseButton::Left, at, .. } => {
            let what = with(window, |open| {
                open.is_pressed = false;
                open.preview.pointer_released(at)
            });
            if let Some(Some(what)) = what {
                press(window, what);
            }
        }
        Input::LostMouse => {
            with(window, |open| open.is_pressed = false);
        }
        Input::Timer(FRAME) => update(window),
        Input::Timer(TIP) => {
            with(window, |open| open.tip.show(window, &open.look, InCaptures::Usually));
        }
        Input::Timer(_) => {
            update(window);
            // The copy button says something else for a moment.
            describe(window);
        }
        Input::Scaled(_) | Input::ScreensChanged | Input::LooksChanged => refresh(None),
        Input::CloseWanted => close(window),
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::message::Kind as MessageKind;
    use oddsnap_desktop::system::surface::{all, look_at, send};

    fn picture() -> Rc<Image> {
        Rc::new(Image { pixels: vec![0xFF20_6080; 640 * 360], width: 640, height: 360 })
    }

    fn still() -> Settings {
        Settings { animations: false, ..Settings::from(&serde_json::Value::Null, Path::new("")) }
    }

    fn at(window: Handle) -> Rect {
        look_at(window).unwrap().start.area
    }

    #[test]
    fn pinned_ones_stack_and_others_make_room() {
        let settings = still();
        let first = show(picture(), &settings, true).unwrap();
        let second = show(picture(), &settings, false).unwrap();
        assert!(look_at(first).unwrap().is_shown && at(second).bottom() < at(first).y);
        let third = show(picture(), &settings, false).unwrap();
        assert!(!is_open(second) && is_open(first) && at(third).bottom() < at(first).y);
        close(first);
        // The other one moves down.
        assert_eq!(all(), [third]);
        let below = at(third);
        close(third);
        let alone = show(picture(), &settings, false).unwrap();
        assert_eq!(at(alone), below);
        close(alone);
    }

    #[test]
    fn a_click_on_its_button_acts_and_closes() {
        let settings = still();
        thread_local!(static ACTED: Cell<bool> = const { Cell::new(false) });
        let message = Message { kind: MessageKind::Warning, title: "Something".into(), body: "went wrong".into(), action: Some("Try again".into()), ..Default::default() };
        let window = tell(&message, &settings, Some(Box::new(|| ACTED.set(true)))).unwrap();
        let place = with(window, |open| open.preview.readable(&str::to_owned)).unwrap().into_iter().find(|part| part.name == "Try again").unwrap().place;
        let at = Point { x: place.x + place.w / 2, y: place.y + place.h / 2 };
        send(window, Input::Move { at, on_screen: at });
        send(window, Input::Press { button: MouseButton::Left, at, on_screen: at, clicks: 1, is_pen: false });
        assert!(!ACTED.get());
        send(window, Input::Release { button: MouseButton::Left, at, on_screen: at });
        assert!(ACTED.get() && look_at(window).is_none());
    }

    #[test]
    fn a_picture_without_a_file_can_be_dragged_and_stays_when_saving_failed() {
        let window = show(picture(), &still(), false).unwrap();
        assert!(saved(window, None));
        assert_eq!(pin(window, true), Some(true));
        let from = Point { x: at(window).w / 2, y: at(window).h / 2 };
        send(window, Input::Move { at: from, on_screen: from });
        send(window, Input::Press { button: MouseButton::Left, at: from, on_screen: from, clicks: 1, is_pen: false });
        let to = Point { x: from.x - 60, y: from.y };
        send(window, Input::Move { at: to, on_screen: to });
        assert!(with(window, |open| !open.is_pressed && !open.preview.is_dragged()).unwrap());
        close(window);
    }
}
