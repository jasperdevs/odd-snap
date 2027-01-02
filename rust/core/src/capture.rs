//! The capture screen: the frozen picture, what is chosen on it, and the bar.

use crate::area::{self, Resizer};
use crate::bar::{Action, Bar};
use crate::canvas::Canvas;
use crate::controls::{Button, Controls};
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::labels;
use crate::parts;
use crate::prompt::{Prompt, PromptBar};
use crate::readable::{name_and_key, Readable};
use crate::region::{Region, Rows};
use crate::shape;
use crate::text::Fonts;
use crate::tool_menu::{Item, ToolMenu};
use crate::tools::{Kind, ALL};
use std::cell::RefCell;
use std::rc::Rc;
use crate::look::{Color, Look, DIM, FRAME_EDGE, FRAME_LINE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Cancelled,
    /// In pixels of the picture.
    Area(Rect),
    /// The same, but exactly what one window covers.
    Window(Rect),
    /// The same as an area, but to read text or a code from it, or to make a sticker of it: `ocr`, `scan` or `sticker`.
    Use(&'static str, Rect),
    /// The color of this pixel.
    Color(Point),
    /// Drawn by hand: a closed line in pixels of the picture.
    Shape(Vec<Point>),
    /// For the prompt: the area, the place of the format, and where the user put the controls, if they did.
    Prepared(Rect, usize, Option<Rect>),
    /// Starts something else, like a recording.
    Start(&'static str),
}

/// What has to be drawn again after something happened, and whether it is over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use = "something would not be drawn again"]
pub struct Change {
    pub redraw: Rect,
    pub outcome: Option<Outcome>,
}

/// A window below the capture screen, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub area: Rect,
    /// Not for menus and the like. They only cover what is below them.
    pub can_be_taken: bool,
}

/// The shape of an area that is chosen from its middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CenterShape {
    Free,
    /// Width and height, like 16 and 9.
    Ratio(u8, u8),
}

impl CenterShape {
    /// The numbers of the settings file.
    pub fn from(number: u64) -> Self {
        match number {
            1 => Self::Ratio(1, 1),
            2 => Self::Ratio(16, 9),
            3 => Self::Ratio(4, 3),
            4 => Self::Ratio(3, 2),
            5 => Self::Ratio(9, 16),
            _ => Self::Free,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub magnifier: bool,
    pub guides: bool,
    pub center_shape: CenterShape,
    /// In pixels of the picture.
    pub monitors: Vec<Rect>,
    /// The same without taskbars. The bar goes to the one with the pointer.
    pub works: Vec<Rect>,
    /// How everything looks on each of these, as monitors can have different scaling. Empty when it is the same everywhere.
    pub looks: Vec<Look>,
    /// Where the picture is on the screens.
    pub origin: Point,
    /// The language of the user is written that way.
    pub right_to_left: bool,
    /// An area can be changed before it is taken. The texts are for "Capture" and "Cancel".
    pub adjust: Option<[String; 2]>,
    /// This is not for a screenshot. There is no bar with tools then.
    pub prompt: Option<Prompt>,
}

/// What a button of the bar or its menu says, in the language of the user.
#[derive(Clone, Debug)]
pub struct Named {
    pub action: Action,
    /// The name and the keys, like "Text  (T)".
    pub tip: String,
    /// Only the shortcut, for the menu.
    pub key: String,
}

/// An area that is not taken yet.
struct Adjust {
    resizer: Resizer,
    controls: Controls,
    /// The second press of a double click is not over yet.
    takes_on_release: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Left,
    Up,
    Right,
    Down,
    /// To the next format of a recording, or with Shift to the one before.
    Tab,
    /// These are only for the menu.
    Home,
    End,
    Space,
}

/// What the pointer should look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Cross,
    Arrow,
    Hand,
    Move,
    /// Between these sides: left with right, top with bottom, and the two corners.
    Sideways,
    UpAndDown,
    /// From the left top to the right bottom.
    Falling,
    Rising,
}

pub struct CaptureScreen {
    size: Rect,
    look: Look,
    options: Options,
    fonts: Rc<RefCell<dyn Fonts>>,
    bar: Bar,
    prompt: Option<PromptBar>,
    tool: &'static str,
    color: Color,
    hovered: Option<usize>,
    names: Vec<Named>,
    tip_is_shown: bool,
    pointer: Option<Point>,
    /// Whether Shift is down.
    shift: bool,
    pressed_button: Option<usize>,
    /// A tool or the colors, until someone asks.
    pressed: Option<Action>,
    /// The tools that are not on the bar.
    menu: Option<ToolMenu>,
    /// The part of the screen that has the bar.
    work: Rect,
    from: Option<Point>,
    /// It moved far enough from there to be no click.
    dragged: bool,
    chosen: Rect,
    /// From the top one down.
    windows: Vec<Window>,
    /// The window that a click takes.
    outlined: Rect,
    /// How many steps inside of the window the outline is.
    steps: usize,
    /// The parts of this window around this point, from the largest.
    parts: Option<(Rect, Point, Vec<Rect>)>,
    adjust: Option<Adjust>,
    /// What is drawn with the freeform tool.
    drawn: Vec<Point>,
}

/// A smaller one is a click that slipped.
const SMALLEST: i32 = 3;
const HANDLE: i32 = 9;
/// How large a handle is for the pointer.
const HANDLE_REACH: i32 = 22;

/// What can be seen of a capture screen, without the picture below it.
#[derive(Clone, Debug)]
pub struct Looks {
    scale: f32,
    lit: Option<Rect>,
    drawn: Vec<Point>,
    guides: Option<Point>,
    bar: Option<(Rect, &'static str, Option<usize>, Color)>,
    /// Labels, handles, tips and menus.
    pieces: Vec<Rect>,
}

impl CaptureScreen {
    pub fn new(width: i32, height: i32, bar: Bar, look: Look, mut options: Options, fonts: Rc<RefCell<dyn Fonts>>) -> Self {
        let prompt = options.prompt.take().map(|prompt| PromptBar::new(prompt, &look, &mut *fonts.borrow_mut()));
        let size = Rect::new(0, 0, width, height);
        let middle = Point { x: bar.area.x + bar.area.w / 2, y: bar.area.y + bar.area.h / 2 };
        let work = options.works.iter().find(|work| work.contains(middle)).copied().unwrap_or(size);
        Self {
            size,
            look,
            options,
            fonts,
            bar,
            prompt,
            tool: "rect",
            color: Color::rgb(255, 0, 0),
            hovered: None,
            names: Vec::new(),
            tip_is_shown: false,
            pointer: None,
            shift: false,
            pressed_button: None,
            pressed: None,
            menu: None,
            work,
            from: None,
            dragged: false,
            chosen: Rect::EMPTY,
            windows: Vec::new(),
            outlined: Rect::EMPTY,
            steps: 0,
            parts: None,
            adjust: None,
            drawn: Vec::new(),
        }
    }

    pub fn set_windows(&mut self, windows: Vec<Window>) {
        self.windows = windows;
        for window in &mut self.windows {
            window.area = window.area.intersect(self.size);
        }
    }

    /// What stays light: what is dragged, or else the window that a click takes.
    fn lit(&self) -> Rect {
        if self.dragged { self.chosen } else { self.outlined }
    }

    /// It makes an area square, also when the mouse stands still.
    pub fn set_shift(&mut self, shift: bool) -> Change {
        if std::mem::replace(&mut self.shift, shift) == shift || !self.is_choosing() || self.tool == "free" {
            return Change::default();
        }
        // Before the first move it is still a click.
        match self.pointer.filter(|_| self.dragged) {
            Some(p) => self.with_labels(|s| s.moved(p)),
            None => Change::default(),
        }
    }

    /// One for each tool and each other button.
    pub fn set_names(&mut self, names: Vec<Named>) {
        self.names = names;
    }

    fn name_of(&self, action: Action) -> Option<&Named> {
        self.names.iter().find(|named| named.action == action)
    }

    /// Whether `show_tip` should be called a moment later, if the pointer is still there.
    pub fn waits_for_tip(&self) -> bool {
        !self.tip_is_shown && self.menu.is_none() && self.is_over_button()
    }

    fn is_over_button(&self) -> bool {
        self.adjust.as_ref().map_or(self.hovered.is_some(), |adjust| adjust.controls.is_over_button())
    }

    pub fn show_tip(&mut self) -> Change {
        self.with_labels(|s| {
            s.tip_is_shown = s.menu.is_none() && s.is_over_button();
            Change::default()
        })
    }

    /// The tip next to its button, and its text.
    fn tip(&self) -> Option<(Rect, String)> {
        if !self.tip_is_shown {
            return None;
        }
        match &self.adjust {
            Some(adjust) => {
                let (text, button) = adjust.controls.tip()?;
                let size = labels::tip(&self.look, &mut *self.fonts.borrow_mut(), &text);
                Some((adjust.controls.place_of_tip(size, button), text))
            }
            None if self.bar_is_hidden() => None,
            None => {
                let (action, button) = self.bar.buttons[self.hovered?];
                let text = self.name_of(action)?.tip.clone();
                let size = labels::tip(&self.look, &mut *self.fonts.borrow_mut(), &text);
                let anchor = self.bar.side.across(button, self.bar.area);
                Some((self.bar.side.place(anchor, size, self.look.px(8), self.look.px(4), self.size), text))
            }
        }
    }

