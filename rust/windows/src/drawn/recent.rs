//! The window with the recent captures. What is in it and what a click means comes from `oddsnap_gallery::Recent`.

use super::{fonts, monitor_under_pointer, tip::Tip};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::IconCache;
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_desktop::menu::{self, Corner, Row};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{events, screen, Handle, NO_WINDOW};
use oddsnap_editor::MouseButton;
use oddsnap_drawing::Modifiers;
use oddsnap_gallery::{Action, Dates, Hit, Key, Menu, Question, Recent, RecentAction, Source, Thumbnails};
use oddsnap_history::Entry;
use oddsnap_languages::Texts;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

type Answer = Result<Vec<Arc<Entry>>, String>;

/// What the window needs of the app. Nothing here is borrowed while it is called.
pub trait App {
    fn texts(&self) -> Rc<Texts>;
    /// The size that the user chose for everything of OddSnap.
    fn ui_scale(&self) -> f32;
    /// Reads history on its own thread and gives all entries to `answer`, from any thread.
    fn load(&self, answer: Box<dyn FnOnce(Answer) + Send>);
    fn dates(&self) -> Rc<dyn Dates>;
    fn pictures(&self) -> Arc<dyn Source>;
    /// The captures, folders and windows that the buttons at the top and at the bottom open.
    fn act(&self, action: RecentAction);
    /// Does something with a capture. For one that cannot be edited `Action::Edit` opens it. The error is shown.
    fn run(&self, action: Action, entry: &Arc<Entry>) -> Result<(), String>;
    /// Asks before something is deleted. This window is its owner.
    /// `then` is called after a yes, which can be later.
    fn confirm(&self, owner: Handle, question: Question, then: Box<dyn FnOnce()>);
}

const TIP: usize = 1;

struct Open {
    window: Handle,
    app: Rc<dyn App>,
    recent: Recent,
    look: Look,
    is_shown: bool,
    shown: Image,
    thumbnails: Thumbnails,
    tip: Tip,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static ICONS: RefCell<IconCache> = RefCell::default();
}

fn with<T>(act: impl FnOnce(&mut Open) -> T) -> Option<T> {
    OPEN.with(|open| open.try_borrow_mut().ok()?.as_mut().map(act))
}

/// The tray menu and the shortcut open it, and close it when it is there.
pub fn toggle(app: &Rc<dyn App>) {
    if with(|open| open.is_shown) == Some(true) {
        close();
    } else {
        show(app, true);
    }
}

pub fn close() {
    if let Some(window) = with(|open| open.window) {
        surface::close(window);
    }
}

/// History changed.
pub fn refresh() {
    if with(|open| open.is_shown) == Some(true) {
        load();
    }
}

/// `activate`: the keyboard goes there too. After a capture it stays where it is.
pub fn show(app: &Rc<dyn App>, activate: bool) {
    let window = with(|open| open.window).or_else(|| create(app));
    let Some(window) = window else { return };
    load();
    with(|open| open.is_shown = true);
    surface::show(window, activate);
}

fn load() {
    let Some((app, window)) = with(|open| (open.app.clone(), open.window)) else { return };
    app.load(Box::new(move |answer| events::post(move || loaded(window, answer))));
}

fn create(app: &Rc<dyn App>) -> Option<Handle> {
    let monitor = monitor_under_pointer()?;
    let scale = monitor.scale * app.ui_scale();
    let place = Recent::place(monitor.work, scale);
    let texts = app.texts();
    let [_, top, _, _] = surface::frame(monitor.scale, true);
    // What Windows has around it for the mouse is not seen, so it does not count.
    let area = Rect { y: place.place.y + top, h: place.place.h - top, ..place.place };
    let kind = Kind::Titled {
        title: texts.translate("Recent captures").into_owned(),
        smallest: (place.least.0, place.least.1 - top),
        largest: (place.widest, i32::MAX),
        owner: NO_WINDOW,
        is_on_top: true,
        is_tool: true,
    };
    let right_to_left = texts.language.right_to_left;
    let start = Start { kind, area, blends: false, is_click_through: false, in_captures: InCaptures::Usually, right_to_left };
    let window = surface::open(start, Rc::new(hears))?;
    let look = screen::look(scale);
    let recent = Recent::new(look, texts, (area.w, area.h), &mut *fonts().borrow_mut());
    let thumbnails = Thumbnails::new(app.pictures(), move |_| {
        events::post(move || {
            with(|open| if open.window == window { pictures(open) });
            draw_again();
        });
    });
    let shown = blank(area.w, area.h);
    OPEN.set(Some(Open { window, app: app.clone(), recent, look, is_shown: false, shown, thumbnails, tip: Tip::default() }));
    surface::color_title(window, look.surface, look.is_dark());
    draw();
    Some(window)
}

fn blank(width: i32, height: i32) -> Image {
    let (width, height) = (width.max(1), height.max(1));
    Image { pixels: vec![0; width as usize * height as usize], width, height }
}

