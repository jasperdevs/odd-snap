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
use crate::shape;
use crate::text::Fonts;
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
    /// An area can be changed before it is taken. The texts are for "Capture" and "Cancel".
    pub adjust: Option<[String; 2]>,
    /// This is not for a screenshot. There is no bar with tools then.
    pub prompt: Option<Prompt>,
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
    /// What each button of the bar does, in the language of the user.
    tips: Vec<String>,
    tip_is_shown: bool,
    pointer: Option<Point>,
    /// Whether Shift is down.
    shift: bool,
    pressed_button: Option<usize>,
    /// A tool or the colors, until someone asks.
    pressed: Option<Action>,
    wants_menu: Option<Rect>,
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

impl CaptureScreen {
    pub fn new(width: i32, height: i32, bar: Bar, look: Look, mut options: Options, fonts: Rc<RefCell<dyn Fonts>>) -> Self {
        let prompt = options.prompt.take().map(|prompt| PromptBar::new(prompt, &look, &mut *fonts.borrow_mut()));
        Self {
            size: Rect::new(0, 0, width, height),
            look,
            options,
            fonts,
            bar,
            prompt,
            tool: "rect",
            color: Color::rgb(255, 0, 0),
            hovered: None,
            tips: Vec::new(),
            tip_is_shown: false,
            pointer: None,
            shift: false,
            pressed_button: None,
            pressed: None,
            wants_menu: None,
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

    pub fn set_shift(&mut self, shift: bool) {
        self.shift = shift;
    }

    /// One for each button of the bar.
    pub fn set_tips(&mut self, tips: Vec<String>) {
        self.tips = tips;
    }

    /// Whether `show_tip` should be called a moment later, if the pointer is still there.
    pub fn waits_for_tip(&self) -> bool {
        !self.tip_is_shown && self.is_over_button()
    }

    fn is_over_button(&self) -> bool {
        self.adjust.as_ref().map_or(self.hovered.is_some(), |adjust| adjust.controls.is_over_button())
    }

    pub fn show_tip(&mut self) -> Change {
        self.with_labels(|s| {
            s.tip_is_shown = s.is_over_button();
            Change::default()
        })
    }

    /// The tip next to its button, and its text.
    fn tip(&self) -> Option<(Rect, String)> {
        if !self.tip_is_shown {
            return None;
        }
        let (text, button, bar) = match &self.adjust {
            Some(adjust) => {
                let (text, button) = adjust.controls.tip()?;
                (text, button, adjust.controls.area)
            }
            None if self.bar_is_hidden() => return None,
            None => {
                let (text, button) = (self.tips.get(self.hovered?)?.clone(), self.bar.buttons[self.hovered?].1);
                let size = labels::tip(&self.look, &mut *self.fonts.borrow_mut(), &text);
                let anchor = self.bar.side.across(button, self.bar.area);
                return Some((self.bar.side.place(anchor, size, self.look.px(8), self.look.px(4), self.size), text));
            }
        };
        let size = labels::tip(&self.look, &mut *self.fonts.borrow_mut(), &text);
        Some((labels::place_tip(&self.look, size, button, bar, self.size), text))
    }

    pub fn bar(&self) -> &Bar {
        &self.bar
    }

    pub fn tool(&self) -> &'static str {
        self.tool
    }

    /// Draws the part of the window that `clip` covers. `frozen` is the picture of the screen.
    pub fn draw(&self, frozen: &[u32], to: &mut [u32], icons: &mut IconCache, clip: Rect) {
        let mut canvas = Canvas::new(to, self.size.w, self.size.h, clip);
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
            labels::draw_size(&mut canvas, &self.look, fonts, lit, self.detail(), size);
        }
        if !lens.is_empty() {
            let pixel = |p: Point| self.size.contains(p).then(|| frozen[(p.y * self.size.w + p.x) as usize]);
            labels::draw_lens(&mut canvas, &self.look, fonts, lens, self.on_picture(pointer), self.tool == "picker", pixel);
        }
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
            None => !self.bar_is_hidden() && self.bar.area.contains(p),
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
    pub fn is_choosing(&self) -> bool {
        self.from.is_some() || self.adjust.is_some()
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
        crate::tools::ALL.iter().any(|tool| tool.id == self.tool && tool.kind == crate::tools::Kind::Drawing)
    }

    pub fn has_prompt(&self) -> bool {
        self.prompt.is_some()
    }

    fn detail(&self) -> Option<&str> {
        self.prompt.as_ref()?.detail()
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
        let is_shown = is_shown(selection) && self.from.is_some() || self.detail().is_some() && self.from.is_none() && is_shown(self.lit());
        let size = match is_shown {
            true => place(labels::size_label(&self.look, &mut *self.fonts.borrow_mut(), self.lit(), self.detail()), 3, Rect::EMPTY),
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
        let state = |s: &Self| (s.labels(), s.guides_are_shown().then_some(s.pointer), s.tip().map_or(Rect::EMPTY, |(at, _)| at));
        let before = state(self);
        let mut change = act(self);
        let after = state(self);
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
            if key == Key::Tab {
                let Some(prompt) = s.prompt.as_mut().filter(|_| s.adjust.is_none() && s.from.is_none()) else { return Change::default() };
                prompt.step(!shift);
                return Change { redraw: prompt.area, outcome: None };
            }
            let Some(adjust) = &mut s.adjust else { return Change::default() };
            let (x, y) = match key {
                Key::Enter => return s.take_adjusted(),
                Key::Tab => return Change::default(),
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
        self.with_labels(|s| {
            s.pointer = Some(p);
            s.moved(p)
        })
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
            self.moved(p);
            self.from = None;
            if shape::bounds(&self.drawn).is_some_and(is_shown) {
                let shape = std::mem::take(&mut self.drawn);
                return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Shape(shape)) };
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
        self.pressed = Some(self.bar.buttons[i].0);
        match self.bar.buttons[i].0 {
            Action::Close => self.cancel(),
            Action::Tool(tool) if tool.kind == crate::tools::Kind::Action => {
                Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Start(tool.id)) }
            }
            Action::Tool(tool) => self.use_tool(tool.id),
            Action::More => {
                self.wants_menu = Some(self.bar.buttons[i].1);
                Change::default()
            }
            Action::Color => Change::default(),
        }
    }