    pub fn bar(&self) -> &Bar {
        &self.bar
    }

    pub fn tool(&self) -> &'static str {
        self.tool
    }

    /// How it looks now, to find out later what changed.
    pub fn looks(&self) -> Looks {
        let (size, lens) = self.labels();
        let mut pieces = vec![size, lens];
        if let Some(adjust) = &self.adjust {
            let reach = self.look.px(HANDLE) / 2 + 2;
            pieces.extend(self.handles(adjust.resizer.area).into_iter().map(|at| Rect::new(at.x, at.y, 1, 1).grow(reach)));
            pieces.push(adjust.controls.area);
        }
        pieces.extend(self.tip().map(|(at, _)| at));
        pieces.extend(self.menu.as_ref().map(|menu| menu.area));
        pieces.extend(self.prompt.as_ref().filter(|_| self.prompt_is_shown()).map(|prompt| prompt.area));
        Looks {
            scale: self.look.scale,
            lit: Some(self.lit()).filter(|lit| is_shown(*lit)),
            drawn: self.drawn.clone(),
            guides: self.pointer.filter(|_| self.guides_are_shown()),
            bar: (!self.bar_is_hidden()).then_some((self.bar.area, self.tool, self.hovered, self.color)),
            pieces,
        }
    }

    /// Where it looks different now. Small things count as different whenever they are there. What is below it, the
    /// picture of the screen, is not looked at.
    pub fn changed_since(&self, before: &Looks) -> Region {
        let now = self.looks();
        let mut changed = Region::default();
        if before.scale != now.scale || before.lit.is_some() != now.lit.is_some() || encloses(&before.drawn) != encloses(&now.drawn) {
            return self.size.into();
        }
        if let (Some(old), Some(new)) = (before.lit, now.lit) {
            if old != new {
                // The frame is just outside of what is light.
                let edge = self.look.px(2) + 1;
                changed.add_between(old.grow(edge), new.grow(edge), edge);
            }
        }
        if before.drawn != now.drawn {
            let (old, new) = (&before.drawn, &now.drawn);
            let reach = self.look.px(2) as f32 / 2.0 + 3.0;
            match (new.strip_prefix(&old[..]), old.first(), old.last()) {
                // Each new point adds or takes away a triangle, with the line back to the start as its base.
                (Some(more), Some(first), Some(last)) => {
                    let p = |p: &Point| (p.x as f32, p.y as f32);
                    let mut last = last;
                    for point in more {
                        changed.add_triangle([p(last), p(point), p(first)], reach);
                        last = point;
                    }
                }
                _ => return self.size.into(),
            }
        }
        if before.guides != now.guides {
            for at in [before.guides, now.guides].into_iter().flatten() {
                changed.add(Rect::new(0, at.y, self.size.w, 1));
                changed.add(Rect::new(at.x, 0, 1, self.size.h));
            }
        }
        if before.bar != now.bar {
            [&before.bar, &now.bar].into_iter().flatten().for_each(|bar| changed.add(bar.0));
        }
        before.pieces.iter().chain(&now.pieces).for_each(|piece| changed.add(*piece));
        changed.within(self.size)
    }

    /// Draws the part of the window that `clip` covers. `frozen` is the picture of the screen.
    pub fn draw(&self, frozen: &[u32], to: &mut [u32], icons: &mut IconCache, clip: Rect) {
        self.draw_rows(frozen, to, icons, &Region::from(clip.intersect(self.size)).rows());
    }

    /// The same for more than one part.
    pub fn draw_rows(&self, frozen: &[u32], to: &mut [u32], icons: &mut IconCache, rows: &Rows) {
        let mut canvas = Canvas::with_rows(to, self.size.w, self.size.h, rows);
        canvas.copy(frozen);
        // With nothing chosen a click takes the whole screen, so none of it is dark.
        let lit = self.lit();
        if is_shown(lit) {
            for part in self.size.around(lit) {
                canvas.fill(part, DIM);
            }
            let (outer, middle, inner) = self.frame(lit);
            for part in outer.around(middle) {
                canvas.fill(part, FRAME_EDGE);
            }
            for part in middle.around(inner) {
                canvas.fill(part, FRAME_LINE);
            }
        }
        if encloses(&self.drawn) {
            canvas.fill_outside(&self.drawn, DIM);
        }
        if self.drawn.len() > 1 {
            let (line, closed) = (self.look.px(2) as f32, encloses(&self.drawn));
            canvas.line(&self.drawn, closed, line + 2.0, FRAME_EDGE);
            canvas.line(&self.drawn, closed, line, FRAME_LINE);
        }
        if !self.bar_is_hidden() {
            self.bar.draw(&mut canvas, icons, &self.look, self.tool, self.hovered, self.color);
        }
        if let Some(adjust) = &self.adjust {
            let size = self.look.px(HANDLE);
            for handle in self.handles(adjust.resizer.area) {
                let handle = Rect::new(handle.x - size / 2, handle.y - size / 2, size, size);
                canvas.fill_round(handle.grow(1), size as f32 / 2.0 + 1.0, FRAME_EDGE);
                canvas.fill_round(handle, size as f32 / 2.0, FRAME_LINE);
            }
            adjust.controls.draw(&mut canvas, icons, &mut *self.fonts.borrow_mut(), Point::default());
        }
        if let Some((at, text)) = self.tip() {
            labels::draw_tip(&mut canvas, &self.look, &mut *self.fonts.borrow_mut(), &text, at);
        }
        if let Some(prompt) = self.prompt.as_ref().filter(|_| self.prompt_is_shown()) {
            prompt.draw(&mut canvas, &self.look, &mut *self.fonts.borrow_mut());
        }
        let Some(pointer) = self.pointer.filter(|_| self.adjust.is_none()) else { return };
        let (size, lens) = self.labels();
        let fonts = &mut *self.fonts.borrow_mut();
        if self.guides_are_shown() {
            let (gap, color) = (5, Color { a: 150, ..self.look.accent });
            canvas.fill(Rect::edges(0, pointer.y, pointer.x - gap, pointer.y + 1), color);
            canvas.fill(Rect::edges(pointer.x + gap, pointer.y, self.size.w, pointer.y + 1), color);
            canvas.fill(Rect::edges(pointer.x, 0, pointer.x + 1, pointer.y - gap), color);
            canvas.fill(Rect::edges(pointer.x, pointer.y + gap, pointer.x + 1, self.size.h), color);
        }
        if !size.is_empty() {
            labels::draw_size(&mut canvas, &self.look, fonts, lit, self.detail().as_deref(), size);
        }
        if !lens.is_empty() {
            let pixel = |p: Point| self.size.contains(p).then(|| frozen[(p.y * self.size.w + p.x) as usize]);
            labels::draw_lens(&mut canvas, &self.look, fonts, lens, self.on_picture(pointer), self.tool == "picker", pixel);
        }
    }

    /// Over everything else, so after what is drawn by others.
    pub fn draw_menu(&self, to: &mut [u32], icons: &mut IconCache, rows: &Rows) {
        if let Some(menu) = &self.menu {
            menu.draw(&mut Canvas::with_rows(to, self.size.w, self.size.h, rows), icons, &mut *self.fonts.borrow_mut());
        }
    }

    /// The buttons that can be used now, for a screen reader.
    pub fn readable(&self) -> Vec<Readable> {
        if let Some(adjust) = &self.adjust {
            return adjust.controls.readable(Point::default());
        }
        if let Some(prompt) = &self.prompt {
            return if self.prompt_is_shown() { prompt.readable() } else { Vec::new() };
        }
        if self.bar_is_hidden() {
            return Vec::new();
        }
        let button = |(action, place): &(Action, Rect)| {
            let (name, shortcut) = self.name_of(*action).map_or(("", ""), |named| name_and_key(&named.tip));
            let is_on = match action {
                Action::Tool(tool) => tool.id == self.tool,
                Action::More => self.menu.is_some(),
                _ => false,
            };
            Readable { name: name.to_owned(), shortcut: shortcut.to_owned(), place: *place, is_on, ..Readable::default() }
        };
        self.bar.buttons.iter().map(button).chain(self.menu.iter().flat_map(ToolMenu::readable)).collect()
    }

    fn handles(&self, area: Rect) -> Vec<Point> {
        let (right, bottom, middle_x, middle_y) = (area.right() - 1, area.bottom() - 1, area.x + area.w / 2, area.y + area.h / 2);
        let mut all = vec![(area.x, area.y), (right, area.y), (area.x, bottom), (right, bottom)];
        let room = self.look.px(HANDLE_REACH) * 3;
        if area.w >= room {
            all.extend([(middle_x, area.y), (middle_x, bottom)]);
        }
        if area.h >= room {
            all.extend([(area.x, middle_y), (right, middle_y)]);
        }
        all.into_iter().map(|(x, y)| Point { x, y }).collect()
    }

    fn on_picture(&self, p: Point) -> Point {
        Point { x: p.x.clamp(0, self.size.w - 1), y: p.y.clamp(0, self.size.h - 1) }
    }

