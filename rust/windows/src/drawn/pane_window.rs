//! One window for everything that is drawn by `oddsnap_editor`: the editor itself, what it asks, and the editor for
//! stickers. What is in it is a [`Pane`].

use super::{monitor_of, monitor_under_pointer, now};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;
use oddsnap_desktop::menu::{self, Corner, Entry, Row};
use oddsnap_desktop::surface::{self, InCaptures, Input, Kind, Start};
use oddsnap_desktop::{clipboard, input, screen, Handle, NO_WINDOW};
use oddsnap_editor::board::Words;
use oddsnap_editor::pane::{Pane, Reaction, Want};
use oddsnap_editor::{title_back, Cursor, Menu, Mouse, MouseButton, What};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

const TICK: usize = 1;
const SPACE: u32 = 0x20;

/// How a window opens.
pub struct Setup {
    /// It belongs to this window, which takes no input until it closes.
    pub owner: Handle,
    pub words: Words,
    pub right_to_left: bool,
    /// The size that the user chose for everything of OddSnap.
    pub ui_scale: f32,
}

/// What has to be known to make what is in a window.
pub struct Opening {
    pub look: Look,
    pub has_contrast: bool,
    /// The monitor without its panels.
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
    /// Not there any more once it is closed.
    window: Cell<Handle>,
    right_to_left: bool,
    words: Words,
    ui_scale: Cell<f32>,
    pane: RefCell<P>,
    shown: RefCell<Image>,
    /// What looks different since it was drawn.
    changed: Cell<Rect>,
    answer: RefCell<Option<Answer<P>>>,
    dropped: RefCell<Option<Dropped<P>>>,
    closed: RefCell<Option<Box<dyn FnOnce()>>>,
    held: RefCell<Vec<MouseButton>>,
    pointer: Cell<Point>,
    /// When the timer comes.
    due: Cell<Option<u64>>,
    /// As they were last told to the window.
    cursor: Cell<Option<Option<Cursor>>>,
    caret: Cell<Option<Option<Rect>>>,
}

trait Restyled {
    fn restyle(&self, ui_scale: f32);
}

thread_local! {
    static OPEN: RefCell<Vec<Weak<dyn Restyled>>> = const { RefCell::new(Vec::new()) };
}

/// The language or the size for everything is another one.
pub fn restyle_all(ui_scale: f32) {
    let all: Vec<_> = OPEN.with_borrow(|open| open.iter().filter_map(Weak::upgrade).collect());
    all.iter().for_each(|window| window.restyle(ui_scale));
}

impl<P: Pane + 'static> Restyled for Inner<P> {
    fn restyle(&self, ui_scale: f32) {
        let window = self.window.get();
        if window.is_null() {
            return;
        }
        self.ui_scale.set(ui_scale);
        if let Ok(pane) = self.pane.try_borrow() {
            surface::set_title(window, &(self.words)(pane.title()));
        }
        self.rescaled();
    }
}

/// A window of this size in the middle of `around`, inside of `area`.
fn placed((w, h): (i32, i32), around: Rect, area: Rect) -> Rect {
    let (w, h) = (w.min(area.w), h.min(area.h));
    let inside = |at: i32, size: i32, from: i32, to: i32| at.clamp(from, from.max(to - size));
    let (x, y) = (around.x + (around.w - w) / 2, around.y + (around.h - h) / 2);
    Rect::new(inside(x, w, area.x, area.right()), inside(y, h, area.y, area.bottom()), w, h)
}

