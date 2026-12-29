//! Buttons, fields, sliders and the like for the small windows, with the keys and the looks they have in Windows.

use crate::board::{Cursor, Mouse, MouseButton, SharedFonts, What, Words};
use crate::ink::{body, canvas_back, faded, floats, is_dark, secondary, shortened, Icons, Ink, Side};
use crate::keys;
use crate::line::{carets, closest, is_of_text, parts, Did, Line};
use crate::lists::cut;
use crate::menu::Menu;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::labels;
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_core::readable::{Readable, Role};
use oddsnap_core::text::{Fonts, Style};
use oddsnap_drawing::Modifiers;

/// From the edge of a window to what is in it.
pub const EDGE: i32 = 24;
pub const ABOVE: i32 = 20;
pub const HEIGHT: i32 = 32;
const ANSWER: i32 = 96;
const GAP: i32 = 8;
const TIP_DELAY: u64 = 500;
/// How far one turn of the wheel scrolls.
const WHEEL: i32 = 48;

/// What windows are drawn with.
#[derive(Clone)]
pub struct Skin {
    pub look: Look,
    pub has_contrast: bool,
    pub fonts: SharedFonts,
    pub words: Words,
    /// The language is read from the right, so everything is the other way around.
    pub right_to_left: bool,
}

impl Skin {
    pub fn word(&self, english: &str) -> String {
        (self.words)(english)
    }

    pub fn px(&self, size: i32) -> i32 {
        self.look.px(size)
    }

    pub fn back(&self) -> Color {
        let back = canvas_back(&self.look);
        Color::rgb(back, back, back)
    }

    pub fn with_fonts<R>(&self, work: impl FnOnce(&mut dyn Fonts) -> R) -> R {
        work(&mut *self.fonts.borrow_mut())
    }

    pub fn measure(&self, text: &str, style: &Style) -> (i32, i32) {
        self.with_fonts(|fonts| fonts.measure(text, style))
    }

    pub fn heading(&self) -> Style {
        Style::bold(14.0 * self.look.scale)
    }

    /// Breaks a text where it does not fit.
    pub fn wrapped(&self, text: &str, style: &Style, width: i32) -> Vec<String> {
        let mut lines = Vec::new();
        self.with_fonts(|fonts| {
            for paragraph in text.lines() {
                let mut line = String::new();
                for word in paragraph.split_whitespace() {
                    let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                    if !line.is_empty() && fonts.measure(&longer, style).0 > width {
                        lines.push(std::mem::replace(&mut line, word.to_owned()));
                    } else {
                        line = longer;
                    }
                }
                lines.push(line);
            }
        });
        lines
    }
}

/// The second part tells several of the same kind apart.
pub type Id = (&'static str, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Plain,
    /// The one that does it.
    Accent,
    /// Something is lost by it.
    Danger,
}