    pub fn is_over_bar(&self, p: Point) -> bool {
        match &self.prompt {
            Some(prompt) => prompt.has_buttons() && self.prompt_is_shown() && prompt.area.contains(p),
            None => !self.bar_is_hidden() && self.bar.reach(&self.look).contains(p),
        }
    }

    /// With buttons it stays until something is dragged. Without them it goes as soon as anything is lit.
    fn prompt_is_shown(&self) -> bool {
        self.adjust.is_none() && self.prompt.as_ref().is_some_and(|prompt| match prompt.has_buttons() {
            true => self.from.is_none(),
            false => !is_shown(self.lit()),
        })
    }

    /// An area is being dragged, or changed before it is taken.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }

    pub fn is_choosing(&self) -> bool {
        self.from.is_some() || self.adjust.is_some()
    }

    /// The area is there, and is changed before it is taken.
    pub fn is_adjusting(&self) -> bool {
        self.adjust.is_some()
    }

    /// What was clicked on the bar last, once.
    pub fn take_pressed(&mut self) -> Option<Action> {
        self.pressed.take()
    }

    /// On the button for colors.
    pub fn set_color(&mut self, color: Color) -> Change {
        let is_same = std::mem::replace(&mut self.color, color) == color;
        Change { redraw: if is_same || self.bar_is_hidden() { Rect::EMPTY } else { self.bar.area }, outcome: None }
    }

    /// The tool draws on the picture. That is done by someone else.
    fn draws(&self) -> bool {
        ALL.iter().any(|tool| tool.id == self.tool && tool.kind == Kind::Drawing)
    }

    pub fn has_prompt(&self) -> bool {
        self.prompt.is_some()
    }

    /// Whether the right button ends it.
    pub fn right_button_cancels(&self) -> bool {
        self.prompt.as_ref().is_none_or(|prompt| prompt.prompt.right_button_cancels)
    }

    /// The menu with more tools is open. It gets the mouse and the keyboard first.
    pub fn has_menu(&self) -> bool {
        self.menu.is_some()
    }

    /// What is below the size: what a recording would be, or else where the pointer is on the screens.
    fn detail(&self) -> Option<String> {
        if let Some(prompt) = &self.prompt {
            return prompt.detail().map(str::to_owned);
        }
        let p = self.pointer.map(|p| self.on_picture(p))?;
        Some(format!("X {}  Y {}", self.options.origin.x + p.x, self.options.origin.y + p.y))
    }

    /// Where the bar or the prompt is.
    fn top(&self) -> Rect {
        self.prompt.as_ref().map_or(self.bar.area, |prompt| prompt.area)
    }

    fn guides_are_shown(&self) -> bool {
        self.options.guides && self.prompt.is_none() && self.tool != "picker" && self.adjust.is_none() && self.pointer.is_some_and(|p| !self.is_over_bar(p))
    }

    /// Where the size of the selection and the lens are. Each can be empty.
    fn labels(&self) -> (Rect, Rect) {
        let Some(pointer) = self.pointer.filter(|p| self.adjust.is_none() && !self.is_over_bar(*p)) else { return (Rect::EMPTY, Rect::EMPTY) };
        let selection = if self.dragged { self.chosen } else { Rect::EMPTY };
        let place = |size, margin, beyond| labels::place(&self.look, pointer, selection, size, self.size, margin, beyond);
        // For a recording also the size of a window that a click takes.
        let is_shown = is_shown(selection) && self.from.is_some() || self.prompt.as_ref().is_some_and(|prompt| prompt.detail().is_some()) && self.from.is_none() && is_shown(self.lit());
        let size = match is_shown {
            true => place(labels::size_label(&self.look, &mut *self.fonts.borrow_mut(), self.lit(), self.detail().as_deref()), 3, Rect::EMPTY),
            false => Rect::EMPTY,
        };
        let is_picker = self.tool == "picker";
        let has_lens = is_picker || self.options.magnifier && self.shows_lens();
        (size, if has_lens { place(labels::lens(&self.look, is_picker), 12, size) } else { Rect::EMPTY })
    }

    fn shows_lens(&self) -> bool {
        // Whoever draws has one of its own.
        !self.draws()
    }

    /// Does something and adds what changes because the labels follow the pointer.
    fn with_labels(&mut self, act: impl FnOnce(&mut Self) -> Change) -> Change {
        // At the edge of the screen they stay where they are, but show what is under the pointer.
        let state = |s: &Self| {
            let labels = s.labels();
            let shown = s.pointer.filter(|_| labels != (Rect::EMPTY, Rect::EMPTY));
            (labels, s.guides_are_shown().then_some(s.pointer), s.tip().map_or(Rect::EMPTY, |(at, _)| at), shown)
        };
        let menu = |s: &Self| s.menu.as_ref().map_or(Rect::EMPTY, |menu| menu.area);
        let (before, menu_before) = (state(self), menu(self));
        let mut change = act(self);
        let after = state(self);
        if menu_before != menu(self) {
            change.redraw = change.redraw.union(menu_before).union(menu(self));
        }
        if before != after || change.redraw != Rect::EMPTY {
            for part in [before.0 .0, before.0 .1, before.2, after.0 .0, after.0 .1, after.2] {
                change.redraw = change.redraw.union(part);
            }
        }
        if before.1 != after.1 {
            change.redraw = self.size;
        }
        change
    }

    /// Whole pixels just outside of what is chosen, so nothing that is captured is covered.
    fn frame(&self, chosen: Rect) -> (Rect, Rect, Rect) {
        let line = self.look.px(2);
        let outer = chosen.grow(line + 1).intersect(self.size);
        (outer, outer.grow(-1), outer.grow(-1 - line))
    }

    fn bar_is_hidden(&self) -> bool {
        self.from.is_some() || self.adjust.is_some() || self.prompt.is_some()
    }

    pub fn cursor(&self) -> Cursor {
        let Some(p) = self.pointer else { return Cursor::Cross };
        if self.menu.is_some() {
            return Cursor::Arrow;
        }
        let Some(adjust) = &self.adjust else {
            let over_format = self.prompt.as_ref().is_some_and(|prompt| prompt.hovered.is_some());
            return if !self.is_over_bar(p) { Cursor::Cross } else if over_format { Cursor::Hand } else { Cursor::Arrow };
        };
        if adjust.controls.is_over_button() {
            return Cursor::Hand;
        }
        if adjust.controls.area.contains(p) || adjust.controls.is_dragged() {
            return Cursor::Move;
        }
        match adjust.resizer.grip().unwrap_or_else(|| adjust.resizer.grip_at(p)) {
            0 => Cursor::Cross,
            area::INSIDE => Cursor::Move,
            area::LEFT | area::RIGHT => Cursor::Sideways,
            area::TOP | area::BOTTOM => Cursor::UpAndDown,
            grip if grip == area::LEFT | area::TOP || grip == area::RIGHT | area::BOTTOM => Cursor::Falling,
            _ => Cursor::Rising,
        }
    }

    /// Takes the area, or changes it by a pixel. With Shift only its right bottom corner moves.
    pub fn key(&mut self, key: Key) -> Change {
        let shift = self.shift;
        self.with_labels(|s| {
            if let Some(menu) = &mut s.menu {
                let hovered = menu.hovered();
                return match key {
                    Key::Up | Key::Down => {
                        menu.step(key == Key::Down);
                        Change { redraw: menu.area, outcome: None }
                    }
                    Key::Home | Key::End => {
                        menu.go_to_end(key == Key::End);
                        Change { redraw: menu.area, outcome: None }
                    }
                    Key::Enter | Key::Space => hovered.map_or_else(Change::default, |tool| s.use_action(Action::Tool(tool))),
                    _ => Change::default(),
                };
            }
            if key == Key::Tab {
                let Some(prompt) = s.prompt.as_mut().filter(|_| s.adjust.is_none() && s.from.is_none()) else { return Change::default() };
                prompt.step(!shift);
                return Change { redraw: prompt.area, outcome: None };
            }
            let Some(adjust) = &mut s.adjust else { return Change::default() };
            let (x, y) = match key {
                Key::Enter => return s.take_adjusted(),
                Key::Tab | Key::Home | Key::End | Key::Space => return Change::default(),
                Key::Left => (-1, 0),
                Key::Up => (0, -1),
                Key::Right => (1, 0),
                Key::Down => (0, 1),
            };
            adjust.resizer.nudge(x, y, shift);
            s.adjusted(true)
        })
    }

    /// The second press of a double click, where `pointer_pressed` is for the first.
    pub fn pointer_pressed_twice(&mut self, p: Point) -> Change {
        let change = self.pointer_pressed(p);
        if let Some(adjust) = &mut self.adjust {
            adjust.takes_on_release = !adjust.controls.area.contains(p) && adjust.resizer.area.contains(p);
        }
        change
    }