impl<P: Pane + 'static> Window<P> {
    /// `make` gets what there is to know, and `answer` everything that the window cannot do itself. It is called while
    /// nothing is borrowed, so it can use the window, close it or open others.
    pub fn open(setup: Setup, make: impl FnOnce(&Opening) -> P, answer: impl Fn(&Self, P::Ask) + 'static) -> Option<Self> {
        let Setup { owner, words, right_to_left, ui_scale } = setup;
        let (monitor, around) = if owner.is_null() {
            let monitor = monitor_under_pointer()?;
            (monitor, monitor.work)
        } else {
            let around = surface::area(owner);
            (monitor_of(around)?, around)
        };
        let look = screen::look(monitor.scale * ui_scale);
        let [_, title, _, _] = surface::frame(monitor.scale, true);
        let pane = make(&Opening { look, has_contrast: look.has_contrast, screen: (monitor.work.w, monitor.work.h), title });
        let (smallest, (width, height)) = (pane.smallest(), pane.opening_size());
        let [left, top, right, bottom] = surface::frame(monitor.scale, smallest.is_some());
        let outside = placed((width + left + right, height + top + bottom), around, monitor.work);
        let area = Rect::edges(outside.x + left, outside.y + top, outside.right() - right, outside.bottom() - bottom);
        let kind = Kind::Titled {
            title: words(pane.title()),
            smallest: smallest.unwrap_or((area.w, area.h)),
            largest: smallest.map_or((area.w, area.h), |_| (i32::MAX, i32::MAX)),
            owner,
            is_on_top: false,
            is_tool: false,
        };
        let in_captures = if pane.is_always_seen() { InCaptures::Always } else { InCaptures::Usually };
        let start = Start { kind, area, blends: false, is_click_through: false, in_captures, right_to_left };
        let inner = Rc::new_cyclic(|me| Inner {
            me: me.clone(),
            window: Cell::default(),
            right_to_left,
            words,
            ui_scale: Cell::new(ui_scale),
            pane: RefCell::new(pane),
            shown: RefCell::new(Image { pixels: Vec::new(), width: 0, height: 0 }),
            changed: Cell::new(Rect::EMPTY),
            answer: RefCell::new(Some(Rc::new(answer))),
            dropped: RefCell::default(),
            closed: RefCell::default(),
            held: RefCell::default(),
            pointer: Cell::default(),
            due: Cell::default(),
            cursor: Cell::default(),
            caret: Cell::default(),
        });
        let restyled: Weak<dyn Restyled> = inner.me.clone();
        OPEN.with_borrow_mut(|open| {
            open.retain(|window| window.strong_count() > 0);
            open.push(restyled);
        });
        let hears = inner.clone();
        let window = surface::open(start, Rc::new(move |_, input| hears.hears(input)))?;
        inner.window.set(window);
        surface::color_title(window, title_back(&look), look.is_dark());
        inner.sized(area.w, area.h);
        // What is seen first is complete.
        inner.draw();
        surface::show(window, true);
        Some(Self(inner))
    }

    /// Above the windows of all programs.
    pub fn keep_on_top(&self) {
        surface::raise(self.handle());
    }

    /// `NO_WINDOW` once it is closed.
    pub fn handle(&self) -> Handle {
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
        surface::take_files(self.handle());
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
        surface::activate(self.handle());
    }

    /// Without asking. The one it belongs to takes input again.
    pub fn close(&self) {
        surface::close(self.handle());
    }

    /// The inside gets at least this wide. To the left when there is no room on the right.
    pub fn widen(&self, width: i32) {
        let area = surface::area(self.handle());
        let Some(monitor) = monitor_of(area).filter(|_| area.w < width) else { return };
        let x = area.x.min((monitor.work.right() - width).max(monitor.work.x));
        surface::place(self.handle(), Rect { x, w: width, ..area });
    }
}