/// What the button under the pointer does. A row says it all itself.
fn show_tip() {
    with(|open| {
        let hit = open.recent.hovered().filter(|hit| !matches!(hit, Hit::Row(_) | Hit::New | Hit::History));
        let wanted = hit.map(|hit| (open.recent.area_of(hit), open.recent.tip(hit)));
        open.tip.want(open.window, TIP, wanted);
    });
}

fn draw_again() {
    with(|open| surface::want_draw(open.window));
}

fn draw() {
    with(|open| {
        let shown = &mut open.shown;
        ICONS.with_borrow_mut(|icons| open.recent.draw(&mut shown.pixels, icons, &mut *fonts().borrow_mut()));
        let size = (shown.width, shown.height);
        surface::draw(open.window, &shown.pixels, size, Rect::new(0, 0, size.0, size.1));
        surface::set_readable(open.window, open.recent.readable());
    });
}

fn loaded(window: Handle, answer: Answer) {
    with(|open| {
        if open.window != window {
            return;
        }
        match answer {
            Ok(entries) => open.recent.set_entries(&entries, &*open.app.dates()),
            Err(why) => open.recent.set_error("Could not load recent captures", &why),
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
    let Some((window, app)) = with(|open| (open.window, open.app.clone())) else { return };
    let texts = app.texts();
    match action {
        RecentAction::Close => close(),
        RecentAction::AskCapture(area) => {
            let items = [("Screenshot", "rect"), ("Record", "_record")];
            let entry = |(i, (text, _)): (usize, &(&str, _))| menu::Entry { id: i + 1, text: texts.translate(text).into_owned(), ..Default::default() };
            let list: Vec<Row> = items.iter().enumerate().map(entry).map(Row::Entry).collect();
            if let Some(chosen) = ask(window, &*app, &list, area) {
                app.act(RecentAction::Capture(items[chosen - 1].1));
            }
        }
        RecentAction::AskMore(entry, area) => {
            let (list, actions) = rows(&Recent::menu(&entry, &texts));
            if let Some(chosen) = ask(window, &*app, &list, area) {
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

/// As the menus here want them, and what each number means.
fn rows(menu: &[Menu]) -> (Vec<Row>, Vec<Action>) {
    let mut actions = Vec::new();
    let mut entry = |item: &oddsnap_gallery::MenuItem| {
        actions.push(item.action);
        menu::Entry { id: actions.len(), text: item.label.clone(), ..Default::default() }
    };
    let list = menu.iter().map(|one| match one {
        Menu::Item(item) => Row::Entry(entry(item)),
        Menu::Under(label, items) => Row::Group(label.clone(), items.iter().map(&mut entry).collect()),
        Menu::Line => Row::Line,
    });
    (list.collect(), actions)
}

/// Below a button, or at the pointer.
fn ask(window: Handle, app: &dyn App, list: &[Row], area: Rect) -> Option<usize> {
    let inside = surface::area(window);
    let at = Point { x: inside.x + if area.is_empty() { area.x } else { area.right() }, y: inside.y + area.bottom() };
    let corner = if area.is_empty() { Corner::Top } else { Corner::TopEnd };
    let look = screen::look(surface::scale(window) * app.ui_scale());
    menu::show(window, list, at, corner, app.texts().language.right_to_left, &look)
}

/// After another monitor, theme, size or language.
pub fn follow() {
    with(|open| {
        surface::set_title(open.window, &open.app.texts().translate("Recent captures"));
        let look = screen::look(surface::scale(open.window) * open.app.ui_scale());
        open.look = look;
        open.recent.set_look(look, open.app.texts(), &mut *fonts().borrow_mut());
        surface::color_title(open.window, look.surface, look.is_dark());
        pictures(open);
    });
    draw_again();
}

/// Until the button of the mouse is up. Others only ever get a copy.
fn drag_out(window: Handle, entry: &Entry) {
    let path = Path::new(&entry.path);
    if !path.exists() {
        with(|open| open.recent.missing());
    } else if let Err(why) = surface::drag(window, path, None) {
        with(|open| open.recent.set_error(&why, ""));
    }
    draw_again();
}

fn key_of(key: u32, held: Modifiers) -> Option<Key> {
    Some(match key {
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x0D | 0x20 => Key::Enter,
        0x2E => Key::Delete,
        0x1B => Key::Escape,
        0x09 => Key::Tab { back: held.shift },
        0x43 if held.ctrl => Key::Copy,
        _ => return None,
    })
}

fn hears(window: Handle, input: Input) -> bool {
    match input {
        Input::Draw => draw(),
        Input::Resized(width, height) => {
            with(|open| {
                open.recent.set_size((width, height));
                open.shown = blank(width, height);
            });
            draw_again();
        }
        Input::Scaled(_) | Input::LooksChanged => follow(),
        Input::Timer(TIP) => {
            with(|open| open.tip.show(window, &open.look, InCaptures::Usually));
        }
        Input::Move { at, .. } => {
            if with(|open| open.recent.pointer_moved(Some(at))) == Some(true) {
                show_tip();
                draw_again();
            }
            if let Some(entry) = with(|open| open.recent.drag(at)).flatten() {
                drag_out(window, &entry);
            }
        }
        Input::Leave => {
            with(|open| open.recent.pointer_moved(None));
            show_tip();
            draw_again();
        }
        Input::Press { button: MouseButton::Left, at, clicks, .. } => {
            let action = with(|open| {
                open.tip.hide(window, TIP);
                if clicks == 2 {
                    return open.recent.double_click(at);
                }
                open.recent.pointer_pressed(at);
                None
            });
            draw_again();
            run_if_any(action.flatten());
        }
        Input::Release { button, at, .. } => {
            let action = match button {
                MouseButton::Left => with(|open| open.recent.pointer_released(at)).flatten(),
                MouseButton::Right => with(|open| open.recent.right_click(at)).flatten(),
                MouseButton::Middle => None,
            };
            draw_again();
            run_if_any(action);
        }
        Input::Wheel { steps, .. } => {
            with(|open| open.recent.scroll_by(-steps * open.recent.area_of(Hit::Row(0)).h));
            draw_again();
        }
        input if super::opens_menu(&input) => {
            let action = with(|open| {
                let i = open.recent.rows().iter().position(|entry| Some(entry) == open.recent.selected())?;
                Some(RecentAction::AskMore(open.recent.rows()[i].clone(), open.recent.area_of(Hit::More(i))))
            });
            run_if_any(action.flatten());
        }
        Input::Key { code, held, .. } => {
            let Some(key) = key_of(code, held) else { return false };
            let action = with(|open| open.recent.key(key)).flatten();
            draw_again();
            run_if_any(action);
            return true;
        }
        Input::CloseWanted => close(),
        Input::Gone => {
            let open = OPEN.with(|open| open.try_borrow_mut().ok()?.take());
            drop(open);
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_desktop::system::surface::{look_at, send};
    use oddsnap_gallery::English;
    use oddsnap_history::{Kind as Captured, Moment, Now};
    use oddsnap_languages::Texts;
    use std::time::SystemTime;

    struct Made;

    impl Source for Made {
        fn place(&self, _: &Entry) -> Option<std::path::PathBuf> {
            None
        }
        fn ffmpeg(&self, _: &[std::ffi::OsString], _: std::time::Duration) -> bool {
            false
        }
    }

    struct Desk(RefCell<Vec<RecentAction>>);

    impl App for Desk {
        fn texts(&self) -> Rc<Texts> {
            Rc::new(Texts::new("en", "en"))
        }
        fn ui_scale(&self) -> f32 {
            1.0
        }
        fn load(&self, answer: Box<dyn FnOnce(super::Answer) + Send>) {
            answer(Ok((0..3).map(entry).collect()));
        }
        fn dates(&self) -> Rc<dyn Dates> {
            Rc::new(English(|| Now { utc: SystemTime::now(), offset_minutes: 0 }))
        }
        fn pictures(&self) -> Arc<dyn Source> {
            Arc::new(Made)
        }
        fn act(&self, action: RecentAction) {
            self.0.borrow_mut().push(action);
        }
        fn run(&self, _: Action, _: &Arc<Entry>) -> Result<(), String> {
            Ok(())
        }
        fn confirm(&self, _: Handle, _: Question, _: Box<dyn FnOnce()>) {}
    }

    fn entry(i: usize) -> Arc<Entry> {
        Arc::new(Entry {
            file_name: format!("{i}.png"), path: format!("made up/{i}.png"), captured_at: Moment::local(SystemTime::now()), width: 640, height: 480, size: 2048,
            kind: Captured::Image, upload_url: None, upload_provider: None, upload_error: None,
        })
    }

    #[test]
    fn it_opens_shows_captures_and_follows_its_size() {
        let desk = Rc::new(Desk(RefCell::default()));
        let app: Rc<dyn App> = desk.clone();
        toggle(&app);
        events::do_waiting();
        let window = with(|open| open.window).unwrap();
        assert_eq!(with(|open| open.recent.rows().len()), Some(3));
        assert!(look_at(window).unwrap().picture.pixels.iter().all(|pixel| pixel >> 24 == 255));
        surface::place(window, Rect::new(10, 10, 450, 500));
        send(window, Input::Draw);
        let made = look_at(window).unwrap();
        assert_eq!((made.picture.width, made.picture.height), (450, 500));
        // The menu of the first capture has a second level, and choosing in it does something.
        let more = with(|open| open.recent.area_of(Hit::More(0))).unwrap();
        let at = Point { x: more.x + 4, y: more.y + 4 };
        send(window, Input::Move { at, on_screen: at });
        send(window, Input::Press { button: MouseButton::Left, at, on_screen: at, clicks: 1, is_pen: false });
        send(window, Input::Release { button: MouseButton::Left, at, on_screen: at });
        assert!(oddsnap_desktop::system::menu::shown().iter().any(|row| matches!(row, Row::Group(..))));
        toggle(&app);
        assert!(look_at(window).is_none());
    }
}