    /// The wheel over a window: away from the user goes to a part of it, and back out again.
    pub fn wheel(&mut self, inwards: bool, p: Point) -> Change {
        if let Some(menu) = &mut self.menu {
            return Change { redraw: if menu.wheel(inwards, p) { menu.area } else { Rect::EMPTY }, outcome: None };
        }
        if !self.takes_windows() || self.prompt.is_some() || self.from.is_some() || self.adjust.is_some() || self.is_over_bar(p) {
            return Change::default();
        }
        self.steps = if inwards { self.steps + 1 } else { self.steps.saturating_sub(1) };
        // No further in than there are parts, once they are known.
        if let Some((_, _, parts)) = self.parts.as_ref().filter(|(_, at, _)| *at == p) {
            self.steps = self.steps.min(parts.len());
        }
        self.with_labels(|s| s.outline_at(p))
    }

    /// The window whose parts around a point should be found, for `set_parts`.
    pub fn wants_parts(&self) -> Option<(Rect, Point)> {
        let p = self.pointer.filter(|_| self.steps > 0 && self.from.is_none())?;
        let window = self.window_at(p).filter(|_| self.takes_windows() && !self.is_over_bar(p))?;
        self.parts.as_ref().is_none_or(|(of, at, _)| (*of, *at) != (window, p)).then_some((window, p))
    }

    /// `nested` are around the point, the largest first.
    pub fn set_parts(&mut self, window: Rect, at: Point, nested: &[Rect]) -> Change {
        let parts = parts::simplify(nested, window);
        self.steps = self.steps.min(parts.len().max(1));
        self.parts = Some((window, at, parts));
        match self.pointer.filter(|_| self.from.is_none() && self.adjust.is_none()) {
            Some(p) => self.with_labels(|s| s.outline_at(p)),
            None => Change::default(),
        }
    }

    fn takes_windows(&self) -> bool {
        !matches!(self.tool, "free" | "center" | "picker") && !self.draws() && self.prompt.as_ref().is_none_or(|prompt| prompt.prompt.takes_windows)
    }

    fn window_at(&self, p: Point) -> Option<Rect> {
        self.windows.iter().find(|w| w.area.contains(p)).filter(|w| w.can_be_taken).map(|w| w.area)
    }

    fn take_adjusted(&mut self) -> Change {
        let Some(adjust) = &self.adjust else { return Change::default() };
        let (area, put) = (adjust.resizer.area, adjust.controls.put());
        let outcome = self.prompt.as_ref().map_or(Outcome::Area(area), |prompt| Outcome::Prepared(area, prompt.prompt.chosen, put));
        Change { redraw: Rect::EMPTY, outcome: Some(outcome) }
    }

    /// The area was chosen: take it, or change it first.
    fn take(&mut self, area: Rect) -> Change {
        let is_window = !self.dragged && self.windows.iter().any(|w| w.can_be_taken && w.area == area);
        let Some([capture, cancel]) = self.options.adjust.clone() else {
            let outcome = match &self.prompt {
                Some(prompt) => Outcome::Prepared(area, prompt.prompt.chosen, None),
                None if is_window => Outcome::Window(area),
                None => Outcome::Area(area),
            };
            return Change { redraw: Rect::EMPTY, outcome: Some(outcome) };
        };
        let button = |id, icon, label, shortcut, primary| Button { id, icon, label, shortcut, primary, shows_label: primary };
        let buttons = vec![button("take", self.prompt.as_ref().map_or("check", |prompt| prompt.prompt.icon), capture, "Enter", true), button("cancel", "close", cancel, "Esc", false)];
        let resizer = Resizer::new(area, self.size, self.look.px(HANDLE_REACH));
        let status = labels::size_text(resizer.area);
        let controls = Controls::new(self.look, &mut *self.fonts.borrow_mut(), status, None, buttons, area, self.monitor_of(area));
        (self.chosen, self.dragged, self.outlined, self.steps) = (resizer.area, true, Rect::EMPTY, 0);
        self.adjust = Some(Adjust { resizer, controls, takes_on_release: false });
        Change { redraw: self.size, outcome: None }
    }

    fn monitor_of(&self, area: Rect) -> Rect {
        let shared = |m: &&Rect| {
            let shared = m.intersect(area);
            i64::from(shared.w) * i64::from(shared.h)
        };
        self.options.monitors.iter().max_by_key(shared).map_or(self.size, |m| m.intersect(self.size))
    }

    /// The area was changed. The controls only follow when it is `done`.
    fn adjusted(&mut self, done: bool) -> Change {
        let before = self.chosen;
        let Some(area) = self.adjust.as_ref().map(|a| a.resizer.area) else { return Change::default() };
        let screen = self.monitor_of(area);
        self.chosen = area;
        let Some(adjust) = &mut self.adjust else { return Change::default() };
        let fonts = &mut *self.fonts.borrow_mut();
        let mut redraw = adjust.controls.area;
        let mut changed = adjust.controls.set_status(fonts, labels::size_text(area));
        if done {
            adjust.controls.move_beside(fonts, area, screen);
            changed |= adjust.controls.area != redraw;
        }
        redraw = if changed { redraw.union(adjust.controls.area) } else { Rect::EMPTY };
        if before != area {
            redraw = redraw.union(before.union(area).grow(self.look.px(HANDLE) + 2));
        }
        Change { redraw: redraw.intersect(self.size), outcome: None }
    }

    pub fn pointer_moved(&mut self, p: Point) -> Change {
        if let Some(menu) = &mut self.menu {
            return Change { redraw: if menu.moved(p) { menu.area } else { Rect::EMPTY }, outcome: None };
        }
        self.with_labels(|s| {
            s.pointer = Some(p);
            let followed = s.bring_bar(p);
            let moved = s.moved(p);
            Change { redraw: moved.redraw.union(followed), ..moved }
        })
    }

    /// The bar goes to the monitor with the pointer. Gives what has to be drawn again.
    fn bring_bar(&mut self, p: Point) -> Rect {
        if self.bar_is_hidden() {
            return Rect::EMPTY;
        }
        let Some(n) = self.options.works.iter().position(|work| work.contains(p)).filter(|n| self.options.works[*n] != self.work) else { return Rect::EMPTY };
        let before = self.bar.area;
        self.work = self.options.works[n];
        let look = self.options.looks.get(n).copied().unwrap_or(self.look);
        let is_other = look.scale != self.look.scale;
        self.look = look;
        self.bar = self.bar.on(self.work, &self.look);
        (self.hovered, self.pressed_button, self.tip_is_shown) = (None, None, false);
        // Frames and labels are thicker or thinner then too.
        if is_other { self.size } else { before.union(self.bar.area) }
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// The part of the screen that has the bar, without the taskbar.
    pub fn work(&self) -> Rect {
        self.work
    }

    /// The pointer went to something else than the capture screen, so nothing is under it.
    pub fn pointer_left(&mut self) -> Change {
        if self.is_choosing() || self.menu.is_some() {
            return Change::default();
        }
        self.with_labels(|s| {
            let before = s.lit();
            (s.pointer, s.outlined, s.steps, s.tip_is_shown) = (None, Rect::EMPTY, 0, false);
            let mut redraw = s.changed_from(before).redraw;
            if let Some(i) = s.hovered.take() {
                redraw = redraw.union(s.bar.buttons[i].1);
            }
            if let Some(prompt) = s.prompt.as_mut().filter(|prompt| prompt.hovered.is_some()) {
                prompt.hovered = None;
                redraw = redraw.union(prompt.area);
            }
            Change { redraw, outcome: None }
        })
    }

    pub fn is_over_menu(&self, p: Point) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.area.contains(p))
    }

    pub fn close_menu(&mut self) -> Change {
        let menu = self.menu.take();
        Change { redraw: menu.map_or(Rect::EMPTY, |menu| menu.area), outcome: None }
    }

    pub fn pointer_pressed(&mut self, p: Point) -> Change {
        self.with_labels(|s| s.pressed(p))
    }

    pub fn pointer_released(&mut self, p: Point) -> Change {
        self.with_labels(|s| {
            s.pointer = Some(p);
            s.released(p)
        })
    }

    fn moved(&mut self, p: Point) -> Change {
        let screen = self.options.monitors.iter().find(|m| m.contains(p)).map_or(self.size, |m| m.intersect(self.size));
        if let Some(adjust) = &mut self.adjust {
            if adjust.resizer.is_dragging() {
                adjust.resizer.drag_to(p);
                return self.adjusted(false);
            }
            let before = adjust.controls.area;
            let changed = adjust.controls.pointer_moved(p, screen);
            let redraw = if changed { before.union(adjust.controls.area) } else { Rect::EMPTY };
            self.tip_is_shown &= adjust.controls.is_over_button();
            return Change { redraw, outcome: None };
        }
        if let Some(from) = self.from {
            let p = Point { x: p.x.clamp(0, self.size.w), y: p.y.clamp(0, self.size.h) };
            return match self.tool {
                "free" => self.draw_on(p),
                "center" => self.choose(self.around_center(from, p)),
                "rect" if self.shift => self.choose(square(from, p).intersect(self.size)),
                _ => self.choose(self.reach_edges(Rect::between(from, p), p)),
            };
        }
        if let Some(prompt) = &mut self.prompt {
            let hovered = prompt.button_at(p);
            let redraw = if std::mem::replace(&mut prompt.hovered, hovered) == hovered { Rect::EMPTY } else { prompt.area };
            let outline = self.outline_at(p);
            return Change { redraw: redraw.union(outline.redraw), outcome: None };
        }
        let hovered = self.bar.button_at(p);
        let outline = self.outline_at(p);
        if hovered == self.hovered {
            return outline;
        }
        let redraw = [self.hovered, hovered].iter().flatten().fold(Rect::EMPTY, |all, i| all.union(self.bar.buttons[*i].1));
        self.hovered = hovered;
        // From one button to the next it goes along.
        self.tip_is_shown &= hovered.is_some();
        Change { redraw: redraw.union(outline.redraw), outcome: None }
    }