impl<P: Pane + 'static> Inner<P> {
    fn act(&self, act: impl FnOnce(&mut P) -> Reaction<P::Ask>) -> bool {
        // An answer can come after it was closed.
        if self.window.get().is_null() {
            return false;
        }
        // The system can say something while it does something for another one. Input that comes then is lost.
        let Ok(mut pane) = self.pane.try_borrow_mut() else { return false };
        let reaction = act(&mut pane);
        drop(pane);
        self.follow(reaction)
    }

    /// Nothing is borrowed here.
    fn follow(&self, reaction: Reaction<P::Ask>) -> bool {
        self.draw_later(reaction.redraw);
        self.set_timer();
        self.tell_cursor();
        let taken = reaction.taken;
        match reaction.want {
            None => {}
            Some(Want::CopyText(text)) => {
                // The log has it when that fails.
                let _ = clipboard::copy_text(&text);
            }
            Some(Want::PasteText) => {
                if let Some(text) = clipboard::text() {
                    self.act(|pane| pane.text(&text));
                }
            }
            Some(Want::Menu(menu)) => self.show_menu(&menu),
            Some(Want::Own(ask)) => {
                let answer = self.answer.borrow().clone();
                if let (Some(answer), Some(me)) = (answer, self.me.upgrade()) {
                    answer(&Window(me), ask);
                }
            }
        }
        taken
    }

    fn draw_later(&self, part: Rect) {
        if !part.is_empty() {
            self.changed.set(self.changed.get().union(part));
            surface::want_draw(self.window.get());
        }
    }

    fn all(&self) -> Rect {
        let shown = self.shown.borrow();
        Rect::new(0, 0, shown.width, shown.height)
    }

    fn draw(&self) {
        let part = self.changed.get().intersect(self.all());
        let (Ok(mut pane), Ok(mut shown)) = (self.pane.try_borrow_mut(), self.shown.try_borrow_mut()) else { return };
        self.changed.set(Rect::EMPTY);
        if part.is_empty() {
            return;
        }
        pane.draw(&mut shown.pixels, part);
        surface::draw(self.window.get(), &shown.pixels, (shown.width, shown.height), part);
        surface::set_readable(self.window.get(), pane.readable());
    }

    fn show_menu(&self, menu: &Menu) {
        let rows = |(i, entry): (usize, &oddsnap_editor::Entry)| {
            let (text, shortcut) = (entry.label.clone(), entry.shortcut.clone());
            let line = entry.starts_group.then_some(Row::Line);
            line.into_iter().chain([Row::Entry(Entry { id: i + 1, text, shortcut, icon: entry.icon, is_chosen: entry.is_chosen, is_off: !entry.is_enabled })])
        };
        let rows: Vec<Row> = menu.entries.iter().enumerate().flat_map(rows).collect();
        let area = surface::area(self.window.get());
        // Its button is pressed, but the menu gets it when it is let go.
        self.let_go();
        // Nothing is pointed at below a menu, so no lens and no tip.
        self.mouse(What::Leave, self.pointer.get(), false);
        let corner = if menu.is_above { Corner::Bottom } else { Corner::Top };
        let at = Point { x: area.x + menu.at.x, y: area.y + menu.at.y };
        let chosen = menu::show(self.window.get(), &rows, at, corner, self.right_to_left, &screen::look(self.scale()));
        if let Some(entry) = chosen.and_then(|id| menu.entries.get(id - 1)) {
            self.act(|pane| pane.menu_chosen(entry.id));
        }
    }

    /// The mouse went elsewhere, for a menu or another window.
    fn let_go(&self) {
        let held = self.held.take();
        for button in held {
            self.mouse(What::Release(button), self.pointer.get(), false);
        }
    }

    fn set_timer(&self) {
        let window = self.window.get();
        let next = self.pane.try_borrow().ok().and_then(|pane| pane.next_tick()).map(|wait| now() + wait);
        // A timer that is set again with every move of the mouse would never come.
        match (next, self.due.get()) {
            (Some(next), due) if due.is_none_or(|due| due > next) => {
                self.due.set(Some(next));
                surface::set_timer(window, TICK, next.saturating_sub(now()).clamp(1, 60_000) as u32);
            }
            (None, Some(_)) => {
                self.due.set(None);
                surface::stop_timer(window, TICK);
            }
            _ => {}
        }
    }

    /// What the pointer looks like, and where letters are put together. Outside of a text box letters choose tools, so
    /// they must not go to what puts letters together.
    fn tell_cursor(&self) {
        let Ok(pane) = self.pane.try_borrow() else { return };
        let (cursor, caret, window) = (pane.cursor(), pane.caret_area(), self.window.get());
        drop(pane);
        if self.cursor.replace(Some(cursor)) != Some(cursor) {
            surface::set_cursor(window, cursor);
        }
        if self.caret.replace(Some(caret)) != Some(caret) {
            surface::set_caret(window, caret);
        }
    }

    fn scale(&self) -> f32 {
        surface::scale(self.window.get()) * self.ui_scale.get()
    }

    /// The inside has another size.
    fn sized(&self, width: i32, height: i32) {
        let (width, height) = (width.max(1), height.max(1));
        *self.shown.borrow_mut() = Image { pixels: vec![0; width as usize * height as usize], width, height };
        self.act(|pane| pane.resize(width, height));
        self.draw_later(self.all());
    }

    fn follow_the_look(&self) {
        let look = screen::look(self.scale());
        surface::color_title(self.window.get(), title_back(&look), look.is_dark());
        self.act(|pane| pane.set_look(look, look.has_contrast));
        self.draw_later(self.all());
    }

    fn rescaled(&self) {
        self.follow_the_look();
        let fixed = self.pane.try_borrow().ok().filter(|pane| pane.smallest().is_none()).map(|pane| pane.opening_size());
        if let Some((w, h)) = fixed {
            let area = surface::area(self.window.get());
            surface::place(self.window.get(), Rect { w, h, ..area });
        }
    }

    fn mouse(&self, what: What, at: Point, pen: bool) -> bool {
        self.act(|pane| pane.mouse(Mouse { what, at, held: input::held(), pen, now: now() }))
    }

    fn hears(&self, input: Input) -> bool {
        match input {
            Input::Move { at, .. } => {
                self.pointer.set(at);
                self.mouse(What::Move, at, false);
            }
            Input::Leave => {
                self.mouse(What::Leave, self.pointer.get(), false);
            }
            Input::Press { button, at, clicks, is_pen, .. } => {
                self.pointer.set(at);
                if !self.held.borrow().contains(&button) {
                    self.held.borrow_mut().push(button);
                }
                self.mouse(What::Press(button, clicks), at, is_pen);
            }
            Input::Release { button, at, .. } => {
                self.pointer.set(at);
                let was_held = self.held.borrow().contains(&button);
                self.held.borrow_mut().retain(|one| *one != button);
                if was_held {
                    self.mouse(What::Release(button), at, false);
                }
            }
            Input::LostMouse => self.let_go(),
            Input::Wheel { steps, at } => (0..steps.abs()).for_each(|_| {
                self.mouse(What::Wheel(steps > 0), at, false);
            }),
            Input::Key { code, held, .. } => return self.act(|pane| pane.key(code, held, now())),
            Input::KeyUp { code } => {
                self.act(|pane| pane.key_up(code));
            }
            Input::Text(text) => {
                self.act(|pane| pane.text(&text));
            }
            Input::Composing(text, caret) => {
                self.act(|pane| pane.compose(&text, caret));
            }
            // It would not hear that the key is let go.
            Input::Focus(false) => {
                self.act(|pane| pane.key_up(SPACE));
                self.act(|pane| pane.focused(false));
            }
            Input::Focus(true) => {
                self.act(|pane| pane.focused(true));
            }
            Input::ScreensChanged => {}
            Input::Resized(width, height) => {
                if self.all() != Rect::new(0, 0, width, height) {
                    self.sized(width, height);
                }
            }
            Input::Scaled(_) => self.rescaled(),
            Input::LooksChanged => self.follow_the_look(),
            Input::CloseWanted => {
                self.act(|pane| pane.close());
            }
            Input::Dropped(files) => {
                let dropped = self.dropped.borrow().clone();
                if let (Some(dropped), Some(me)) = (dropped, self.me.upgrade()) {
                    dropped(&Window(me), files);
                }
            }
            Input::Timer(_) => {
                self.due.set(None);
                self.act(|pane| pane.tick(now()));
            }
            Input::Draw => self.draw(),
            Input::Gone => self.is_gone(),
        }
        false
    }

    fn is_gone(&self) {
        self.window.set(NO_WINDOW);
        // They can hold this window, which would keep both forever.
        let (answer, dropped) = (self.answer.take(), self.dropped.take());
        drop((answer, dropped));
        self.shown.replace(Image { pixels: Vec::new(), width: 0, height: 0 });
        let closed = self.closed.take();
        if let Some(closed) = closed {
            closed();
        }
        crate::windows_app::memory_is_free();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_desktop::system::{self, surface::look_at};
    use oddsnap_drawing::Modifiers;
    use oddsnap_editor::form::Skin;
    use oddsnap_editor::questions::Question;

    fn ask(answer: impl Fn(&Window<Question>, bool) + 'static) -> Window<Question> {
        let setup = Setup { owner: NO_WINDOW, words: Rc::new(str::to_owned), right_to_left: false, ui_scale: 1.0 };
        let make = |opening: &Opening| {
            let skin = Skin { look: opening.look, has_contrast: false, fonts: super::super::fonts(), words: Rc::new(str::to_owned), right_to_left: false };
            Question::discard(skin)
        };
        Window::open(setup, make, answer).unwrap()
    }

    #[test]
    fn a_window_opens_in_the_middle_but_on_the_monitor() {
        let area = Rect::new(0, 0, 1000, 800);
        assert_eq!(placed((400, 200), area, area), Rect::new(300, 300, 400, 200));
        assert_eq!(placed((400, 200), Rect::new(900, 700, 300, 300), area), Rect::new(600, 600, 400, 200));
        assert_eq!(placed((4000, 200), area, area), Rect::new(0, 300, 1000, 200));
    }

    #[test]
    fn a_question_is_drawn_answered_with_a_key_and_closed() {
        let answered = Rc::new(Cell::new(None));
        let (to, closed) = (answered.clone(), Rc::new(Cell::new(false)));
        let window = ask(move |window, yes| {
            to.set(Some(yes));
            window.close();
        });
        let (handle, is_closed) = (window.handle(), closed.clone());
        window.when_closed(move || is_closed.set(true));
        let made = look_at(handle).unwrap();
        assert!(made.is_shown && !made.title.is_empty());
        assert_eq!((made.picture.width, made.picture.height), window.with(|pane| pane.opening_size()).unwrap());
        assert!(made.picture.pixels.iter().all(|pixel| pixel >> 24 == 255));
        assert!(system::surface::send(handle, Input::Key { code: 0x1B, held: Modifiers::default(), repeats: false }));
        assert_eq!((answered.get(), closed.get(), window.handle()), (Some(false), true, NO_WINDOW));
        // What comes later does nothing.
        window.tell(|pane| pane.close());
    }

    #[test]
    fn many_moves_are_drawn_once() {
        let window = ask(|_, _| {});
        let handle = window.handle();
        let size = surface::area(handle);
        for x in 0..size.w {
            system::surface::send(handle, Input::Move { at: Point { x, y: size.h - 20 }, on_screen: Point { x, y: 0 } });
        }
        assert!(system::surface::next_picture(handle) && !system::surface::next_picture(handle));
        window.close();
    }
}