    fn use_tool(&mut self, tool: &'static str) -> Change {
        let before = self.lit();
        self.tool = tool;
        self.outlined = Rect::EMPTY;
        Change { redraw: self.changed_from(before).redraw.union(self.bar.area), outcome: None }
    }

    /// From a menu or a shortcut. While something is dragged nothing changes.
    pub fn choose_tool(&mut self, id: &str) -> Change {
        match crate::tools::ALL.iter().find(|tool| tool.id == id) {
            Some(tool) if tool.kind == crate::tools::Kind::Action => Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Start(tool.id)) },
            Some(tool) if self.from.is_none() && self.adjust.is_none() => self.with_labels(|s| s.use_tool(tool.id)),
            _ => Change::default(),
        }
    }

    /// Once after a click on "more": the button, for the menu with `bar().rest` below it.
    pub fn take_menu(&mut self) -> Option<Rect> {
        self.wants_menu.take()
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

/// Whether a line drawn by hand goes around something.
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
        let options = Options { magnifier: true, guides: false, center_shape: CenterShape::Free, monitors: vec![Rect::new(0, 0, W, H)], adjust: None, prompt: None };
        let fonts = Rc::new(RefCell::new(crate::text::Boxes));
        CaptureScreen::new(W, H, Bar::new(&crate::tools::ALL, &PINNED, Rect::new(0, 0, W, H), crate::bar::Side::Top, &look), look, options, fonts)
    }

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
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
        s.set_tips((0..s.bar().buttons.len()).map(|i| format!("Tool {i}")).collect());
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

    fn prompt(formats: usize, adjust: bool) -> CaptureScreen {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let screen = Rect::new(0, 0, W, H);
        let formats = ["GIF", "MP4", "WebM"][..formats].iter().map(|name| (name.to_string(), format!("{name}  60 FPS"))).collect();
        let prompt = Prompt { text: "Drag".into(), monitor: screen, formats, chosen: 0, icon: "record", takes_windows: true, smallest: 10 };
        let options = Options {
            magnifier: true, guides: true, center_shape: CenterShape::Free, monitors: vec![screen], prompt: Some(prompt),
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
        assert_eq!((s.pointer_released(last).outcome, s.detail()), (None, Some("WebM  60 FPS")));
        assert!(s.key(Key::Tab).redraw.intersect(area) == area && s.detail() == Some("GIF  60 FPS"));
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