    fn outline_at(&mut self, p: Point) -> Change {
        // It stays on the way to a button, so the screen does not get light and dark again.
        if !self.takes_windows() || self.is_over_bar(p) {
            return Change::default();
        }
        let window = self.window_at(p).unwrap_or(Rect::EMPTY);
        let window = match &self.parts {
            Some((of, _, parts)) if *of == window => parts::part_at(parts, self.steps, p, window),
            _ => window,
        };
        let before = self.lit();
        self.outlined = window;
        self.changed_from(before)
    }

    fn pressed(&mut self, p: Point) -> Change {
        if self.menu.as_ref().is_some_and(|menu| menu.area.contains(p)) {
            return Change::default();
        }
        if self.menu.take().is_some() {
            // Beside the menu a click only closes it, but another button of the bar works right away.
            self.pressed_button = self.bar.button_at(p).filter(|i| self.bar.buttons[*i].0 != Action::More);
            return Change::default();
        }
        if let Some(adjust) = &mut self.adjust {
            if adjust.controls.pointer_pressed(p) {
                return Change { redraw: adjust.controls.area, outcome: None };
            }
            if adjust.resizer.begin(p) {
                return Change::default();
            }
            // Outside of it another one is chosen.
            self.adjust = None;
            self.dragged = false;
            self.from = Some(p);
            return Change { redraw: self.size, outcome: None };
        }
        if self.is_over_bar(p) {
            if let Some(prompt) = &mut self.prompt {
                prompt.prompt.chosen = prompt.button_at(p).unwrap_or(prompt.prompt.chosen);
                return Change { redraw: prompt.area, outcome: None };
            }
            self.pressed_button = self.bar.button_at(p);
        } else if self.draws() {
            return Change::default();
        } else if self.tool == "picker" {
            return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Color(self.on_picture(p))) };
        } else {
            // Only what was outlined can be taken, never something that nobody saw.
            let before = self.lit();
            if !self.outlined.contains(p) {
                self.outlined = Rect::EMPTY;
            }
            self.from = Some(p);
            self.dragged = false;
            self.chosen = Rect::EMPTY;
            if self.tool == "free" {
                self.drawn = vec![p];
            }
            // Without the bar, which would be in the way.
            let redraw = self.changed_from(before).redraw.union(self.top());
            return Change { redraw, outcome: None };
        }
        Change::default()
    }

    fn released(&mut self, p: Point) -> Change {
        if let Some(menu) = &self.menu {
            return menu.tool_at(p).map_or_else(Change::default, |tool| self.use_action(Action::Tool(tool)));
        }
        if let Some(adjust) = &mut self.adjust {
            match adjust.controls.pointer_released(p) {
                Some("take") => return self.key(Key::Enter),
                Some(_) => return self.cancel(),
                None if std::mem::take(&mut adjust.takes_on_release) => return self.key(Key::Enter),
                None => {}
            }
            adjust.resizer.end();
            let controls = adjust.controls.area;
            let change = self.adjusted(true);
            return Change { redraw: change.redraw.union(controls), outcome: None };
        }
        if self.from.is_some() {
            // It is over, or all of the screen is drawn again below.
            let _ = self.moved(p);
            self.from = None;
            if shape::bounds(&self.drawn).is_some_and(is_shown) && goes_around(&self.drawn) {
                let shape = std::mem::take(&mut self.drawn);
                return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Shape(shape)) };
            }
            if self.tool == "free" && !self.dragged && self.drawn.len() < 2 {
                // There is no box to change for this tool, so a click takes everything right away.
                return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Area(self.size)) };
            }
            let area = match self.dragged {
                true => self.chosen,
                // From the middle a click has no size.
                false if self.tool == "center" => Rect::EMPTY,
                false if self.outlined.contains(p) => self.outlined,
                false if self.prompt.is_some() => Rect::EMPTY,
                false => self.size,
            };
            let smallest = self.prompt.as_ref().map_or(0, |prompt| prompt.prompt.smallest);
            if is_shown(area) && area.w.min(area.h) > smallest && self.drawn.len() < 2 {
                return match self.tool {
                    "ocr" | "scan" | "sticker" => Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Use(self.tool, area)) },
                    _ => self.take(area),
                };
            }
            // Too small to be meant.
            self.dragged = false;
            self.outlined = Rect::EMPTY;
            self.drawn.clear();
            return Change { redraw: self.size, outcome: None };
        }
        let Some(i) = self.pressed_button.take().filter(|i| self.bar.button_at(p) == Some(*i)) else {
            return Change::default();
        };
        self.use_action(self.bar.buttons[i].0)
    }

    /// A button of the bar or a row of its menu.
    fn use_action(&mut self, action: Action) -> Change {
        self.pressed = Some(action);
        self.menu = None;
        match action {
            Action::Close => return self.cancel(),
            Action::Tool(tool) if tool.kind == Kind::Action => return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Start(tool.id)) },
            Action::Tool(tool) => return self.use_tool(tool.id),
            Action::More => self.open_menu(),
            Action::Color => {}
        }
        Change::default()
    }

    fn open_menu(&mut self) {
        let item = |tool: &crate::tools::Tool| {
            let named = self.name_of(Action::Tool(*tool));
            let name = named.map_or(tool.label, |named| name_and_key(&named.tip).0);
            Item { tool: *tool, name: name.to_owned(), key: named.map_or_else(String::new, |named| named.key.clone()) }
        };
        let items = self.bar.rest.iter().map(item).collect();
        let fonts = &mut *self.fonts.borrow_mut();
        self.menu = Some(ToolMenu::new(items, self.tool, &self.bar, self.work, self.look, self.options.right_to_left, fonts));
        self.tip_is_shown = false;
    }

    fn use_tool(&mut self, tool: &'static str) -> Change {
        let before = self.lit();
        self.tool = tool;
        self.outlined = Rect::EMPTY;
        Change { redraw: self.changed_from(before).redraw.union(self.bar.area), outcome: None }
    }

    /// From a shortcut. What was being dragged or changed is given up.
    pub fn choose_tool(&mut self, id: &str) -> Change {
        match ALL.iter().find(|tool| tool.id == id) {
            Some(tool) if tool.kind == Kind::Action => Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Start(tool.id)) },
            Some(tool) => self.with_labels(|s| {
                let was_choosing = s.is_choosing();
                (s.from, s.adjust, s.dragged, s.chosen) = (None, None, false, Rect::EMPTY);
                (s.menu, s.pressed_button) = (None, None);
                s.drawn.clear();
                let change = s.use_tool(tool.id);
                if was_choosing { Change { redraw: s.size, ..change } } else { change }
            }),
            None => Change::default(),
        }
    }

    /// Something else got the mouse in the middle of a drag, such as the lock screen. Nobody says when the button goes up.
    pub fn let_go(&mut self) -> Change {
        self.pressed_button = None;
        if let Some(adjust) = &mut self.adjust {
            adjust.resizer.end();
            adjust.controls.let_go();
            // The button that was held is not pressed any more.
            let controls = adjust.controls.area;
            let change = self.adjusted(true);
            return Change { redraw: change.redraw.union(controls), outcome: None };
        }
        if self.is_choosing() { self.choose_tool(self.tool) } else { Change::default() }
    }

    pub fn cancel(&mut self) -> Change {
        Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Cancelled) }
    }

    fn draw_on(&mut self, p: Point) -> Change {
        let last = self.drawn[self.drawn.len() - 1];
        if (p.x - last.x).pow(2) + (p.y - last.y).pow(2) < 9 {
            return Change::default();
        }
        let enclosed = encloses(&self.drawn);
        self.drawn.push(p);
        let redraw = match shape::bounds(&self.drawn) {
            // From here on it is dark around it.
            _ if encloses(&self.drawn) != enclosed => self.size,
            Some(bounds) => bounds.grow(self.look.px(2) + 4).intersect(self.size),
            None => Rect::EMPTY,
        };
        Change { redraw, outcome: None }
    }

    fn around_center(&self, center: Point, p: Point) -> Rect {
        let (mut w, mut h) = (f64::from((p.x - center.x).abs()), f64::from((p.y - center.y).abs()));
        let shape = if self.shift { CenterShape::Ratio(1, 1) } else { self.options.center_shape };
        if w == 0.0 && h == 0.0 {
            return Rect::EMPTY;
        }
        if let CenterShape::Ratio(across, down) = shape {
            let ratio = f64::from(across) / f64::from(down);
            if w / h.max(1.0) >= ratio { h = (w / ratio).round().max(1.0) } else { w = (h * ratio).round().max(1.0) }
        }
        // It stays in the middle and in shape, so at an edge all of it stops growing.
        let (most_w, most_h) = (center.x.min(self.size.w - center.x), center.y.min(self.size.h - center.y));
        let fits = (f64::from(most_w) / w.max(1.0)).min(f64::from(most_h) / h.max(1.0)).min(1.0);
        let (w, h) = ((w * fits) as i32, (h * fits) as i32);
        Rect::new(center.x - w, center.y - h, w * 2, h * 2)
    }

    /// The pointer stops on the last pixel of a screen, so a whole screen could never be chosen without this.
    fn reach_edges(&self, mut area: Rect, end: Point) -> Rect {
        if let Some(monitor) = self.options.monitors.iter().find(|m| m.contains(end)).filter(|_| !area.is_empty()) {
            area.w += i32::from(end.x == monitor.right() - 1 && area.right() == end.x);
            area.h += i32::from(end.y == monitor.bottom() - 1 && area.bottom() == end.y);
        }
        area
    }

    fn choose(&mut self, chosen: Rect) -> Change {
        let before = self.lit();
        self.chosen = chosen;
        self.dragged |= chosen.w > SMALLEST || chosen.h > SMALLEST;
        self.changed_from(before)
    }

    fn changed_from(&self, before: Rect) -> Change {
        let now = self.lit();
        let redraw = match (is_shown(before), is_shown(now)) {
            _ if before == now => Rect::EMPTY,
            (false, false) => Rect::EMPTY,
            // Between two selections only what one of them and its frame cover looks different.
            (true, true) => self.frame(before).0.union(self.frame(now).0),
            // The whole screen gets dark around it, or light again.
            _ => self.size,
        };
        Change { redraw, outcome: None }
    }
}