#[derive(Clone, Debug)]
pub enum Control {
    Button { paint: Paint, icon: Option<&'static str>, shows_name: bool },
    /// `always_left` is for what is written from the left in every language.
    Field { line: Line, always_left: bool },
    Check { is_on: bool },
    Switch { is_on: bool },
    Slider { value: f64, from: f64, to: f64 },
    /// Opens a menu. What is chosen is written on it.
    Choice { chosen: String },
    /// One of several pictures. Only one with the same first part of the id is on.
    Tile { picture: Option<Image>, icon: Option<&'static str>, is_on: bool },
    /// Only a place that Tab goes to. The window draws it, and gets its mouse and keys first.
    Own,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: Id,
    /// In the language of the user. Also for people who cannot see it.
    pub name: String,
    pub tip: Option<String>,
    pub control: Control,
    pub is_enabled: bool,
    /// Its tip says why it is off, so it is shown then too.
    pub tip_when_off: bool,
    pub is_shown: bool,
    /// In the part that scrolls, `area` is counted from the top of all that is in it.
    pub scrolls: bool,
    area: Rect,
}

#[derive(Clone, Debug)]
struct Text {
    text: String,
    style: Style,
    color: Color,
    area: Rect,
    scrolls: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Scroller {
    area: Rect,
    all: i32,
    at: i32,
    /// Where the bar was taken: the height of the pointer, and `at`.
    held: Option<(i32, i32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Clicked(Id),
    Changed(Id),
    /// The next or the one before, with the keyboard.
    Stepped(Id, i32),
    /// Wants its menu at this point.
    Opened(Id, Point),
    /// Enter and Esc.
    Accepted,
    Cancelled,
    Copy(String),
    Paste,
    /// The menu of a field. What is chosen goes to `menu_chosen`.
    TextMenu(Menu),
}

#[derive(Clone, Debug, Default, PartialEq)]
#[must_use = "something would not be drawn again"]
pub struct Step {
    pub redraw: Rect,
    pub event: Option<Event>,
    pub taken: bool,
}

pub struct Form {
    pub skin: Skin,
    icons: Icons,
    size: (i32, i32),
    items: Vec<Item>,
    texts: Vec<Text>,
    scroller: Scroller,
    hovered: Option<usize>,
    hovered_since: u64,
    tip_is_shown: bool,
    tip_is_done: bool,
    pressed: Option<usize>,
    focused: Option<usize>,
    /// Only once the keyboard is used.
    shows_focus: bool,
    pointer: Point,
    now: u64,
}

impl Form {
    pub fn new(skin: Skin) -> Self {
        Self {
            skin,
            icons: Icons::default(),
            size: (0, 0),
            items: Vec::new(),
            texts: Vec::new(),
            scroller: Scroller::default(),
            hovered: None,
            hovered_since: 0,
            tip_is_shown: false,
            tip_is_done: false,
            pressed: None,
            focused: None,
            shows_focus: false,
            pointer: Point::default(),
            now: 0,
        }
    }

    // What is in it

    /// `name` is in English.
    pub fn add(&mut self, id: Id, name: &str, control: Control) -> &mut Item {
        let name = self.skin.word(name);
        self.add_named(id, name, control)
    }

    /// The name is already as it is shown.
    pub fn add_named(&mut self, id: Id, name: String, control: Control) -> &mut Item {
        self.items.push(Item { id, name, tip: None, control, is_enabled: true, tip_when_off: false, is_shown: true, scrolls: false, area: Rect::EMPTY });
        self.items.last_mut().expect("it was just added")
    }

    pub fn button(&mut self, id: Id, name: &str, paint: Paint) -> &mut Item {
        self.add(id, name, Control::Button { paint, icon: None, shows_name: true })
    }

    /// An icon, with its name beside it or in the tip.
    pub fn tool(&mut self, id: Id, name: &str, icon: &'static str, shortcut: &str, shows_name: bool) {
        let tip = format!("{} ({})", self.skin.word(name), keys::shown(shortcut));
        self.add(id, name, Control::Button { paint: Paint::Plain, icon: Some(icon), shows_name }).tip = Some(tip);
    }

    fn index(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    pub fn item(&self, id: Id) -> &Item {
        self.items.iter().find(|item| item.id == id).expect("only what was added is asked for")
    }

    pub fn item_mut(&mut self, id: Id) -> &mut Item {
        self.items.iter_mut().find(|item| item.id == id).expect("only what was added is asked for")
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn field_text(&self, id: Id) -> String {
        match &self.item(id).control {
            Control::Field { line, .. } => line.text(),
            _ => String::new(),
        }
    }

    pub fn set_field(&mut self, id: Id, text: &str) {
        if let Control::Field { line, .. } = &mut self.item_mut(id).control {
            line.set(text);
        }
    }

    pub fn is_on(&self, id: Id) -> bool {
        matches!(self.item(id).control, Control::Check { is_on: true } | Control::Switch { is_on: true } | Control::Tile { is_on: true, .. })
    }

    /// Turns the others with the same first part off.
    pub fn choose_tile(&mut self, id: Id) {
        for item in self.items.iter_mut().filter(|item| item.id.0 == id.0) {
            if let Control::Tile { is_on, .. } = &mut item.control {
                *is_on = item.id == id;
            }
        }
    }

    pub fn value(&self, id: Id) -> f64 {
        if let Control::Slider { value, .. } = self.item(id).control { value } else { 0.0 }
    }

    pub fn set_value(&mut self, id: Id, new: f64) {
        if let Control::Slider { value, from, to } = &mut self.item_mut(id).control {
            *value = new.clamp(*from, *to);
        }
    }

    pub fn focus(&mut self, id: Id) {
        self.focused = self.index(id);
    }

    pub fn forget_focus(&mut self) -> Rect {
        let before = self.around(self.focused);
        self.focused = None;
        before
    }

    /// The mouse holds something, wherever it goes.
    pub fn is_held(&self) -> bool {
        self.pressed.is_some() || self.scroller.held.is_some()
    }

    pub fn has_focus(&self) -> bool {
        self.focused.is_some()
    }

    /// What the keyboard is on, if it can be used.
    pub fn focused(&self) -> Option<Id> {
        self.focused.filter(|index| self.can_have_focus(*index)).map(|index| self.items[index].id)
    }

    /// Where the mouse was last.
    pub fn pointer(&self) -> Point {
        self.pointer
    }

    /// The time of the last input.
    pub fn now(&self) -> u64 {
        self.now
    }

    pub fn set_paint(&mut self, id: Id, new: Paint) {
        if let Control::Button { paint, .. } = &mut self.item_mut(id).control {
            *paint = new;
        }
    }

    pub fn is_focused(&self, id: Id) -> bool {
        self.focused.is_some() && self.focused == self.index(id)
    }

    pub fn select_all(&mut self, id: Id) {
        if let Control::Field { line, .. } = &mut self.item_mut(id).control {
            line.select_all();
        }
    }

    // Where it is. Everything is placed as in a language that is read from the left.

    /// Starts placing again.
    pub fn start_layout(&mut self, size: (i32, i32)) {
        self.size = size;
        self.texts.clear();
    }

    pub fn all(&self) -> Rect {
        Rect::new(0, 0, self.size.0, self.size.1)
    }

    pub fn mirrored(&self, area: Rect) -> Rect {
        if self.skin.right_to_left { Rect { x: self.size.0 - area.right(), ..area } } else { area }
    }

    pub fn place(&mut self, id: Id, area: Rect) {
        let area = self.mirrored(area);
        self.item_mut(id).area = area;
    }

    /// Lines of text from this place down. Returns where they end.
    pub fn say(&mut self, lines: &[String], style: &Style, color: Color, area: Rect, line_height: i32, scrolls: bool) -> i32 {
        for (line, text) in (0..).zip(lines) {
            let area = self.mirrored(Rect::new(area.x, area.y + line * line_height, area.w, line_height));
            self.texts.push(Text { text: text.clone(), style: style.clone(), color, area, scrolls });
        }
        area.y + lines.len() as i32 * line_height
    }

    /// The name of a group. `y` is the end of what is above it.
    pub fn heading(&mut self, name: &str, x: i32, y: i32, width: i32, is_first: bool) -> i32 {
        let (text, style) = (self.skin.word(name), self.skin.heading());
        let y = if is_first { y } else { y + self.skin.px(20) };
        self.say(&[text], &style, self.skin.look.text, Rect::new(x, y, width, 0), self.skin.px(19), true) + self.skin.px(8)
    }

    /// How wide a button has to be for its name.
    pub fn needed(&self, id: Id) -> i32 {
        let (item, skin) = (self.item(id), &self.skin);
        let text = skin.measure(&item.name, &body(&skin.look)).0;
        match item.control {
            Control::Button { icon: Some(_), shows_name: true, .. } => text + skin.px(12 + 16 + 8 + 12),
            Control::Button { icon: Some(_), .. } => skin.px(40),
            Control::Check { .. } => text + skin.px(20 + 8),
            Control::Switch { .. } => text + skin.px(40 + 8),
            _ => text + skin.px(12) * 2,
        }
    }

    fn needed_answer(&self, id: Id) -> i32 {
        self.needed(id).max(self.skin.px(ANSWER))
    }

    /// How wide the answers are together.
    pub fn answers_width(&self, ids: &[Id]) -> i32 {
        ids.iter().filter(|id| self.item(**id).is_shown).map(|id| self.needed_answer(*id) + self.skin.px(GAP)).sum::<i32>() - self.skin.px(GAP)
    }

    /// The answers at the bottom right. `ids` go from the one that does it to the one that does nothing, which is their
    /// order in Windows. The other systems have it the other way around.
    pub fn place_answers(&mut self, ids: &[Id]) {
        let (edge, height) = (self.skin.px(EDGE), self.skin.px(HEIGHT));
        let y = self.size.1 - self.skin.px(ABOVE) - height;
        let mut right = self.size.0 - edge;
        let mut order = ids.to_vec();
        if cfg!(windows) {
            order.reverse();
        }
        for id in order {
            let width = self.needed_answer(id);
            self.place(id, Rect::new(right - width, y, width, height));
            right -= width + self.skin.px(GAP);
        }
    }

    /// How high the row of answers is, with the space around it.
    pub fn footer(&self) -> i32 {
        self.skin.px(ABOVE) * 2 + self.skin.px(HEIGHT)
    }

    /// The part where things can be higher than there is room for.
    pub fn set_scroller(&mut self, area: Rect, all: i32) {
        self.scroller.area = self.mirrored(area);
        self.scroller.all = all;
        self.scroll_to(self.scroller.at);
    }

    fn scroll_to(&mut self, at: i32) -> bool {
        let new = at.clamp(0, (self.scroller.all - self.scroller.area.h).max(0));
        std::mem::replace(&mut self.scroller.at, new) != new
    }

    fn placed(&self, area: Rect, scrolls: bool) -> Rect {
        if scrolls { Rect { y: area.y + self.scroller.area.y - self.scroller.at, ..area } } else { area }
    }

    /// Where it is in the window. Can be outside of what is seen.
    pub fn area(&self, id: Id) -> Rect {
        let item = self.item(id);
        self.placed(item.area, item.scrolls)
    }

    fn area_at(&self, index: usize) -> Rect {
        self.placed(self.items[index].area, self.items[index].scrolls)
    }

    /// With the ring around it.
    fn around(&self, index: Option<usize>) -> Rect {
        index.filter(|index| *index < self.items.len()).map_or(Rect::EMPTY, |index| self.area_at(index).grow(self.skin.px(3)))
    }

    fn scroll_bar(&self) -> Option<Rect> {
        let Scroller { area, all, at, .. } = self.scroller;
        if all <= area.h || area.h < 1 {
            return None;
        }
        let long = (area.h * area.h / all).max(self.skin.px(24));
        let y = area.y + (i64::from(at) * i64::from(area.h - long) / i64::from(all - area.h)) as i32;
        let wide = self.skin.px(4);
        let x = if self.skin.right_to_left { area.x + self.skin.px(4) } else { area.right() - self.skin.px(4) - wide };
        Some(Rect::new(x, y, wide, long))
    }

    fn scroll_bar_column(&self) -> Rect {
        let (area, wide) = (self.scroller.area, self.skin.px(12));
        let x = if self.skin.right_to_left { area.x } else { area.right() - wide };
        Rect { x, w: wide, ..area }
    }

    /// What the pointer is over.
    fn at(&self, p: Point) -> Option<usize> {
        let is_there = |index: &usize| {
            let item = &self.items[*index];
            let is_seen = item.is_shown && (item.is_enabled || item.tip_when_off);
            is_seen && self.area_at(*index).contains(p) && (!item.scrolls || self.scroller.area.contains(p))
        };
        (0..self.items.len()).find(is_there)
    }

    // The mouse

    fn hover(&mut self, index: Option<usize>) -> Rect {
        if self.hovered == index {
            return Rect::EMPTY;
        }
        let before = self.around(self.hovered).union(self.tip_area());
        (self.hovered, self.hovered_since) = (index, self.now);
        (self.tip_is_shown, self.tip_is_done) = (false, false);
        before.union(self.around(index))
    }

    fn forget_tip(&mut self) -> Rect {
        let before = self.tip_area();
        (self.tip_is_shown, self.tip_is_done) = (false, true);
        before
    }

    /// None when it is not on anything of the form.
    pub fn mouse(&mut self, mouse: Mouse) -> Option<Step> {
        self.now = mouse.now;
        if !matches!(mouse.what, What::Leave) {
            self.pointer = mouse.at;
        }
        let p = mouse.at;
        match mouse.what {
            What::Leave => {
                let redraw = self.hover(None);
                Some(Step { redraw, ..Step::default() })
            }
            What::Move => self.moved(p),
            What::Press(MouseButton::Left, clicks) => self.press(p, clicks, mouse.held),
            What::Press(MouseButton::Right, _) => self.press_right(p),
            What::Release(MouseButton::Left) => self.release(p),
            What::Wheel(away) if self.scroller.area.contains(p) => {
                let by = self.skin.px(WHEEL);
                let has_moved = self.scroll_to(self.scroller.at + if away { -by } else { by });
                let redraw = if has_moved { self.scroller.area.union(self.forget_tip()) } else { Rect::EMPTY };
                Some(Step { redraw: redraw.union(self.hover(self.at(p))), taken: true, event: None })
            }
            _ => self.at(p).map(|_| Step::default()),
        }
    }

    fn moved(&mut self, p: Point) -> Option<Step> {
        if let Some((from, at)) = self.scroller.held {
            let (area, long) = (self.scroller.area, self.scroll_bar().map_or(0, |bar| bar.h));
            let travel = f64::from((area.h - long).max(1));
            let to = at + (f64::from(p.y - from) * f64::from(self.scroller.all - area.h) / travel).round() as i32;
            self.scroll_to(to);
            return Some(Step { redraw: area, taken: true, event: None });
        }
        if let Some(index) = self.pressed {
            return Some(match self.items[index].control {
                Control::Slider { .. } => self.slide(index, p),
                Control::Field { .. } => {
                    let to = self.letter_at(index, p);
                    if let Control::Field { line, .. } = &mut self.items[index].control {
                        line.place(to, true);
                    }
                    Step { redraw: self.around(Some(index)), taken: true, event: None }
                }
                _ => {
                    let redraw = self.hover(self.at(p));
                    Step { redraw: redraw.union(self.around(Some(index))), taken: true, event: None }
                }
            });
        }
        let index = self.at(p);
        let redraw = self.hover(index);
        (index.is_some() || !redraw.is_empty()).then(|| Step { redraw, ..Step::default() })
    }

    fn press(&mut self, p: Point, clicks: u32, held: Modifiers) -> Option<Step> {
        if self.scroll_bar().is_some() && self.scroll_bar_column().contains(p) {
            // Beside the thumb it jumps there first.
            if let Some(bar) = self.scroll_bar().filter(|bar| !(bar.y..bar.bottom()).contains(&p.y)) {
                let (area, all) = (self.scroller.area, self.scroller.all);
                let part = f64::from(p.y - area.y - bar.h / 2) / f64::from((area.h - bar.h).max(1));
                self.scroll_to((part * f64::from(all - area.h)).round() as i32);
            }
            self.scroller.held = Some((p.y, self.scroller.at));
            return Some(Step { redraw: self.scroller.area, taken: true, event: None });
        }
        let index = self.at(p).filter(|index| self.items[*index].is_enabled)?;
        let before = self.around(self.focused).union(self.around(self.pressed)).union(self.forget_tip());
        (self.pressed, self.focused, self.shows_focus) = (Some(index), Some(index), false);
        let mut step = Step { taken: true, ..Step::default() };
        match self.items[index].control {
            Control::Slider { .. } => step = self.slide(index, p),
            Control::Field { .. } => {
                let to = self.letter_at(index, p);
                if let Control::Field { line, .. } = &mut self.items[index].control {
                    match clicks {
                        1 => line.place(to, held.shift),
                        2 => line.select_word(to),
                        _ => line.select_all(),
                    }
                }
                if clicks > 1 {
                    self.pressed = None;
                }
            }
            // As in Windows, a menu opens before the button is let go.
            Control::Choice { .. } => {
                self.pressed = None;
                step.event = Some(self.opened(index));
            }
            _ => {}
        }
        step.redraw = step.redraw.union(before).union(self.around(Some(index)));
        Some(step)
    }

    /// A field has a menu. It gets the keyboard, because that is where what is chosen goes.
    fn press_right(&mut self, p: Point) -> Option<Step> {
        let index = self.at(p)?;
        if !self.items[index].is_enabled || !matches!(self.items[index].control, Control::Field { .. }) {
            return Some(Step::default());
        }
        let to = self.letter_at(index, p);
        let before = self.around(self.focused).union(self.forget_tip());
        (self.pressed, self.focused, self.shows_focus) = (None, Some(index), false);
        if let Control::Field { line, .. } = &mut self.items[index].control {
            line.point_at(to);
        }
        let step = self.text_menu(index, p);
        Some(Step { redraw: step.redraw.union(before), ..step })
    }

    fn text_menu(&self, index: usize, at: Point) -> Step {
        let Control::Field { line, .. } = &self.items[index].control else { return Step::default() };
        Step { redraw: self.around(Some(index)), event: Some(Event::TextMenu(line.menu(at, &*self.skin.words))), taken: true }
    }

    /// From the menu of a field. None when it is from another one.
    pub fn menu_chosen(&mut self, id: &str) -> Option<Step> {
        if !is_of_text(id) {
            return None;
        }
        let index = self.focused.filter(|index| self.can_have_focus(*index));
        let did = index.and_then(|index| match &mut self.items[index].control {
            Control::Field { line, .. } => line.menu_chosen(id).map(|did| self.after_field(index, did)),
            _ => None,
        });
        Some(did.unwrap_or_default())
    }

    fn after_field(&self, index: usize, did: Did) -> Step {
        let event = match did {
            Did::Nothing => return Step::default(),
            Did::Moved => None,
            Did::Changed => Some(Event::Changed(self.items[index].id)),
            // The caller asks for the text again whenever something was typed or copied.
            Did::Copied(text) | Did::Cut(text) => Some(Event::Copy(text)),
            Did::Paste => Some(Event::Paste),
        };
        Step { redraw: self.around(Some(index)), event, taken: true }
    }

    fn opened(&self, index: usize) -> Event {
        let area = self.area_at(index);
        Event::Opened(self.items[index].id, Point { x: area.x, y: area.bottom() })
    }

    fn release(&mut self, p: Point) -> Option<Step> {
        if self.scroller.held.take().is_some() {
            return Some(Step { redraw: self.scroller.area, taken: true, event: None });
        }
        let index = self.pressed.take()?;
        let is_there = self.at(p) == Some(index);
        let redraw = self.around(Some(index)).union(self.hover(self.at(p)));
        let is_moved = matches!(self.items[index].control, Control::Slider { .. } | Control::Field { .. });
        let event = if is_there && !is_moved { self.click(index) } else { None };
        Some(Step { redraw, event, taken: true })
    }

    fn click(&mut self, index: usize) -> Option<Event> {
        let item = &mut self.items[index];
        match &mut item.control {
            Control::Button { .. } | Control::Tile { .. } => Some(Event::Clicked(item.id)),
            Control::Check { is_on } | Control::Switch { is_on } => {
                *is_on = !*is_on;
                Some(Event::Changed(item.id))
            }
            Control::Choice { .. } => Some(self.opened(index)),
            Control::Slider { .. } | Control::Field { .. } | Control::Own => None,
        }
    }

    fn slide(&mut self, index: usize, p: Point) -> Step {
        let (area, is_mirrored) = (self.area_at(index), self.skin.right_to_left);
        let end = self.skin.px(10);
        let part = (f64::from(p.x - area.x - end) / f64::from((area.w - end * 2).max(1))).clamp(0.0, 1.0);
        let part = if is_mirrored { 1.0 - part } else { part };
        let item = &mut self.items[index];
        if let Control::Slider { value, from, to } = &mut item.control {
            *value = *from + part * (*to - *from);
        }
        let id = item.id;
        Step { redraw: self.around(Some(index)), event: Some(Event::Changed(id)), taken: true }
    }

    // Text

    fn inside_field(&self, index: usize) -> Rect {
        let area = self.area_at(index);
        Rect { x: area.x + self.skin.px(11), w: area.w - self.skin.px(11) * 2, ..area }
    }

    /// How far the text starts from the left of the inside. A long one moves, so its caret is seen.
    fn field_shift(&self, index: usize, line: &Line, always_left: bool) -> i32 {
        let (inside, style) = (self.inside_field(index), body(&self.skin.look));
        let shown = line.shown();
        let caret = carets(&self.edges(line)).get(line.caret()).copied().unwrap_or(0);
        self.skin.with_fonts(|fonts| {
            let wide = fonts.measure(&shown, &style).0;
            if wide < inside.w {
                return if self.skin.right_to_left && !always_left { inside.w - wide - 1 } else { 0 };
            }
            -(caret + 1 - inside.w).max(0)
        })
    }

    fn letter_at(&self, index: usize, p: Point) -> usize {
        let Control::Field { line, always_left, .. } = &self.items[index].control else { return 0 };
        let x = p.x - self.inside_field(index).x - self.field_shift(index, line, *always_left);
        closest(&self.edges(line), x)
    }

    /// Where the letters of a field are, from the start of its text.
    fn edges(&self, line: &Line) -> Vec<(i32, i32)> {
        self.skin.with_fonts(|fonts| fonts.edges(&line.shown(), &body(&self.skin.look)))
    }

    fn change_field(&mut self, change: impl FnOnce(&mut Line)) -> Step {
        let Some(index) = self.focused.filter(|index| self.items[*index].is_enabled) else { return Step::default() };
        let item = &mut self.items[index];
        let Control::Field { line, .. } = &mut item.control else { return Step::default() };
        change(line);
        let id = item.id;
        Step { redraw: self.around(Some(index)), event: Some(Event::Changed(id)), taken: true }
    }

    pub fn text(&mut self, text: &str) -> Step {
        self.change_field(|line| line.insert(text))
    }

    pub fn compose(&mut self, text: &str, caret: usize) -> Step {
        let mut step = self.change_field(|line| line.compose(text, caret));
        // Nothing is written yet.
        step.event = None;
        step
    }

    /// What is seen of it now.
    pub fn readable(&self) -> Vec<Readable> {
        let seen = |area: Rect, scrolls: bool| if scrolls { self.placed(area, true).intersect(self.scroller.area) } else { area };
        // The label of a control is its name already.
        let is_label = |text: &Text| self.items.iter().any(|item| item.is_shown && item.name == text.text);
        let texts = self.texts.iter().filter(|text| !is_label(text)).map(|text| Readable::new(Role::Text, &text.text, "", seen(text.area, text.scrolls)));
        let items = self.items.iter().enumerate().filter(|(_, item)| item.is_shown).filter_map(|(index, item)| {
            let (role, value, is_on) = match &item.control {
                Control::Button { .. } => (Role::Button, String::new(), false),
                Control::Tile { is_on, .. } => (Role::Button, String::new(), *is_on),
                Control::Field { line, .. } => (Role::Field, line.shown(), false),
                Control::Check { is_on } | Control::Switch { is_on } => (Role::Check, String::new(), *is_on),
                Control::Slider { value, .. } => (Role::Slider, format!("{value:.0}"), false),
                Control::Choice { chosen } => (Role::Choice, chosen.clone(), false),
                Control::Own => return None,
            };
            let help = item.tip.as_deref().filter(|tip| *tip != item.name).unwrap_or_default();
            let part = Readable::new(role, &item.name, help, seen(item.area, item.scrolls));
            Some(Readable { value, is_on, is_off: !item.is_enabled, has_focus: self.focused == Some(index), ..part })
        });
        texts.chain(items).filter(|part| !part.place.is_empty()).collect()
    }

    pub fn caret_area(&self) -> Option<Rect> {
        let index = self.focused?;
        let Control::Field { line, always_left, .. } = &self.items[index].control else { return None };
        let inside = self.inside_field(index);
        let x = inside.x + self.field_shift(index, line, *always_left) + carets(&self.edges(line)).get(line.caret()).copied().unwrap_or(0);
        Some(Rect::new(x, inside.y + self.skin.px(7), self.skin.px(1), inside.h - self.skin.px(7) * 2))
    }

    // The keyboard

    fn can_have_focus(&self, index: usize) -> bool {
        self.items[index].is_shown && self.items[index].is_enabled
    }

    /// Of tiles, Tab only goes to the chosen one. The arrows go to the others.
    fn is_stop(&self, index: usize) -> bool {
        let item = &self.items[index];
        let is_tile = |item: &Item| matches!(item.control, Control::Tile { .. });
        if !self.can_have_focus(index) || !is_tile(item) {
            return self.can_have_focus(index);
        }
        let group = || (0..self.items.len()).filter(|i| self.items[*i].id.0 == item.id.0 && self.can_have_focus(*i));
        let chosen = group().find(|i| matches!(self.items[*i].control, Control::Tile { is_on: true, .. }));
        chosen.or_else(|| group().next()) == Some(index)
    }

    fn move_focus(&mut self, index: usize) -> Step {
        let before = self.around(self.focused);
        (self.focused, self.shows_focus) = (Some(index), true);
        if let Control::Field { line, .. } = &mut self.items[index].control {
            line.select_all();
        }
        let mut redraw = before.union(self.around(Some(index)));
        if self.items[index].scrolls {
            let (area, view, room) = (self.items[index].area, self.scroller.area, self.skin.px(8));
            let at = self.scroller.at;
            let to = if area.y - room < at { area.y - room } else if area.bottom() + room > at + view.h { area.bottom() + room - view.h } else { at };
            if self.scroll_to(to) {
                redraw = redraw.union(view);
            }
        }
        Step { redraw, taken: true, event: None }
    }

    fn tab(&mut self, back: bool) -> Step {
        let count = self.items.len() as i32;
        let from = self.focused.map_or(if back { count } else { -1 }, |index| index as i32);
        let next = (1..=count).map(|by| (from + if back { -by } else { by }).rem_euclid(count.max(1)) as usize).find(|index| self.is_stop(*index));
        next.map_or_else(Step::default, |index| self.move_focus(index))
    }

    /// The closest one of the same kind in the direction of an arrow.
    fn beside(&self, index: usize, code: u32) -> Option<usize> {
        let here = self.items[index].area;
        let away = |i: usize| {
            let there = self.items[i].area;
            let (x, y) = (there.x - here.x, there.y - here.y);
            let is_there = match code {
                keys::LEFT => y == 0 && x < 0,
                keys::RIGHT => y == 0 && x > 0,
                keys::UP => y < 0,
                _ => y > 0,
            };
            is_there.then_some(if y == 0 { x.abs() } else { y.abs() * 1000 + x.abs() })
        };
        let others = (0..self.items.len()).filter(|i| self.items[*i].id.0 == self.items[index].id.0 && self.can_have_focus(*i));
        others.filter_map(|i| away(i).map(|away| (away, i))).min().map(|(_, i)| i)
    }

    pub fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Step {
        self.now = now;
        match code {
            keys::TAB if !held.ctrl && !held.alt => return self.tab(held.shift),
            keys::ESCAPE => return Step { event: Some(Event::Cancelled), taken: true, ..Step::default() },
            _ => {}
        }
        let focused = self.focused.filter(|index| self.can_have_focus(*index));
        // A button with the focus is what Enter presses. Anywhere else it accepts.
        if code == keys::ENTER && !held.alt {
            let button = focused.filter(|index| self.shows_focus && matches!(self.items[*index].control, Control::Button { .. }));
            let event = button.map_or(Some(Event::Accepted), |index| self.click(index));
            return Step { event, taken: true, ..Step::default() };
        }
        let Some(index) = focused else { return Step::default() };
        let id = self.items[index].id;
        let arrow = match code {
            keys::LEFT | keys::RIGHT if self.skin.right_to_left => if code == keys::LEFT { 1 } else { -1 },
            keys::LEFT => -1,
            keys::RIGHT => 1,
            _ => 0,
        };
        if let Control::Field { line, always_left } = &self.items[index].control {
            if keys::opens_menu(code, held) {
                let at = self.caret_area().unwrap_or(self.area_at(index));
                return self.text_menu(index, Point { x: at.x, y: at.bottom() });
            }
            let row = line.row(&self.edges(line), self.skin.right_to_left && !always_left);
            let Control::Field { line, .. } = &mut self.items[index].control else { return Step::default() };
            let did = line.key(code, held, row);
            return self.after_field(index, did);
        }
        match &mut self.items[index].control {
            Control::Slider { value, from, to } if !held.ctrl && !held.alt => {
                let all = *to - *from;
                let new = match code {
                    keys::LEFT | keys::RIGHT => *value + all / 20.0 * f64::from(arrow),
                    keys::DOWN => *value - all / 20.0,
                    keys::UP => *value + all / 20.0,
                    PAGE_UP => *value + all / 5.0,
                    PAGE_DOWN => *value - all / 5.0,
                    keys::HOME => *from,
                    keys::END => *to,
                    _ => return Step::default(),
                };
                *value = new.clamp(*from, *to);
                self.shows_focus = true;
                Step { redraw: self.around(Some(index)), event: Some(Event::Changed(id)), taken: true }
            }
            Control::Choice { .. } => {
                let event = match code {
                    keys::SPACE | F4 => self.opened(index),
                    keys::DOWN | keys::UP if held.alt => self.opened(index),
                    keys::DOWN => Event::Stepped(id, 1),
                    keys::UP => Event::Stepped(id, -1),
                    keys::RIGHT | keys::LEFT => Event::Stepped(id, arrow),
                    _ => return Step::default(),
                };
                Step { redraw: self.around(Some(index)), event: Some(event), taken: true }
            }
            Control::Tile { .. } if matches!(code, keys::LEFT | keys::RIGHT | keys::UP | keys::DOWN) => {
                self.beside(index, code).map_or(Step { taken: true, ..Step::default() }, |next| self.move_focus(next))
            }
            _ if code == keys::SPACE && !held.ctrl && !held.alt => {
                let event = self.click(index);
                self.shows_focus = true;
                Step { redraw: self.around(Some(index)), event, taken: true }
            }
            _ => Step::default(),
        }
    }

    // Tips

    fn tip_text(&self) -> Option<&str> {
        let item = &self.items[self.hovered?];
        item.tip.as_deref()
    }

    fn tip_area(&self) -> Rect {
        let (Some(text), Some(index), true) = (self.tip_text(), self.hovered, self.tip_is_shown) else { return Rect::EMPTY };
        let look = &self.skin.look;
        let size = self.skin.with_fonts(|fonts| labels::tip(look, fonts, text));
        labels::place_tip(look, size, self.area_at(index), self.area_at(index), self.all())
    }

    pub fn next_tick(&self) -> Option<u64> {
        let waits = self.tip_text().is_some() && !self.tip_is_shown && !self.tip_is_done && self.pressed.is_none();
        waits.then(|| TIP_DELAY.saturating_sub(self.now.saturating_sub(self.hovered_since)).max(1))
    }

    /// Returns what looks different.
    pub fn tick(&mut self, now: u64) -> Rect {
        self.now = now;
        if self.next_tick().is_none() || now < self.hovered_since + TIP_DELAY {
            return Rect::EMPTY;
        }
        self.tip_is_shown = true;
        self.tip_area()
    }

    pub fn cursor(&self) -> Cursor {
        match self.pressed.or(self.hovered).map(|index| &self.items[index].control) {
            Some(Control::Field { .. }) => Cursor::Text,
            Some(Control::Tile { .. }) => Cursor::Hand,
            _ => Cursor::Arrow,
        }
    }

    // Drawing

    pub fn draw(&mut self, to: &mut [u32], clip: Rect) {
        for scrolls in [false, true] {
            let clip = if scrolls { clip.intersect(self.scroller.area) } else { clip };
            if clip.is_empty() {
                continue;
            }
            let mut canvas = Canvas::new(to, self.size.0, self.size.1, clip);
            let (look, fonts, mut icons) = (self.skin.look, self.skin.fonts.clone(), std::mem::take(&mut self.icons));
            let side = if self.skin.right_to_left { Side::Right } else { Side::Left };
            for text in self.texts.iter().filter(|text| text.scrolls == scrolls) {
                let area = self.placed(text.area, scrolls);
                if !area.intersect(clip).is_empty() {
                    let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts.borrow_mut(), icons: &mut icons };
                    let shown = ink.shortened(&text.text, &text.style, area.w);
                    ink.text(&shown, &text.style, area, side, text.color);
                }
            }
            for index in 0..self.items.len() {
                let item = &self.items[index];
                if item.is_shown && item.scrolls == scrolls && !self.around(Some(index)).intersect(clip).is_empty() {
                    self.draw_item(&mut canvas, &mut icons, index);
                }
            }
            if let Some(bar) = self.scroll_bar().filter(|_| scrolls) {
                canvas.fill_round(bar, bar.w as f32 / 2.0, faded(look.text, 139));
            }
            self.icons = icons;
        }
    }

    /// Over everything else.
    pub fn draw_tip(&self, to: &mut [u32], clip: Rect) {
        let at = self.tip_area();
        if let (Some(text), false) = (self.tip_text(), at.intersect(clip).is_empty()) {
            let mut canvas = Canvas::new(to, self.size.0, self.size.1, clip);
            self.skin.with_fonts(|fonts| labels::draw_tip(&mut canvas, &self.skin.look, fonts, text, at));
        }
    }

    fn draw_item(&self, canvas: &mut Canvas, icons: &mut Icons, index: usize) {
        let (item, area, look) = (&self.items[index], self.area_at(index), &self.skin.look);
        let is_hovered = self.hovered == Some(index) && item.is_enabled;
        let is_pressed = self.pressed == Some(index) && is_hovered;
        let is_focused = self.focused == Some(index);
        let rtl = self.skin.right_to_left;
        let shift = match &item.control {
            Control::Field { line, always_left, .. } => self.field_shift(index, line, *always_left),
            _ => 0,
        };
        let inside = self.inside_field(index);
        let fonts = self.skin.fonts.clone();
        let mut fonts = fonts.borrow_mut();
        let mut ink = Ink { to: canvas, look, fonts: &mut *fonts, icons };
        let (style, radius) = (body(look), CONTROL_RADIUS as f32 * look.scale);
        let text_color = if item.is_enabled { look.text } else { look.ink(93, 92) };
        let side = if rtl { Side::Right } else { Side::Left };
        let fill = |ink: &mut Ink, area: Rect, color: Color| {
            ink.control(area, color);
            ink.to.edge(area, radius, look);
        };
        let plain = |ink: &mut Ink, area: Rect| {
            let color = if !item.is_enabled { look.ink(11, 6) } else if is_pressed { look.ink(8, 8) } else if is_hovered { look.ink(21, 22) } else { look.ink(15, 13) };
            fill(ink, area, color);
        };
        // A box and a switch are at the start, with their name after it.
        let box_at = |wide: i32, high: i32| Rect::new(if rtl { area.right() - wide } else { area.x }, area.y + (area.h - high) / 2, wide, high);
        let after = |wide: i32| if rtl { Rect { w: area.w - wide, ..area } } else { Rect { x: area.x + wide, w: area.w - wide, ..area } };
        match &item.control {
            Control::Button { paint, icon, shows_name } => {
                let color = match paint {
                    _ if *paint == Paint::Plain || !item.is_enabled => {
                        plain(&mut ink, area);
                        text_color
                    }
                    Paint::Plain | Paint::Accent => {
                        ink.accent_button(area, is_hovered, is_pressed);
                        look.on_accent
                    }
                    Paint::Danger => {
                        // A theme with high contrast has no colors of its own beside.
                        let red = if self.skin.has_contrast { look.accent } else if is_dark(look) { Color::rgb(255, 153, 164) } else { Color::rgb(196, 43, 28) };
                        ink.control(area, faded(red, if is_pressed { 204 } else if is_hovered { 230 } else { 255 }));
                        look.on_accent
                    }
                };
                match icon {
                    Some(icon) if *shows_name => {
                        let (edge, size, gap) = (look.px(12), look.px(16), look.px(8));
                        let at = Rect { x: if rtl { area.right() - edge - size } else { area.x + edge }, w: size, ..area };
                        ink.icon(icon, false, size, at, color);
                        let rest = area.w - edge * 2 - size - gap;
                        let name = Rect { x: if rtl { area.x + edge } else { area.x + edge + size + gap }, w: rest, ..area };
                        let shown = ink.shortened(&item.name, &style, rest);
                        ink.text(&shown, &style, name, side, color);
                    }
                    Some(icon) => ink.icon(icon, false, look.px(16), area, color),
                    None => {
                        let shown = ink.shortened(&item.name, &style, area.w - look.px(8));
                        ink.text(&shown, &style, area, Side::Middle, color);
                    }
                }
            }
            Control::Field { line: typed, .. } => {
                let is_focused = is_focused && item.is_enabled;
                fill(&mut ink, area, look.ink(15, 13));
                if is_focused {
                    let below = area.bottom() - look.px(2);
                    ink.to.fill_round_with(area, radius, |_, y| if y >= below { look.accent } else { faded(look.accent, 0) });
                }
                let shown = typed.shown();
                let edges = ink.fonts.edges(&shown, &style);
                if is_focused {
                    for (left, right) in parts(&edges, typed.selection()) {
                        let part = Rect::edges(inside.x + shift + left, area.y + look.px(6), inside.x + shift + right, area.bottom() - look.px(6));
                        ink.to.fill(part.intersect(inside), faded(look.accent, 90));
                    }
                    for (left, right) in parts(&edges, typed.composed()) {
                        let part = Rect::edges(inside.x + shift + left, area.bottom() - look.px(7), inside.x + shift + right, area.bottom() - look.px(6));
                        ink.to.fill(part.intersect(inside), look.text);
                    }
                }
                let mask = ink.fonts.draw(&shown, &style);
                let (hidden, start) = ((-shift).max(0), shift.max(0));
                let at = Rect::new(inside.x + start, area.y + (area.h - mask.height) / 2, (mask.width - hidden).min(inside.w - start).max(0), mask.height);
                ink.to.fill_mask(&cut(&mask.cover, mask.width, hidden, at.w), at, text_color);
                if is_focused {
                    let caret = carets(&edges).get(typed.caret()).copied().unwrap_or(0);
                    ink.to.fill(Rect::new(inside.x + shift + caret, area.y + look.px(7), look.px(1), area.h - look.px(7) * 2), look.text);
                }
            }
            Control::Check { is_on } => {
                let at = box_at(look.px(20), look.px(20));
                if *is_on {
                    ink.accent_button(at, is_hovered, is_pressed);
                    ink.icon("check", false, look.px(14), at, look.on_accent);
                } else {
                    plain(&mut ink, at);
                    ink.ring((at.x as f32 + 0.5, at.y as f32 + 0.5, at.w as f32 - 1.0, at.h as f32 - 1.0), radius - 0.5, 1.0, look.muted);
                }
                ink.text(&item.name, &style, after(look.px(28)), side, text_color);
            }
            Control::Switch { is_on } => {
                let at = box_at(look.px(40), look.px(20));
                let (round, right) = (at.h as f32 / 2.0, *is_on != rtl);
                let middle = if right { at.right() as f32 - round } else { at.x as f32 + round };
                let dot = (if is_hovered { 7.0 } else { 6.0 }) * look.scale;
                if *is_on {
                    ink.round(floats(at), round, if is_hovered { faded(look.accent, 230) } else { look.accent });
                    ink.dot((middle, at.y as f32 + round), dot, look.on_accent);
                } else {
                    if is_hovered {
                        ink.round(floats(at), round, look.hover);
                    }
                    ink.ring((at.x as f32 + 0.5, at.y as f32 + 0.5, at.w as f32 - 1.0, at.h as f32 - 1.0), round - 0.5, 1.0, secondary(look));
                    ink.dot((middle, at.y as f32 + round), dot, secondary(look));
                }
                ink.text(&item.name, &style, after(look.px(48)), side, text_color);
            }
            Control::Slider { value, from, to } => {
                let part = ((value - from) / (to - from)) as f32;
                let (end, thick, middle) = (look.px(10) as f32, 4.0 * look.scale, area.y as f32 + area.h as f32 / 2.0);
                let (left, long) = (area.x as f32 + end, area.w as f32 - end * 2.0);
                let thumb = left + if rtl { 1.0 - part } else { part } * long;
                let done = if rtl { (thumb, left + long - thumb) } else { (left, thumb - left) };
                ink.round((left, middle - thick / 2.0, long, thick), thick / 2.0, look.muted);
                ink.round((done.0, middle - thick / 2.0, done.1.max(thick), thick), thick / 2.0, look.accent);
                let back = if is_dark(look) { Color::rgb(69, 69, 69) } else { Color::rgb(255, 255, 255) };
                ink.dot((thumb, middle), end, back);
                ink.ring((thumb - end + 0.5, middle - end + 0.5, end * 2.0 - 1.0, end * 2.0 - 1.0), end - 0.5, 1.0, faded(look.text, 36));
                ink.dot((thumb, middle), (if is_pressed { 5.0 } else if is_hovered { 7.0 } else { 6.0 }) * look.scale, look.accent);
            }
            Control::Choice { chosen } => {
                plain(&mut ink, area);
                let (edge, arrow) = (look.px(12), look.px(32));
                let text = Rect { x: if rtl { area.x + arrow } else { area.x + edge }, w: area.w - edge - arrow, ..area };
                let shown = ink.shortened(chosen, &style, text.w);
                ink.text(&shown, &style, text, side, text_color);
                ink.icon("chevron", false, look.px(12), Rect { x: if rtl { area.x } else { area.right() - arrow }, w: arrow, ..area }, secondary(look));
            }
            Control::Tile { picture, icon, is_on } => {
                let within = area.grow(-look.px(4));
                if let Some(picture) = picture {
                    let color = |x: i32, y: i32| {
                        let (x, y) = ((x - within.x).clamp(0, picture.width - 1), (y - within.y).clamp(0, picture.height - 1));
                        let [b, g, r, a] = picture.pixels[(y * picture.width + x) as usize].to_le_bytes();
                        Color::argb(a, r, g, b)
                    };
                    ink.to.fill_round_with(within, radius, color);
                } else {
                    ink.control(within, Color::argb(40, 128, 128, 128));
                }
                if let Some(icon) = icon {
                    ink.icon(icon, false, look.px(16), area, look.text);
                }
                let ring = if is_focused && self.shows_focus {
                    Some(look.text)
                } else if *is_on {
                    Some(look.accent)
                } else {
                    is_hovered.then_some(look.muted)
                };
                if let Some(color) = ring {
                    let wide = 2.0 * look.scale;
                    let (x, y, w, h) = floats(area);
                    ink.ring((x + wide / 2.0, y + wide / 2.0, w - wide, h - wide), 7.0 * look.scale, wide, color);
                }
                return;
            }
            Control::Own => return,
        }
        if is_focused && self.shows_focus && !matches!(item.control, Control::Field { .. }) {
            ink.focus_ring(area);
        }
    }

    /// The start of a text that does not fit.
    pub fn shortened(&self, text: &str, style: &Style, width: i32) -> String {
        self.skin.with_fonts(|fonts| shortened(fonts, text, style, width))
    }
}

const PAGE_UP: u32 = 0x21;
const PAGE_DOWN: u32 = 0x22;
const F4: u32 = 0x73;