fn square(from: Point, p: Point) -> Rect {
    let (dx, dy) = (p.x - from.x, p.y - from.y);
    let size = dx.abs().max(dy.abs());
    let end = |start: i32, d: i32| if d < 0 { start - size } else { start + size };
    Rect::between(from, Point { x: end(from.x, dx), y: end(from.y, dy) })
}

fn is_shown(chosen: Rect) -> bool {
    chosen.w >= SMALLEST && chosen.h >= SMALLEST
}

/// A straight line has nothing in it, like one from a click where the mouse slipped.
fn goes_around(drawn: &[Point]) -> bool {
    let next = drawn.iter().cycle().skip(1);
    let twice: i64 = drawn.iter().zip(next).map(|(a, b)| i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y)).sum();
    drawn.len() > 2 && twice.abs() >= i64::from(2 * SMALLEST * SMALLEST)
}

/// Whether a line drawn by hand is large enough to make it dark around it.
fn encloses(drawn: &[Point]) -> bool {
    drawn.len() >= 4 && shape::bounds(drawn).is_some_and(|b| b.w >= 14 && b.h >= 14)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::PINNED;

    const W: i32 = 1000;
    const H: i32 = 400;

    fn screen() -> CaptureScreen {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let options = Options { magnifier: true, guides: false, center_shape: CenterShape::Free, monitors: vec![Rect::new(0, 0, W, H)], works: vec![], looks: vec![], origin: Point { x: 0, y: 0 }, right_to_left: false, adjust: None, prompt: None };
        let fonts = Rc::new(RefCell::new(crate::text::Boxes));
        CaptureScreen::new(W, H, Bar::new(&crate::tools::ALL, &PINNED, Rect::new(0, 0, W, H), crate::bar::Side::Top, &look), look, options, fonts)
    }

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn at_the_edge_the_lens_shows_what_is_under_the_pointer() {
        let mut s = screen();
        s.pointer_moved(p(W - 3, 200));
        let lens = s.labels().1;
        let change = s.pointer_moved(p(W - 1, 200));
        assert_eq!((s.labels().1, change.redraw.intersect(lens)), (lens, lens));
    }

    #[test]
    fn a_click_with_the_free_tool_takes_everything() {
        for adjust in [None, Some(["Capture".into(), "Cancel".into()])] {
            let mut s = screen();
            s.options.adjust = adjust;
            s.choose_tool("free");
            assert_eq!(click(&mut s, p(300, 300)).outcome, Some(Outcome::Area(Rect::new(0, 0, W, H))));
        }
    }

    #[test]
    fn an_area_can_be_changed_before_it_is_taken() {
        let mut s = screen();
        s.options.adjust = Some(["Capture".into(), "Cancel".into()]);
        s.pointer_pressed(p(100, 200));
        s.pointer_moved(p(300, 300));
        assert_eq!(s.pointer_released(p(300, 300)).outcome, None);
        assert_eq!(s.lit(), Rect::new(100, 200, 200, 100));
        // By its right bottom corner, then as a whole, then with the keys.
        s.pointer_pressed(p(299, 299));
        assert_eq!(s.cursor(), Cursor::Falling);
        s.pointer_moved(p(349, 319));
        s.pointer_released(p(349, 319));
        assert_eq!(s.lit(), Rect::new(100, 200, 250, 120));
        s.pointer_pressed(p(200, 260));
        s.pointer_moved(p(210, 250));
        s.pointer_released(p(210, 250));
        s.key(Key::Right);
        s.set_shift(true);
        s.key(Key::Down);
        assert_eq!(s.lit(), Rect::new(111, 190, 250, 121));
        assert_eq!(s.key(Key::Enter).outcome, Some(Outcome::Area(Rect::new(111, 190, 250, 121))));
        // A double click takes it when the button is up again.
        assert_eq!(s.pointer_pressed_twice(p(200, 250)).outcome, None);
        assert_eq!(s.pointer_released(p(200, 250)).outcome, Some(Outcome::Area(Rect::new(111, 190, 250, 121))));
        // Outside of it a new one starts.
        s.set_shift(false);
        s.pointer_pressed(p(600, 100));
        s.pointer_moved(p(700, 160));
        s.pointer_released(p(700, 160));
        assert_eq!(s.lit(), Rect::new(600, 100, 100, 60));
        assert_eq!(s.cancel().outcome, Some(Outcome::Cancelled));
    }

    #[test]
    fn the_wheel_goes_into_a_window_and_out_again() {
        let mut s = screen();
        let window = Rect::new(100, 100, 600, 250);
        s.set_windows(vec![Window { area: window, can_be_taken: true }]);
        s.pointer_moved(p(200, 200));
        assert_eq!((s.lit(), s.wants_parts()), (window, None));
        s.wheel(true, p(200, 200));
        assert_eq!(s.wants_parts(), Some((window, p(200, 200))));
        let (pane, button) = (Rect::new(120, 120, 300, 200), Rect::new(190, 190, 60, 30));
        s.set_parts(window, p(200, 200), &[window, pane, button]);
        assert_eq!((s.lit(), s.wants_parts()), (pane, None));
        for _ in 0..3 {
            s.wheel(true, p(200, 200));
        }
        assert_eq!(s.lit(), button);
        s.wheel(false, p(200, 200));
        assert_eq!(s.lit(), pane);
        s.pointer_pressed(p(200, 200));
        assert_eq!(s.pointer_released(p(200, 200)).outcome, Some(Outcome::Area(pane)));
        s.wheel(false, p(200, 200));
        s.pointer_pressed(p(200, 200));
        assert_eq!(s.pointer_released(p(200, 200)).outcome, Some(Outcome::Window(window)));
    }

    #[test]
    fn a_tip_comes_with_the_pointer_and_goes_away() {
        let mut s = screen();
        s.set_names(s.bar().buttons.iter().enumerate().map(|(i, (action, _))| Named { action: *action, tip: format!("Tool {i}"), key: String::new() }).collect());
        let middle = |s: &CaptureScreen, i: usize| {
            let b = s.bar().buttons[i].1;
            p(b.x + b.w / 2, b.y + b.h / 2)
        };
        s.pointer_moved(middle(&s, 1));
        assert!(s.waits_for_tip() && s.tip().is_none());
        let change = s.show_tip();
        let (first, text) = s.tip().unwrap();
        assert_eq!((text.as_str(), change.redraw), ("Tool 1", first));
        assert!(!s.waits_for_tip() && first.y > s.bar().area.bottom());
        let change = s.pointer_moved(middle(&s, 2));
        let (second, text) = s.tip().unwrap();
        assert_eq!(text, "Tool 2");
        assert_eq!(change.redraw.intersect(first.union(second)), first.union(second));
        s.pointer_moved(p(5, H - 5));
        assert!(s.tip().is_none() && !s.waits_for_tip());
    }

    #[test]
    fn dragging_takes_that_area_and_a_click_the_whole_screen() {
        let mut s = screen();
        s.pointer_pressed(p(300, 300));
        s.pointer_moved(p(250, 390));
        assert_eq!(s.pointer_released(p(200, 350)).outcome, Some(Outcome::Area(Rect::new(200, 300, 100, 50))));

        let mut s = screen();
        s.pointer_pressed(p(300, 300));
        assert_eq!(s.pointer_released(p(301, 300)).outcome, Some(Outcome::Area(Rect::new(0, 0, W, H))));
    }

    #[test]
    fn a_click_takes_the_window_that_is_outlined() {
        let window = |x, w, can_be_taken| Window { area: Rect::new(x, 200, w, 150), can_be_taken };
        let all = vec![window(100, 50, false), window(50, 300, true), window(-200, 700, true)];
        let click = |at: Point, to: Point| {
            let mut s = screen();
            s.set_windows(all.clone());
            s.pointer_moved(at);
            s.pointer_pressed(at);
            s.pointer_released(to).outcome
        };
        let area = |x, y, w, h| Some(Outcome::Area(Rect::new(x, y, w, h)));
        assert_eq!(click(p(60, 210), p(61, 211)), Some(Outcome::Window(Rect::new(50, 200, 300, 150))));
        assert_eq!(click(p(400, 210), p(400, 210)), Some(Outcome::Window(Rect::new(0, 200, 500, 150)))); // only what is on the screen
        assert_eq!(click(p(120, 210), p(120, 210)), area(0, 0, W, H)); // a menu covers the window
        assert_eq!(click(p(60, 210), p(90, 260)), area(60, 210, 30, 50));
        assert_eq!(click(p(60, 210), p(90, 211)), None); // a line, not an area
        // One that was not shown before the click is not taken.
        let mut s = screen();
        s.set_windows(all.clone());
        s.pointer_pressed(p(60, 210));
        assert_eq!(s.pointer_released(p(60, 210)).outcome, area(0, 0, W, H));
    }

    #[test]
    fn center_and_square_keep_their_shape_at_the_edges() {
        let mut s = screen();
        assert_eq!(s.around_center(p(500, 200), p(550, 180)), Rect::new(450, 180, 100, 40));
        assert_eq!(s.around_center(p(100, 200), p(400, 230)), Rect::new(0, 190, 200, 20));
        s.options.center_shape = CenterShape::from(2);
        assert_eq!(s.around_center(p(500, 200), p(660, 210)), Rect::new(340, 110, 320, 180));
        assert_eq!(square(p(100, 100), p(80, 140)), Rect::new(60, 100, 40, 40));
        // The last pixel of the screen counts when dragging up to it.
        s.pointer_pressed(p(900, 300));
        assert_eq!(s.pointer_released(p(W - 1, H - 1)).outcome, Some(Outcome::Area(Rect::new(900, 300, 100, 100))));
    }

    #[test]
    fn picker_and_readers_say_what_was_chosen() {
        let mut s = screen();
        s.tool = "picker";
        assert_eq!(s.pointer_pressed(p(-5, 200)).outcome, Some(Outcome::Color(p(0, 200))));
        let mut s = screen();
        s.tool = "ocr";
        s.pointer_pressed(p(100, 200));
        assert_eq!(s.pointer_released(p(200, 300)).outcome, Some(Outcome::Use("ocr", Rect::new(100, 200, 100, 100))));
    }

    #[test]
    fn drawing_only_what_changed_gives_the_same_picture_as_drawing_all() {
        for (tool, guides) in [("rect", false), ("rect", true), ("center", false), ("draw", false)] {
            draws_the_same_in_parts(tool, guides);
        }
    }

    fn draws_the_same_in_parts(tool: &'static str, guides: bool) {
        let frozen: Vec<u32> = (0..W * H).map(|i| 0xFF00_0000 | (i as u32).wrapping_mul(2654435761) >> 8).collect();
        let (mut s, mut icons) = (screen(), IconCache::default());
        s.set_windows(vec![Window { area: Rect::new(450, 150, 120, 200), can_be_taken: true }]);
        (s.tool, s.options.guides) = (tool, guides);
        let all = Rect::new(0, 0, W, H);
        let mut shown = vec![0; frozen.len()];
        s.draw(&frozen, &mut shown, &mut icons, all);
        let button = s.bar().buttons[3].1;
        let moves = [p(button.x + 3, button.y + 3), p(5, 200), p(500, 200), p(501, 201), p(700, 390), p(650, 10), p(499, 199), p(501, 200), p(90, 350)];
        for (i, at) in moves.into_iter().enumerate() {
            if i == 3 {
                let change = s.pointer_pressed(p(500, 200));
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
            }
            let change = s.pointer_moved(at);
            if !change.redraw.is_empty() {
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
            }
            let mut expected = vec![0; frozen.len()];
            s.draw(&frozen, &mut expected, &mut icons, all);
            assert!(shown == expected, "different after move {i} with {tool}");
        }
    }

    #[test]
    fn buttons_work_only_when_released_on_them() {
        let mut s = screen();
        let at = |s: &CaptureScreen, id: &str| {
            let b = s.bar().buttons.iter().find(|(a, _)| matches!(a, Action::Tool(t) if t.id == id)).unwrap().1;
            p(b.x + 1, b.y + 1)
        };
        let (free, record) = (at(&s, "free"), at(&s, "_record"));
        s.pointer_pressed(free);
        assert_eq!(s.pointer_released(record), Change::default());
        s.pointer_pressed(free);
        s.pointer_released(free);
        assert_eq!(s.tool(), "free");
        s.pointer_pressed(record);
        assert_eq!(s.pointer_released(record).outcome, Some(Outcome::Start("_record")));
        let close = s.bar().buttons.last().unwrap().1;
        s.pointer_pressed(p(close.x, close.y));
        assert_eq!(s.pointer_released(p(close.x, close.y)).outcome, Some(Outcome::Cancelled));
    }

    /// The middle of a button.
    fn on(s: &CaptureScreen, wanted: Action) -> Point {
        let b = s.bar().buttons.iter().find(|(action, _)| *action == wanted).unwrap().1;
        p(b.x + b.w / 2, b.y + b.h / 2)
    }

    fn click(s: &mut CaptureScreen, at: Point) -> Change {
        s.pointer_moved(at);
        s.pointer_pressed(at);
        s.pointer_released(at)
    }

    #[test]
    fn the_menu_has_the_other_tools() {
        let mut s = screen();
        let more = on(&s, Action::More);
        let opened = click(&mut s, more);
        let menu = s.menu.as_ref().unwrap().area;
        assert_eq!(opened.redraw.intersect(menu), menu);
        assert_eq!((s.cursor(), s.waits_for_tip()), (Cursor::Arrow, false));
        // "more" and any other place only close it, and nothing is chosen there.
        assert_eq!(click(&mut s, more).outcome, None);
        assert!(!s.has_menu());
        click(&mut s, more);
        assert_eq!((click(&mut s, p(20, 390)).outcome, s.has_menu()), (None, false));
        // Another button works right away.
        click(&mut s, more);
        let free = s.bar().buttons.iter().map(|(action, _)| *action).find(|action| matches!(action, Action::Tool(tool) if tool.id == "free")).unwrap();
        let free = on(&s, free);
        click(&mut s, free);
        assert_eq!((s.tool(), s.has_menu()), ("free", false));
        // One of the menu, with the mouse and with the keyboard.
        click(&mut s, more);
        let rows = s.menu.as_ref().unwrap().readable();
        let buttons = s.bar().buttons.len();
        assert_eq!(s.readable().len(), buttons + rows.len());
        let first = s.bar().rest[0];
        click(&mut s, rows[0].middle());
        assert_eq!((s.take_pressed(), s.has_menu()), (Some(Action::Tool(first)), false));
        click(&mut s, more);
        s.key(Key::Down);
        s.key(Key::Down);
        s.key(Key::Enter);
        assert_eq!((s.take_pressed(), s.has_menu()), (Some(Action::Tool(s.bar().rest[1])), false));
        click(&mut s, more);
        s.key(Key::End);
        s.key(Key::Space);
        assert_eq!((s.take_pressed(), s.has_menu()), (s.bar().rest.last().map(|tool| Action::Tool(*tool)), false));
        click(&mut s, more);
        s.key(Key::End);
        s.key(Key::Home);
        s.key(Key::Space);
        assert_eq!(s.take_pressed(), Some(Action::Tool(first)));
        click(&mut s, more);
        s.choose_tool("rect");
        assert_eq!((s.tool(), s.has_menu()), ("rect", false));
    }

    #[test]
    fn the_bar_goes_to_the_monitor_with_the_pointer() {
        let mut s = screen();
        s.options.works = vec![Rect::new(0, 0, 500, 380), Rect::new(500, 0, 500, 400)];
        s.work = s.options.works[0];
        s.bar = s.bar.on(s.work, &s.look);
        let before = s.bar().area;
        assert!(before.right() <= 500);
        s.pointer_moved(p(400, 300));
        assert_eq!(s.bar().area, before);
        s.pointer_pressed(p(400, 300));
        s.pointer_moved(p(600, 350));
        assert_eq!(s.bar().area, before); // not while an area is dragged
        s.choose_tool("rect");
        let change = s.pointer_moved(p(601, 350));
        let after = s.bar().area;
        assert_eq!((after.x, after.y), (before.x + 500, before.y));
        assert_eq!(change.redraw.intersect(before.union(after)), before.union(after));
        assert_eq!(s.work(), s.options.works[1]);
        s.pointer_moved(p(550, -5)); // no monitor is there
        assert_eq!(s.bar().area, after);

        // The first one has larger scaling.
        s.options.looks = [1.5, 1.0].map(|scale| Look::new(true, Color::rgb(76, 194, 255), scale)).to_vec();
        let change = s.pointer_moved(p(400, 300));
        assert_eq!((s.look().scale, change.redraw, s.work()), (1.5, s.size, s.options.works[0]));
        assert_eq!(s.bar().area.h, (before.h as f32 * 1.5) as i32);
        s.pointer_moved(p(601, 350));
        assert_eq!((s.look().scale, s.bar().area), (1.0, after));
    }

    #[test]
    fn nothing_is_shown_for_a_pointer_that_is_elsewhere() {
        let mut s = screen();
        let window = Rect::new(100, 100, 600, 250);
        s.set_windows(vec![Window { area: window, can_be_taken: true }]);
        s.pointer_moved(p(200, 200));
        assert_eq!(s.lit(), window);
        assert!(!s.labels().1.is_empty());
        assert_eq!(s.pointer_left().redraw, s.size);
        assert_eq!((s.lit(), s.labels()), (Rect::EMPTY, (Rect::EMPTY, Rect::EMPTY)));
        s.pointer_moved(p(200, 200));
        s.pointer_pressed(p(200, 200));
        assert_eq!(s.pointer_left(), Change::default()); // the button is still down
    }

    #[test]
    fn another_tool_gives_up_what_was_dragged() {
        for adjust in [false, true] {
            let mut s = screen();
            s.options.adjust = adjust.then(|| ["Capture".into(), "Cancel".into()]);
            s.pointer_pressed(p(100, 200));
            s.pointer_moved(p(300, 300));
            if adjust {
                s.pointer_released(p(300, 300));
            }
            assert!(s.is_choosing());
            assert_eq!(s.choose_tool("center").redraw, s.size);
            assert_eq!((s.tool(), s.is_choosing(), s.lit()), ("center", false, Rect::EMPTY));
            assert_eq!(s.pointer_released(p(300, 300)).outcome, None);
        }
    }

    #[test]
    fn the_label_also_says_where_the_pointer_is() {
        let mut s = screen();
        s.options.origin = p(-1920, 40);
        s.pointer_pressed(p(100, 200));
        s.pointer_moved(p(300, 300));
        assert_eq!(s.detail().as_deref(), Some("X -1620  Y 340"));
        assert!(!s.labels().0.is_empty());
    }

    #[test]
    fn close_to_the_bar_is_on_the_bar() {
        let s = screen();
        let bar = s.bar().area;
        assert!(s.is_over_bar(p(bar.x - 8, bar.y - 8)) && s.is_over_bar(p(bar.x, bar.bottom() + 17)));
        assert!(!s.is_over_bar(p(bar.x - 9, bar.y)) && !s.is_over_bar(p(bar.x, bar.bottom() + 18)));
    }

    #[test]
    fn freeform_draws_the_same_in_parts_and_gives_its_shape() {
        let frozen = vec![0xFF80_8080; (W * H) as usize];
        let (mut s, mut icons) = (screen(), IconCache::default());
        s.tool = "free";
        let all = Rect::new(0, 0, W, H);
        let mut shown = vec![0; frozen.len()];
        s.draw(&frozen, &mut shown, &mut icons, all);
        let change = s.pointer_pressed(p(100, 100));
        s.draw(&frozen, &mut shown, &mut icons, change.redraw);
        let corners = [p(101, 100), p(300, 110), p(310, 300), p(150, 250), p(90, 320), p(-20, 200)];
        for at in corners {
            let change = s.pointer_moved(at);
            if !change.redraw.is_empty() {
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
            }
            let mut expected = vec![0; frozen.len()];
            s.draw(&frozen, &mut expected, &mut icons, all);
            assert!(shown == expected, "different at {at:?}");
        }
        let at = |x: i32, y: i32| shown[(y * W + x) as usize];
        assert_eq!((at(200, 200), at(600, 200)), (0xFF80_8080, 0xFF49_4949));
        let Some(Outcome::Shape(shape)) = s.pointer_released(p(0, 200)).outcome else { panic!("no shape") };
        assert_eq!(shape.len(), 6); // without the first small step, and inside of the screen
        assert_eq!(shape[5], p(0, 200));
    }

    #[test]
    fn a_free_line_around_nothing_is_no_picture() {
        for line in [vec![p(104, 103)], vec![p(120, 120), p(140, 140), p(160, 160)]] {
            let mut s = screen();
            s.tool = "free";
            s.pointer_pressed(p(100, 100));
            line.iter().for_each(|at| drop(s.pointer_moved(*at)));
            assert_eq!(s.pointer_released(line[line.len() - 1]).outcome, None, "{line:?}");
            assert_eq!(s.drawn, []);
        }
        let mut s = screen();
        s.tool = "free";
        s.pointer_pressed(p(100, 100));
        assert_eq!(s.pointer_released(p(101, 100)).outcome, Some(Outcome::Area(Rect::new(0, 0, W, H))));
    }

    #[test]
    fn shift_makes_a_square_while_the_mouse_stands_still() {
        let mut s = screen();
        s.pointer_pressed(p(100, 100));
        s.pointer_moved(p(300, 180));
        assert_eq!(s.chosen, Rect::new(100, 100, 200, 80));
        let change = s.set_shift(true);
        assert_eq!(s.chosen.w, s.chosen.h);
        assert!(!change.redraw.is_empty());
        s.set_shift(false);
        assert_eq!(s.chosen, Rect::new(100, 100, 200, 80));
    }

    fn prompt(formats: usize, adjust: bool) -> CaptureScreen {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let screen = Rect::new(0, 0, W, H);
        let formats = ["GIF", "MP4", "WebM"][..formats].iter().map(|name| (name.to_string(), format!("{name}  60 FPS"))).collect();
        let prompt = Prompt { text: "Drag".into(), monitor: screen, formats, chosen: 0, icon: "record", takes_windows: true, smallest: 10, right_button_cancels: true };
        let options = Options {
            magnifier: true, guides: true, center_shape: CenterShape::Free, monitors: vec![screen], works: vec![], looks: vec![],
            origin: Point { x: 0, y: 0 }, right_to_left: false, prompt: Some(prompt),
            adjust: adjust.then(|| ["Record".into(), "Cancel".into()]),
        };
        let mut s = CaptureScreen::new(W, H, Bar::new(&crate::tools::ALL, &PINNED, screen, crate::bar::Side::Top, &look), look, options, Rc::new(RefCell::new(crate::text::Boxes)));
        s.set_windows(vec![Window { area: Rect::new(50, 200, 300, 150), can_be_taken: true }]);
        s
    }

    #[test]
    fn a_recording_needs_an_area_or_a_window() {
        let click = |s: &mut CaptureScreen, from: Point, to: Point| {
            s.pointer_moved(from);
            s.pointer_pressed(from);
            s.pointer_moved(to);
            s.pointer_released(to).outcome
        };
        let mut s = prompt(3, false);
        assert_eq!(click(&mut s, p(400, 100), p(400, 100)), None); // not the whole screen
        assert_eq!(click(&mut s, p(400, 100), p(409, 120)), None);
        assert_eq!(click(&mut s, p(60, 210), p(60, 210)), Some(Outcome::Prepared(Rect::new(50, 200, 300, 150), 0, None)));
        assert_eq!(click(&mut s, p(400, 100), p(440, 120)), Some(Outcome::Prepared(Rect::new(400, 100, 40, 20), 0, None)));
    }

    #[test]
    fn the_format_can_be_changed_before() {
        let mut s = prompt(3, true);
        let bar = s.prompt.as_ref().unwrap();
        let (area, last) = (bar.area, p(bar.area.right() - 10, bar.area.y + 10));
        s.pointer_moved(last);
        assert_eq!(s.cursor(), Cursor::Hand);
        s.pointer_pressed(last);
        assert_eq!((s.pointer_released(last).outcome, s.detail()), (None, Some("WebM  60 FPS".into())));
        assert!(s.key(Key::Tab).redraw.intersect(area) == area && s.detail().as_deref() == Some("GIF  60 FPS"));
        s.set_shift(true);
        s.key(Key::Tab);
        s.set_shift(false);
        s.pointer_moved(p(400, 100));
        s.pointer_pressed(p(400, 100));
        assert!(!s.prompt_is_shown());
        s.pointer_moved(p(460, 150));
        assert_eq!(s.pointer_released(p(460, 150)).outcome, None);
        s.key(Key::Tab); // too late
        s.key(Key::Right);
        assert_eq!(s.key(Key::Enter).outcome, Some(Outcome::Prepared(Rect::new(401, 100, 60, 50), 2, None)));
    }

    #[test]
    fn a_prompt_without_formats_is_not_in_the_way() {
        let mut s = prompt(1, false);
        let middle = { let a = s.prompt.as_ref().unwrap().area; p(a.x + 5, a.y + 5) };
        s.pointer_moved(middle);
        assert!(s.prompt_is_shown() && s.cursor() == Cursor::Cross);
        s.pointer_moved(p(60, 210));
        assert!(!s.prompt_is_shown() && !s.labels().0.is_empty());
        s.pointer_moved(middle);
        s.pointer_pressed(middle);
        s.pointer_moved(p(middle.x + 50, middle.y + 50));
        assert!(matches!(s.pointer_released(p(middle.x + 50, middle.y + 50)).outcome, Some(Outcome::Prepared(..))));
    }
}
