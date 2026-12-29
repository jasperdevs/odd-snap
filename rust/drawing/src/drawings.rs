//! All drawings on a picture, which one is selected, what the mouse does to them, and undo. Rules are those of
//! `RegionOverlayForm.Selection.cs`, `Input*.cs`, `History.cs` and `CutOut.cs`.

use crate::document::{bake, Backdrop, Document, Picture};
use crate::drawing::{box_between, close_gap, level, straighten, Drawing, Kind, Text, TextBox};
use crate::hit::{glass, holds, meets, TURN_HANDLE};
use crate::paint::{Canvas, Kept, Paint};
use crate::painter::turn_into;
use crate::path::P;
use crate::random::Random;
use crate::surface::Surface;
use crate::turn::{self, Corner};
use crate::view::View;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::text::Fonts;
use serde_json::Map;
use std::cell::RefCell;
use std::sync::Arc;

const MOST_REMEMBERED: usize = 200;
const SAME_CHANGE_WITHIN: u64 = 1000;
const SNAP: i32 = 8;
pub const WEIGHTS: [f32; 4] = [0.25, 0.5, 1.0, 2.0];
pub const HIGHLIGHT: Color = Color::rgb(255, 220, 0);
const RED: Color = Color::rgb(255, 0, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// One that captures or crops. Nothing is selected then.
    Capture,
    Select,
    Arrow,
    CurvedArrow,
    Line,
    Ruler,
    Rectangle,
    Circle,
    Draw,
    Highlight,
    Blur,
    Blackout,
    Spotlight,
    Eraser,
    CutOut,
    Magnifier,
    Step,
    Emoji,
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What the next drawing looks like. Picking a drawing copies its style to here.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub color: Color,
    pub weight: f32,
    pub filled: bool,
    pub hand_drawn: bool,
    /// With its own color. Its place and words do not matter.
    pub text: Text,
    pub emoji: Option<String>,
    pub emoji_size: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: RED,
            weight: 1.0,
            filled: false,
            hand_drawn: false,
            text: Text {
                at: Point::default(),
                text: String::new(),
                size: 24.0,
                color: RED,
                bold: true,
                italic: false,
                outline: true,
                shadow: true,
                background: false,
                family: "Segoe UI".into(),
                outline_width: 2.0,
                text_box: TextBox::Fill,
            },
            emoji: None,
            emoji_size: 32.0,
        }
    }
}

/// What pressing the mouse button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Not for a drawing: the tool does something else, or there is nothing here to select.
    Nothing,
    /// Goes on with `drag` and `release`.
    Started,
    /// Complete already.
    Done,
    /// A text is typed from now on. `typing_mut` has it.
    Typing,
    /// Inside of the text that is typed: the caret goes there.
    InText,
}

#[derive(Clone, Debug)]
enum Action {
    None,
    /// From the first point to the pointer.
    Drag { from: Point, color: Color },
    /// Every point the pointer was at.
    Stroke { points: Vec<Point>, exact: bool },
    Change { index: usize, old: Arc<Drawing>, now: Arc<Drawing>, start: Point, how: Change },
    MoveText { grabbed: (i32, i32) },
    ResizeText { corner: usize, start: Point, size: f32 },
}

#[derive(Clone, Copy, Debug)]
enum Change {
    Move { grabbed: (i32, i32) },
    Handle { handle: usize, bounds: Rect },
}

#[derive(Clone, Debug)]
struct Typing {
    text: Text,
    /// The one that is changed, and its place between the others. It is not among them meanwhile.
    old: Option<(usize, Arc<Drawing>)>,
}

#[derive(Clone)]
struct State {
    picture: Arc<Image>,
    area: Rect,
    backdrop: Option<Backdrop>,
    list: Vec<Arc<Drawing>>,
    next_step: i32,
}

/// What is shown over the finished drawings while something happens.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Layer {
    Drawing(Arc<Drawing>),
    Spotlights(Vec<Rect>),
    Eraser(Rect, Color),
    Dashed(Rect),
    Band(Rect, bool),
    Emoji(Point, String, f32),
    Typing(Box<Text>),
    Chrome(Arc<Drawing>),
    Guides(bool, bool),
}

impl Layer {
    /// Belongs to the window, and not to the picture.
    pub(crate) fn is_over(&self) -> bool {
        matches!(self, Self::Typing(_) | Self::Chrome(_) | Self::Guides(..))
    }
}

/// How a canvas is shown in a window: how much larger, and where its corner is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub zoom: f32,
    pub at: P,
}

impl Sight {
    pub const PLAIN: Self = Self { zoom: 1.0, at: (0.0, 0.0) };

    pub fn to_window(&self, p: P) -> P {
        (p.0 * self.zoom + self.at.0, p.1 * self.zoom + self.at.1)
    }

    pub fn to_canvas(&self, p: Point) -> Point {
        crate::path::whole(((p.x as f32 - self.at.0) / self.zoom, (p.y as f32 - self.at.1) / self.zoom))
    }

    /// Of an area, in whole pixels.
    pub fn area(&self, area: Rect) -> Rect {
        turn_into(area, &|p| self.to_window(p))
    }

    fn view(&self, view: &View) -> View {
        let mut look = view.look;
        look.scale *= self.zoom;
        View { look, picture_scale: view.picture_scale / self.zoom, ..*view }
    }
}

/// Where the text that is typed is in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    pub frame: Rect,
    /// Where the first letter begins, and the top of the line.
    pub start: Point,
    pub style: oddsnap_core::text::Style,
}

pub struct Drawings {
    state: State,
    past: Vec<State>,
    future: Vec<State>,
    last_change: Option<(&'static str, u64)>,
    tool: Tool,
    style: Style,
    selected: Option<usize>,
    /// Picked by hand, not just made. Only then do color and thickness change it.
    picked: bool,
    action: Action,
    /// Where the pointer is, and what was held with it.
    at: Option<(Point, Modifiers)>,
    guides: (bool, bool),
    typing: Option<Typing>,
    seeds: Random,
    next_seed: i32,
    kept: RefCell<Kept>,
}

impl Drawings {
    /// `seed` is any number. Hand-drawn lines wobble differently with another one.
    pub fn new(picture: Arc<Image>, seed: i32) -> Self {
        let area = Rect::new(0, 0, picture.width, picture.height);
        let mut seeds = Random::new(seed);
        let next_seed = seeds.next();
        Self {
            state: State { picture, area, backdrop: None, list: Vec::new(), next_step: 1 },
            past: Vec::new(),
            future: Vec::new(),
            last_change: None,
            tool: Tool::Select,
            style: Style::default(),
            selected: None,
            picked: false,
            action: Action::None,
            at: None,
            guides: (false, false),
            typing: None,
            seeds,
            next_seed,
            kept: RefCell::default(),
        }
    }

    pub fn list(&self) -> &[Arc<Drawing>] {
        &self.state.list
    }

    pub fn picture(&self) -> &Arc<Image> {
        &self.state.picture
    }

    /// Where the picture is on the canvas. The rest of the canvas is empty.
    pub fn area(&self) -> Rect {
        self.state.area
    }

    pub fn backdrop(&self) -> Option<&Backdrop> {
        self.state.backdrop.as_ref()
    }

    pub fn next_step(&self) -> i32 {
        self.state.next_step
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn style(&self) -> &Style {
        &self.style
    }

    /// For the next drawings only. What is selected stays as it is.
    pub fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    pub fn selected(&self) -> Option<&Arc<Drawing>> {
        if self.typing.is_some() || self.tool == Tool::Capture {
            return None;
        }
        self.state.list.get(self.selected?)
    }

    /// The selected one, if it was not only just made.
    pub fn picked(&self) -> Option<&Arc<Drawing>> {
        self.selected().filter(|_| self.picked)
    }

    /// Whether something is being drawn or changed with the button held down.
    pub fn is_busy(&self) -> bool {
        !matches!(self.action, Action::None)
    }

    /// The picture on the canvas, without a background around it.
    pub fn picture_area(&self) -> Rect {
        match &self.state.backdrop {
            Some(backdrop) => backdrop.shown_in(self.state.area),
            None => self.state.area,
        }
    }

    /// The same on the real picture, which may be shown smaller.
    pub(crate) fn picture_area_on(&self, real: &Image) -> Rect {
        let whole = Rect::new(0, 0, real.width, real.height);
        self.state.backdrop.as_ref().map_or(whole, |backdrop| backdrop.shown_in(whole))
    }

    fn with<T>(&self, view: &View, fonts: &mut dyn Fonts, act: impl FnOnce(&mut Paint, &Canvas) -> T) -> T {
        let mut kept = self.kept.borrow_mut();
        let canvas = Canvas { picture: &self.state.picture, area: self.picture_area(), list: &self.state.list };
        act(&mut Paint { view, fonts, kept: &mut kept }, &canvas)
    }

    fn whole(&self) -> Rect {
        Rect::new(0, 0, self.state.picture.width, self.state.picture.height)
    }

    // Undo

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Before every change. Changes with the same name right after each other, like dragging through colors, are one step.
    fn remember(&mut self, change: Option<(&'static str, u64)>) {
        let same = match (change, self.last_change) {
            (Some((name, now)), Some((last, at))) => name == last && now.saturating_sub(at) < SAME_CHANGE_WITHIN && !self.past.is_empty(),
            _ => false,
        };
        self.last_change = change;
        self.future.clear();
        if !same {
            self.past.push(self.state.clone());
            if self.past.len() > MOST_REMEMBERED {
                self.past.remove(0);
            }
        }
    }

    pub fn undo(&mut self) -> bool {
        self.finish_text();
        self.cancel();
        let Some(state) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.state, state));
        self.last_change = None;
        self.deselect();
        true
    }

    pub fn redo(&mut self) -> bool {
        self.finish_text();
        self.cancel();
        let Some(state) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.state, state));
        self.last_change = None;
        self.deselect();
        true
    }

    // Selecting

    pub fn deselect(&mut self) {
        self.selected = None;
        self.picked = false;
    }

    pub fn pick(&mut self, index: usize) {
        self.selected = Some(index);
        self.picked = true;
        let Some(drawing) = self.selected().cloned() else { return };
        if let Some(color) = drawing.color() {
            if matches!(drawing.kind, Kind::Text(_)) {
                self.style.text.color = color;
            } else {
                self.style.color = color;
            }
        }
        if drawing.takes_weight() {
            self.style.weight = drawing.weight;
        }
        if drawing.can_be_hand_drawn() {
            self.style.hand_drawn = drawing.hand_drawn;
        }
        if let Kind::Rectangle { filled, .. } | Kind::Circle { filled, .. } = drawing.kind {
            self.style.filled = filled;
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.finish_text();
        self.cancel();
        let goes_on = tool == Tool::Select && self.selected().is_some();
        if tool != self.tool && !goes_on {
            self.deselect();
        }
        self.tool = tool;
        if let (true, Some(index)) = (goes_on, self.selected) {
            self.pick(index);
        }
    }

    pub fn drawing_at(&self, p: Point, view: &View, fonts: &mut dyn Fonts) -> Option<usize> {
        self.with(view, fonts, |paint, canvas| paint.hit(canvas.list, p))
    }

    /// Which handle of the selected drawing is here: 0 and 1 are the ends of a line, or 0 to 3 the corners and 4 turns it.
    pub fn handle_at(&self, p: Point, view: &View, fonts: &mut dyn Fonts) -> Option<usize> {
        let selected = self.selected()?;
        self.with(view, fonts, |paint, _| paint.handle_at(selected, p))
    }

    pub fn handles(&self, view: &View, fonts: &mut dyn Fonts) -> Vec<P> {
        self.selected().map_or(Vec::new(), |selected| self.with(view, fonts, |paint, _| paint.handles(selected)))
    }

    pub fn bounds(&self, drawing: &Drawing, view: &View, fonts: &mut dyn Fonts) -> Rect {
        self.with(view, fonts, |paint, _| paint.bounds(drawing))
    }

    /// What pressing the button here would take hold of.
    pub fn would_pick(&self, p: Point, held: Modifiers, view: &View, fonts: &mut dyn Fonts) -> Option<usize> {
        if self.typing.is_some() || self.tool == Tool::Capture {
            return None;
        }
        self.with(view, fonts, |paint, canvas| {
            if self.tool == Tool::Select || held.ctrl {
                return paint.hit(canvas.list, p);
            }
            if held.alt {
                return None;
            }
            match self.selected {
                Some(last) if canvas.list.get(last).is_some_and(|drawing| paint.is_on(drawing, p)) => Some(last),
                _ => paint.hit_for_tool(canvas.list, p, self.tool),
            }
        })
    }

    // The mouse

    pub fn press(&mut self, p: Point, held: Modifiers, clicks: u32, view: &View, fonts: &mut dyn Fonts) -> Pressed {
        self.at = Some((p, held));
        if self.typing.is_some() {
            return self.press_while_typing(p, view, fonts);
        }
        if self.tool == Tool::Capture {
            return Pressed::Nothing;
        }
        if self.tool == Tool::Emoji {
            if let Some(emoji) = self.style.emoji.clone() {
                let size = self.style.emoji_size;
                self.add(Kind::Emoji { at: emoji_place(p, size), emoji, size });
                return Pressed::Done;
            }
        }
        if self.tool == Tool::Text {
            if let Some(index) = self.with(view, fonts, |paint, canvas| paint.hit_text(canvas.list, p)) {
                self.edit_text(index);
                if let Some(typing) = &self.typing {
                    self.action = Action::MoveText { grabbed: (p.x - typing.text.at.x, p.y - typing.text.at.y) };
                }
                return Pressed::Typing;
            }
        }

        if let (Some(handle), Some(index)) = (self.handle_at(p, view, fonts), self.selected) {
            let bounds = self.with(view, fonts, |paint, canvas| paint.unturned(&canvas.list[index]));
            self.begin_change(index, p, Change::Handle { handle, bounds });
            return Pressed::Started;
        }
        if let Some(index) = self.would_pick(p, held, view, fonts) {
            if clicks == 2 && self.edit_text(index) {
                return Pressed::Typing;
            }
            self.pick(index);
            let bounds = self.bounds(&self.state.list[index], view, fonts);
            self.begin_change(index, p, Change::Move { grabbed: (p.x - bounds.x, p.y - bounds.y) });
            return Pressed::Started;
        }
        self.deselect();

        match self.tool {
            Tool::Capture | Tool::Select | Tool::Emoji => return Pressed::Nothing,
            Tool::Text => {
                self.typing = Some(Typing { text: Text { at: p, text: String::new(), ..self.style.text.clone() }, old: None });
                return Pressed::Typing;
            }
            Tool::Step => {
                self.add(Kind::Step { at: p, number: self.state.next_step, color: self.style.color });
                self.state.next_step += 1;
                return Pressed::Done;
            }
            Tool::Draw => self.action = Action::Stroke { points: vec![p], exact: !view.smooth },
            Tool::CurvedArrow => self.action = Action::Stroke { points: vec![p], exact: false },
            _ => {
                let picture = &self.state.picture;
                let (x, y) = (p.x.clamp(0, picture.width - 1), p.y.clamp(0, picture.height - 1));
                let pixel = picture.pixels[(y * picture.width + x) as usize];
                let color = if self.tool == Tool::Eraser { from_number(pixel) } else { self.style.color };
                self.action = Action::Drag { from: p, color };
            }
        }
        Pressed::Started
    }

    fn begin_change(&mut self, index: usize, start: Point, how: Change) {
        let old = self.state.list[index].clone();
        self.action = Action::Change { index, now: old.clone(), old, start, how };
    }

    /// The pointer moved, with or without the button.
    pub fn drag(&mut self, p: Point, held: Modifiers, view: &View, fonts: &mut dyn Fonts) {
        self.at = Some((p, held));
        match &mut self.action {
            Action::Stroke { points, .. } => {
                if held.shift && self.tool == Tool::Draw {
                    let start = points[0];
                    *points = vec![start, level(start, p, true)];
                } else {
                    points.push(p);
                }
            }
            Action::Change { .. } => self.change(p, held, view, fonts),
            Action::MoveText { grabbed } => {
                let to = Point { x: p.x - grabbed.0, y: p.y - grabbed.1 };
                let Some(typing) = &mut self.typing else { return };
                typing.text.at = to;
                let text = typing.text.clone();
                let bounds = self.with(view, fonts, |paint, _| paint.text_bounds(&text));
                let to = self.snap(bounds, to, view);
                if let Some(typing) = &mut self.typing {
                    typing.text.at = to;
                }
            }
            Action::ResizeText { corner, start, size } => {
                let (dx, dy) = ((p.x - start.x) as f32, (p.y - start.y) as f32);
                let (x, y) = (if *corner % 2 == 0 { -dx } else { dx }, if *corner < 2 { -dy } else { dy });
                if let Some(typing) = &mut self.typing {
                    typing.text.size = (*size + (x + y) * 0.15).clamp(10.0, 120.0);
                }
            }
            Action::Drag { .. } | Action::None => {}
        }
    }

    fn change(&mut self, p: Point, held: Modifiers, view: &View, fonts: &mut dyn Fonts) {
        let Action::Change { index, old, now, start, how } = self.action.clone() else { return };
        let next = match how {
            Change::Handle { handle, .. } if old.has_ends() => old.with_end(handle, p, held.shift),
            Change::Handle { handle: TURN_HANDLE, bounds } => old.turned(bounds, turn::angle(turn::middle(bounds), crate::path::point(p), held.shift)),
            Change::Handle { bounds, .. } if bounds.is_empty() => Drawing::clone(&old),
            Change::Handle { handle, bounds } => {
                let corner = Corner { left: handle % 2 == 0, top: handle < 2 };
                old.stretched(bounds, turn::resize(bounds, old.rotation, corner, start, p, held.shift || old.keeps_shape()))
            }
            Change::Move { grabbed } => {
                // A click is not a move.
                if Arc::ptr_eq(&old, &now) && (p.x - start.x).abs() < 3 && (p.y - start.y).abs() < 3 {
                    return;
                }
                let before = self.bounds(&now, view, fonts);
                let wanted = Point { x: p.x - grabbed.0, y: p.y - grabbed.1 };
                let to = self.snap(Rect { x: wanted.x, y: wanted.y, ..before }, wanted, view);
                if (to.x, to.y) == (before.x, before.y) {
                    return;
                }
                now.moved(to.x - before.x, to.y - before.y)
            }
        };
        if matches!(how, Change::Handle { .. }) {
            self.guides = (false, false);
        }
        if next != *now {
            self.action = Action::Change { index, old, now: Arc::new(next), start, how };
        }
    }

    /// Moves something to the middle when it is almost there.
    fn snap(&mut self, bounds: Rect, wanted: Point, view: &View) -> Point {
        let middle = self.middle(view);
        let (x, y) = (middle.x - (bounds.x + bounds.w / 2), middle.y - (bounds.y + bounds.h / 2));
        self.guides = (x.abs() <= SNAP, y.abs() <= SNAP);
        Point { x: wanted.x + if self.guides.0 { x } else { 0 }, y: wanted.y + if self.guides.1 { y } else { 0 } }
    }

    fn middle(&self, view: &View) -> Point {
        view.middle.unwrap_or(Point { x: self.state.picture.width / 2, y: self.state.picture.height / 2 })
    }

    pub fn release(&mut self, p: Point, held: Modifiers, view: &View, fonts: &mut dyn Fonts) {
        self.at = Some((p, held));
        self.guides = (false, false);
        match std::mem::replace(&mut self.action, Action::None) {
            Action::Drag { from, .. } if self.tool == Tool::CutOut => {
                if let Some((band, level)) = self.band(from, p) {
                    self.cut_out(band, level, view, fonts);
                }
            }
            Action::Drag { from, color } => {
                if let Some(kind) = self.dragged(from, p, held, color, false) {
                    self.add(kind);
                }
            }
            Action::Stroke { points, .. } if self.tool == Tool::CurvedArrow => {
                let length = crate::path::length(&points.iter().map(|p| crate::path::point(*p)).collect::<Vec<_>>());
                if points.len() >= 2 && length > 5.0 {
                    self.add(Kind::CurvedArrow { points, color: self.style.color });
                }
            }
            Action::Stroke { mut points, exact } => {
                if exact && points.last() != Some(&p) {
                    points.push(p);
                }
                if points.len() >= if exact { 1 } else { 2 } {
                    if held.shift {
                        points = vec![points[0], level(points[0], p, true)];
                    }
                    self.add(Kind::Pen { points, color: self.style.color, exact });
                }
            }
            Action::Change { index, old, now, .. } => {
                if now != old {
                    self.remember(None);
                    self.state.list[index] = now;
                }
            }
            Action::MoveText { .. } | Action::ResizeText { .. } | Action::None => {}
        }
    }

    /// Gives up what is being drawn or changed.
    pub fn cancel(&mut self) {
        self.action = Action::None;
        self.guides = (false, false);
    }

    /// The pointer left the picture.
    pub fn leave(&mut self) {
        if !self.is_busy() {
            self.at = None;
        }
    }

    /// What dragging from one point to another makes. It shows a little earlier than it stays.
    fn dragged(&self, from: Point, p: Point, held: Modifiers, color: Color, preview: bool) -> Option<Kind> {
        let larger = |rect: Rect, least: i32| (rect.w > least && rect.h > least).then_some(rect);
        let long = |to: Point, least: f32| crate::path::distance(crate::path::point(from), crate::path::point(to)) > least;
        let area = Rect::between(from, p);
        let shape = || larger(box_between(from, p, held.shift), if preview { 1 } else { 2 });
        let filled = self.style.filled;
        let end = straighten(from, p, held.shift);
        Some(match self.tool {
            Tool::Arrow if preview || long(end, 5.0) => Kind::Arrow { from, to: end, color },
            Tool::Line if preview || long(end, 5.0) => Kind::Line { from, to: end, color },
            Tool::Ruler => {
                let to = level(from, p, held.shift);
                if !preview && !long(to, 3.0) {
                    return None;
                }
                Kind::Ruler { from, to }
            }
            Tool::Rectangle => Kind::Rectangle { rect: shape()?, color, filled },
            Tool::Circle => Kind::Circle { rect: shape()?, color, filled },
            Tool::Highlight => Kind::Highlight { rect: larger(area, if preview { 1 } else { 2 })?, color: HIGHLIGHT },
            Tool::Blur => Kind::Blur(larger(area, if preview { 2 } else { 3 })?),
            Tool::Blackout => Kind::Blackout(larger(area, if preview { 0 } else { 3 })?),
            Tool::Spotlight => Kind::Spotlight(larger(area, if preview { 0 } else { 3 })?),
            Tool::Eraser => Kind::Eraser { rect: larger(area, if preview { 0 } else { 1 })?, color },
            Tool::Magnifier if self.whole().contains(p) => self.magnifier(p),
            _ => return None,
        })
    }

    /// The glass is next to the spot it shows, on whichever side has room.
    fn magnifier(&self, p: Point) -> Kind {
        let source = Rect::new(p.x - 20, p.y - 20, 41, 41);
        let size = glass(p, source, 1.0).w;
        let place = |at: i32, room: i32| if at + 20 + size + 6 > room { at - 20 - size } else { at + 20 };
        Kind::Magnifier { at: Point { x: place(p.x, self.state.picture.width), y: place(p.y, self.state.picture.height) }, source }
    }

    fn styled(&self, kind: Kind) -> Drawing {
        let mut drawing = Drawing::from(kind);
        if drawing.takes_weight() {
            drawing.weight = self.style.weight;
        }
        if drawing.can_be_hand_drawn() {
            (drawing.hand_drawn, drawing.seed) = (self.style.hand_drawn, self.next_seed);
        }
        drawing
    }

    /// Adds a drawing in the style of the tool.
    pub fn add(&mut self, kind: Kind) {
        self.remember(None);
        let drawing = self.styled(kind);
        self.selected = drawing.stays_at_hand().then_some(self.state.list.len());
        self.picked = false;
        self.state.list.push(Arc::new(drawing));
        self.next_seed = self.seeds.next();
    }

    /// Another picture on top, at its real size unless that covers most of what is already here.
    pub fn add_picture(&mut self, picture: Picture, view: &View) {
        self.finish_text();
        self.cancel();
        let area = self.state.area;
        let (width, height) = (f64::from(picture.image.width), f64::from(picture.image.height));
        let scale = (1.0 / f64::from(view.picture_scale)).min(f64::from(area.w) * 0.6 / width).min(f64::from(area.h) * 0.6 / height);
        let (w, h) = (((width * scale) as i32).max(8), ((height * scale) as i32).max(8));
        let rect = Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h);
        self.add(Kind::Image { rect, picture: Arc::new(picture), opacity: 1.0 });
        self.tool = Tool::Select;
        self.pick(self.state.list.len() - 1);
    }

    // Typing

    /// The text that is being typed or changed.
    pub fn typing(&self) -> Option<&Text> {
        self.typing.as_ref().map(|typing| &typing.text)
    }

    pub fn typing_mut(&mut self) -> Option<&mut Text> {
        self.typing.as_mut().map(|typing| &mut typing.text)
    }

    /// Where the text is that is being typed, with its frame.
    pub fn typing_bounds(&self, view: &View, fonts: &mut dyn Fonts) -> Option<Rect> {
        let text = self.typing()?;
        Some(self.with(view, fonts, |paint, _| paint.text_bounds(text)))
    }

    /// False when this is not a text.
    pub fn edit_text(&mut self, index: usize) -> bool {
        self.finish_text();
        let Some(old) = self.state.list.get(index).cloned() else { return false };
        let Kind::Text(text) = &old.kind else { return false };
        self.cancel();
        self.deselect();
        self.state.list.remove(index);
        self.style.text = Text { text: String::new(), ..text.clone() };
        self.typing = Some(Typing { text: text.clone(), old: Some((index, old)) });
        true
    }

    fn press_while_typing(&mut self, p: Point, view: &View, fonts: &mut dyn Fonts) -> Pressed {
        let Some(text) = self.typing().cloned() else { return Pressed::Nothing };
        let (handles, bounds) = self.with(view, fonts, |paint, _| (paint.text_handles(&text), paint.text_bounds(&text)));
        let size = view.look.px(22);
        let corner = handles.into_iter().position(|handle| {
            let handle = crate::path::whole(handle);
            Rect::new(handle.x - size / 2, handle.y - size / 2, size, size).contains(p)
        });
        if let Some(corner) = corner {
            self.action = Action::ResizeText { corner, start: p, size: text.size };
            return Pressed::Started;
        }
        if bounds.contains(p) {
            return Pressed::InText;
        }
        if bounds.grow(10).contains(p) {
            self.action = Action::MoveText { grabbed: (p.x - text.at.x, p.y - text.at.y) };
            return Pressed::Started;
        }
        self.finish_text();
        Pressed::Done
    }

    /// Keeps the text that was typed. One without words is removed.
    pub fn finish_text(&mut self) {
        let Some(Typing { text, old }) = self.typing.take() else { return };
        self.cancel();
        self.style.text = Text { text: String::new(), ..text.clone() };
        let empty = text.text.is_empty();
        let Some((index, old)) = old else {
            if !empty {
                self.add(Kind::Text(text));
            }
            return;
        };

        // Back in its place between the other drawings, and one step to undo.
        let index = index.min(self.state.list.len());
        self.state.list.insert(index, old.clone());
        let new = Drawing { kind: Kind::Text(text), ..Drawing::clone(&old) };
        if empty {
            self.remember(None);
            self.state.list.remove(index);
            return;
        }
        if new != *old {
            self.remember(None);
            self.state.list[index] = Arc::new(new);
        }
        self.pick(index);
    }

    // Changing what is selected

    /// Changes with the same name within a second are one step to undo. `now` is any clock in milliseconds.
    pub fn replace_selected(&mut self, changed: Drawing, change: Option<(&'static str, u64)>) {
        let (Some(selected), Some(index)) = (self.selected(), self.selected) else { return };
        if changed == **selected {
            return;
        }
        self.remember(change);
        self.state.list[index] = Arc::new(changed);
    }

    fn change_picked(&mut self, change: Option<(&'static str, u64)>, how: impl FnOnce(&mut Drawing)) {
        if let Some(picked) = self.picked() {
            let mut changed = Drawing::clone(picked);
            how(&mut changed);
            self.replace_selected(changed, change);
        }
    }

    /// The color that is shown and chosen: of the text that is typed or selected, or of everything else.
    pub fn color(&self) -> Color {
        if let Some(text) = self.typing() {
            text.color
        } else if self.takes_text_color() {
            self.style.text.color
        } else {
            self.style.color
        }
    }

    /// Whether the color that is chosen now is the one of text.
    pub fn takes_text_color(&self) -> bool {
        self.typing.is_some() || self.picked().map_or(self.tool == Tool::Text, |picked| matches!(picked.kind, Kind::Text(_)))
    }

    pub fn set_color(&mut self, color: Color, now: u64) {
        if self.takes_text_color() {
            self.style.text.color = color;
        } else {
            self.style.color = color;
        }
        if let Some(typing) = &mut self.typing {
            typing.text.color = color;
        }
        self.change_picked(Some(("color", now)), |drawing| *drawing = drawing.with_color(color));
    }

    pub fn set_weight(&mut self, weight: f32) {
        self.style.weight = weight;
        self.change_picked(None, |drawing| {
            if drawing.takes_weight() {
                drawing.weight = weight;
            }
        });
    }

    pub fn set_filled(&mut self, new: bool) {
        self.style.filled = new;
        self.change_picked(None, |drawing| {
            if let Kind::Rectangle { filled, .. } | Kind::Circle { filled, .. } = &mut drawing.kind {
                *filled = new;
            }
        });
    }

    pub fn set_hand_drawn(&mut self, hand_drawn: bool) {
        self.style.hand_drawn = hand_drawn;
        self.change_picked(None, |drawing| {
            if drawing.can_be_hand_drawn() {
                drawing.hand_drawn = hand_drawn;
            }
        });
    }

    /// For the arrow keys.
    pub fn nudge(&mut self, dx: i32, dy: i32, now: u64) {
        if let Some(moved) = self.selected().map(|selected| selected.moved(dx, dy)) {
            self.replace_selected(moved, Some(("nudge", now)));
        }
    }

    /// For lining up an added picture with the one below.
    pub fn toggle_see_through(&mut self) {
        let Some(mut drawing) = self.selected().map(|selected| Drawing::clone(selected)) else { return };
        if let Kind::Image { opacity, .. } = &mut drawing.kind {
            *opacity = if *opacity < 1.0 { 1.0 } else { 0.5 };
            self.replace_selected(drawing, None);
        }
    }

    pub fn set_step_number(&mut self, new: i32) {
        let Some(mut drawing) = self.selected().map(|selected| Drawing::clone(selected)) else { return };
        let Kind::Step { number, .. } = &mut drawing.kind else { return };
        *number = new;
        self.replace_selected(drawing, None);
        self.state.next_step = self.steps().max().unwrap_or(0).saturating_add(1);
    }

    fn steps(&self) -> impl Iterator<Item = i32> + '_ {
        self.state.list.iter().filter_map(|drawing| if let Kind::Step { number, .. } = drawing.kind { Some(number) } else { None })
    }

    pub fn delete_selected(&mut self) {
        let (Some(drawing), Some(index)) = (self.selected().cloned(), self.selected) else { return };
        self.cancel();
        self.remember(None);
        self.state.list.remove(index);
        self.deselect();
        let Kind::Step { number: gone, .. } = drawing.kind else { return };
        if self.steps().any(|number| number == gone) {
            return;
        }
        // Close the gap, so 1 2 3 4 without its 2 becomes 1 2 3.
        for drawing in &mut self.state.list {
            if let Kind::Step { number, .. } = drawing.kind {
                if number > gone {
                    if let Kind::Step { number, .. } = &mut Arc::make_mut(drawing).kind {
                        *number -= 1;
                    }
                }
            }
        }
        self.state.next_step = (self.state.next_step - 1).max(1);
    }

    pub fn duplicate_selected(&mut self) {
        let Some(mut copy) = self.selected().map(|selected| selected.moved(16, 16)) else { return };
        self.cancel();
        copy.seed = self.seeds.next();
        self.remember(None);
        self.state.list.push(Arc::new(copy));
        self.pick(self.state.list.len() - 1);
    }

    pub fn bring_to_front(&mut self) {
        self.move_selected_to(self.state.list.len().saturating_sub(1));
    }

    pub fn send_to_back(&mut self) {
        self.move_selected_to(0);
    }

    pub fn move_selected_to(&mut self, index: usize) {
        let (Some(drawing), Some(old)) = (self.selected().cloned(), self.selected) else { return };
        if index == old || index >= self.state.list.len() {
            return;
        }
        self.cancel();
        self.remember(None);
        self.state.list.remove(old);
        self.state.list.insert(index, drawing);
        self.selected = Some(index);
    }

    // The picture below

    /// The band that a drag removes: a level one when it goes more up or down. None when it is too thin, or everything.
    pub fn band(&self, from: Point, to: Point) -> Option<(Rect, bool)> {
        let area = self.state.area;
        let level = (to.y - from.y).abs() >= (to.x - from.x).abs();
        let band = if level {
            let (top, bottom) = (from.y.min(to.y).clamp(area.y, area.bottom()), from.y.max(to.y).clamp(area.y, area.bottom()));
            Rect::edges(area.x, top, area.right(), bottom)
        } else {
            let (left, right) = (from.x.min(to.x).clamp(area.x, area.right()), from.x.max(to.x).clamp(area.x, area.right()));
            Rect::edges(left, area.y, right, area.bottom())
        };
        let (size, all) = if level { (band.h, area.h) } else { (band.w, area.w) };
        (size >= 2 && size < all).then_some((band, level))
    }

    /// Removes a band and closes the gap. Drawings move along.
    pub fn cut_out(&mut self, band: Rect, level: bool, view: &View, fonts: &mut dyn Fonts) {
        let area = self.state.area;
        let old = self.state.picture.clone();
        let from = |x: i32, y: i32| if level { (x, if y >= band.y { y + band.h } else { y }) } else { (if x >= band.x { x + band.w } else { x }, y) };
        let pixel = |x: i32, y: i32| old.pixels[(y * old.width + x) as usize];
        let taken: Vec<Arc<Drawing>> = self.with(view, fonts, |paint, canvas| {
            let gone = |bounds: Rect| {
                if level { bounds.y >= band.y && bounds.bottom() <= band.bottom() } else { bounds.x >= band.x && bounds.right() <= band.right() }
            };
            let left = canvas.list.iter().filter(|drawing| matches!(drawing.kind, Kind::Unknown(_)) || !gone(paint.bounds(drawing))).cloned().collect::<Vec<_>>();
            left.into_iter().map(|drawing| freeze(paint, canvas, drawing, |source| meets(source, band))).collect()
        });

        if view.cuts_shrink {
            let (width, height) = if level { (area.w, area.h - band.h) } else { (area.w - band.w, area.h) };
            let place = |x: i32, y: i32| {
                let (x, y) = from(x + area.x, y + area.y);
                pixel(x, y)
            };
            let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| place(x, y)).collect();
            let next = Arc::new(Image { pixels, width, height });
            let map = |p: P| {
                let p = close_gap(p, band, level);
                (p.0 - area.x as f32, p.1 - area.y as f32)
            };
            self.change_picture(next, Rect::new(0, 0, width, height), &map, 1.0, Some(taken), None, view, fonts);
            return;
        }

        let mut next = Image::clone(&old);
        Surface::new(&mut next, area).set(area, |x, y| {
            let (x, y) = from(x, y);
            Some(if x < area.right() && y < area.bottom() { pixel(x, y) } else { 0xFF00_0000 })
        });
        let moved = self.taken_along(&taken, &|p| close_gap(p, band, level), 1.0, view, fonts);
        self.remember(None);
        self.state.list = moved;
        self.state.picture = Arc::new(next);
        self.deselect();
    }

    fn taken_along(&self, list: &[Arc<Drawing>], map: &dyn Fn(P) -> P, scale: f32, view: &View, fonts: &mut dyn Fonts) -> Vec<Arc<Drawing>> {
        self.with(view, fonts, |paint, _| {
            list.iter()
                .filter_map(|drawing| {
                    let bounds = paint.bounds(drawing);
                    drawing.taken_along(map, scale, bounds).map(Arc::new)
                })
                .collect()
        })
    }

    /// Goes on with another picture, for cropping, turning and resizing. `area` is where it is on the new canvas, `map`
    /// says where a point of the old canvas ends up, and `scale` how much larger things get. `list` can have other
    /// drawings than those that are here now. Those outside of the new area are dropped.
    #[allow(clippy::too_many_arguments)]
    pub fn change_picture(
        &mut self, picture: Arc<Image>, area: Rect, map: &dyn Fn(P) -> P, scale: f32, list: Option<Vec<Arc<Drawing>>>, backdrop: Option<Backdrop>, view: &View,
        fonts: &mut dyn Fonts,
    ) {
        self.finish_text();
        self.cancel();
        let list = list.unwrap_or_else(|| self.state.list.clone());
        let moved = self.taken_along(&list, map, scale, view, fonts);
        let inside = self.with(view, fonts, |paint, _| {
            moved.into_iter().filter(|drawing| matches!(drawing.kind, Kind::Unknown(_)) || meets(paint.bounds(drawing), area)).collect()
        });
        self.remember(None);
        self.state = State { picture, area, backdrop, list: inside, next_step: self.state.next_step };
        self.deselect();
    }

    // Pictures and files

    /// Draws the finished picture into one that is as large as the canvas, only inside of `clip`.
    pub fn render(&self, to: &mut Image, clip: Rect, view: &View, fonts: &mut dyn Fonts) {
        self.with(view, fonts, |paint, canvas| paint.all(&mut Surface::new(to, clip), canvas, None));
    }

    /// The finished picture of a part of the canvas.
    pub fn rendered(&self, part: Rect, view: &View, fonts: &mut dyn Fonts) -> Option<Image> {
        let part = part.intersect(self.whole());
        if part.is_empty() {
            return None;
        }
        let mut image = Image { pixels: vec![0; part.w as usize * part.h as usize], width: part.w, height: part.h };
        self.with(view, fonts, |paint, canvas| paint.all(&mut Surface::part(&mut image, (part.x, part.y), part), canvas, None));
        Some(image)
    }

    /// The drawings on the real picture, when a large one is shown smaller. `placement` is where the picture shown now
    /// begins on that one, for one without its background.
    pub fn rendered_on(&self, picture: Arc<Image>, placement: Point, view: &View, fonts: &mut dyn Fonts) -> Image {
        let area = Rect::new(0, 0, picture.width, picture.height);
        // Not the background around it: a spotlight only makes the picture dark.
        let light = if placement == Point::default() { self.picture_area_on(&picture) } else { area };
        let (mut on, large) = self.on_real(picture, placement, view, fonts);
        on.state.area = light.intersect(area);
        let mut image = Image { pixels: vec![0; area.w as usize * area.h as usize], width: area.w, height: area.h };
        on.render(&mut image, area, &large, fonts);
        image
    }

    /// The same drawings on the real picture, and how to look at them there.
    fn on_real(&self, picture: Arc<Image>, placement: Point, view: &View, fonts: &mut dyn Fonts) -> (Self, View) {
        let (scale, from) = (view.picture_scale, self.state.area);
        let map = |p: P| ((p.0 - from.x as f32) * scale - placement.x as f32, (p.1 - from.y as f32) * scale - placement.y as f32);
        let mut look = view.look;
        look.scale *= scale;
        let mut on = Self::new(picture, 0);
        on.state.list = self.taken_along(&self.state.list, &map, scale, view, fonts);
        (on, View { look, picture_scale: 1.0, ..*view })
    }

    /// A part of the screen with its drawings, or None when nothing was drawn there.
    pub fn document_of(&self, part: Rect, view: &View, fonts: &mut dyn Fonts) -> Option<Document> {
        let part = part.intersect(self.whole());
        if part.is_empty() || self.state.list.is_empty() {
            return None;
        }
        self.with(view, fonts, |paint, canvas| {
            let there: Vec<_> = canvas.list.iter().filter(|drawing| meets(paint.bounds(drawing), part)).cloned().collect();
            if there.is_empty() {
                return None;
            }
            let moved: Vec<Arc<Drawing>> = there
                .into_iter()
                .map(|drawing| {
                    let mut moved = freeze(paint, canvas, drawing, |source| !holds(part, source)).moved(-part.x, -part.y);
                    // The magnifier also has to know where to look.
                    if let Kind::Magnifier { source, .. } = &mut moved.kind {
                        (source.x, source.y) = (source.x - part.x, source.y - part.y);
                    }
                    Arc::new(moved)
                })
                .collect();
            let (shown, under) = (Rect::new(0, 0, part.w, part.h), Arc::new(cut(canvas.picture, part)));
            let on = Canvas { picture: &under, area: shown, list: &moved };
            let (picture, list) = bake(&under, shown, None, &moved, |drawing, black| left_of(paint, &on, drawing, black, 1.0));
            Some(Document { next_step: self.state.next_step, ..Document::new(picture, list) })
        })
    }

    /// Everything, as it is kept to go on with later. `picture` is the real one if a large one is shown smaller.
    pub fn document(&self, picture: Option<&Image>, view: &View, fonts: &mut dyn Fonts) -> Document {
        let area = self.state.area;
        let scale = picture.map(|_| view.picture_scale).filter(|scale| *scale != 1.0);
        self.with(view, fonts, |paint, canvas| {
            let own;
            let picture = match picture {
                Some(picture) => picture,
                None => {
                    own = cut(canvas.picture, area);
                    &own
                }
            };
            let (baked, list) = bake(picture, area, scale, canvas.list, |drawing, black| left_of(paint, canvas, drawing, black, scale.unwrap_or(1.0)));
            // The picture below the background must not show it either.
            let backdrop = self.state.backdrop.as_ref().map(|backdrop| {
                let (image, _) = bake(&backdrop.picture.image, canvas.area, scale, canvas.list, |_, _| None);
                Backdrop { picture: Arc::new(Picture { image, ..Picture::clone(&backdrop.picture) }), ..backdrop.clone() }
            });
            Document { shown: area, scale, next_step: self.state.next_step, backdrop, ..Document::new(baked, list) }
        })
    }

    /// The picture without its background, with what was blacked out as a part of it, and the other drawings. `real` is
    /// that picture as large as it really is.
    pub fn baked(&self, real: &Image, view: &View, fonts: &mut dyn Fonts) -> (Image, Vec<Arc<Drawing>>) {
        let scale = view.picture_scale;
        self.with(view, fonts, |paint, canvas| bake(real, canvas.area, Some(scale), canvas.list, |drawing, black| left_of(paint, canvas, drawing, black, scale)))
    }

    /// Goes on with a saved one. `canvas` is a smaller version of its picture if that is too large to show, and where on
    /// it that is.
    pub fn open(document: &Document, canvas: Option<(Arc<Image>, Rect)>, seed: i32, view: &View, fonts: &mut dyn Fonts) -> Self {
        let image = &document.picture.image;
        let (picture, to) = canvas.unwrap_or_else(|| (Arc::new(image.clone()), Rect::new(0, 0, image.width, image.height)));
        let from = document.shown;
        // Onto the real picture, and from there onto the canvas.
        let scale = crate::view::shown_scale(image, &picture);
        let (x, y) = document.larger();
        let (x, y) = (x / scale, y / scale);
        let map = |p: P| (to.x as f32 + (p.0 - from.x as f32) * x, to.y as f32 + (p.1 - from.y as f32) * y);
        let mut drawings = Self::new(picture, seed);
        drawings.state.area = to;
        drawings.state.backdrop = document.backdrop.clone();
        drawings.state.next_step = document.next_step.max(1);
        drawings.state.list = drawings.taken_along(&document.drawings, &map, x, view, fonts);
        drawings
    }

    /// What a crop to this part keeps. Magnifiers that look outside of it become a picture of what they show.
    pub fn within(&self, part: Rect, view: &View, fonts: &mut dyn Fonts) -> Vec<Arc<Drawing>> {
        self.with(view, fonts, |paint, canvas| {
            let there: Vec<_> = canvas.list.iter().filter(|drawing| matches!(drawing.kind, Kind::Unknown(_)) || meets(paint.bounds(drawing), part)).cloned().collect();
            there.into_iter().map(|drawing| freeze(paint, canvas, drawing, |source| !holds(part, source))).collect()
        })
    }

    /// Puts other drawings in place of all, as a part of the last change.
    pub fn amend(&mut self, change: impl FnOnce(&mut Vec<Arc<Drawing>>)) {
        change(&mut self.state.list);
    }

    /// Whether something was blacked out in what is here now, or in what undo brings back.
    pub fn has_blackout(&self) -> bool {
        let black = |state: &State| state.list.iter().any(|drawing| matches!(drawing.kind, Kind::Blackout(_)));
        black(&self.state) || self.past.iter().any(black)
    }

    // Over the picture

    /// Draws what is over the picture in a window: the frame and handles of what is selected, the text that is typed,
    /// and the lines something snaps to. `to` is a part of the window that begins at `start`.
    pub fn paint_over(&self, to: &mut Image, start: (i32, i32), sight: Sight, view: &View, fonts: &mut dyn Fonts) {
        let (large, map) = (sight.view(view), |p: P| sight.to_window(p));
        let area = Rect::new(start.0, start.1, to.width, to.height);
        let mut to = Surface::part(to, start, area);
        for layer in self.layers().into_iter().filter(Layer::is_over) {
            let Some(layer) = self.mapped_layer(layer, &map, sight.zoom, view, fonts) else { continue };
            let (whole, middle) = (sight.area(self.whole()), crate::path::whole(map(crate::path::point(self.middle(view)))));
            self.with(&large, fonts, |paint, _| match &layer {
                Layer::Typing(text) => paint.typing(&mut to, text),
                Layer::Chrome(drawing) => paint.chrome(&mut to, drawing),
                Layer::Guides(x, y) => paint.guides(&mut to, middle, whole, (*x, *y)),
                _ => {}
            });
        }
    }

    /// Where `paint_over` draws, and a text that changes with everything it draws there.
    pub fn over(&self, sight: Sight, view: &View, fonts: &mut dyn Fonts) -> Vec<(Rect, String)> {
        let (large, map) = (sight.view(view), |p: P| sight.to_window(p));
        self.layers()
            .into_iter()
            .filter(Layer::is_over)
            .filter_map(|layer| {
                let layer = self.mapped_layer(layer, &map, sight.zoom, view, fonts)?;
                let whole = sight.area(self.whole());
                let area = self.with(&large, fonts, |paint, _| crate::painter::bounds(paint, &layer, whole));
                // The pixels of a picture would make this long, and where it is says enough.
                let what = match &layer {
                    Layer::Chrome(drawing) => format!("{:?} {}", paint_place(drawing), drawing.rotation),
                    other => format!("{other:?}"),
                };
                Some((area, what))
            })
            .collect()
    }

    /// Where the text that is typed is in the window. For the caret, and for what floats next to it.
    pub fn typed(&self, sight: Sight, view: &View, fonts: &mut dyn Fonts) -> Option<Typed> {
        let layer = Layer::Typing(Box::new(self.typing()?.clone()));
        let Some(Layer::Typing(text)) = self.mapped_layer(layer, &|p| sight.to_window(p), sight.zoom, view, fonts) else { return None };
        self.with(&sight.view(view), fonts, |paint, _| {
            let (frame, start, style) = paint.typed(&text);
            Some(Typed { frame, start, style })
        })
    }

    pub(crate) fn mapped(&self, drawing: &Drawing, map: &dyn Fn(P) -> P, scale: f32, view: &View, fonts: &mut dyn Fonts) -> Drawing {
        let bounds = self.bounds(drawing, view, fonts);
        drawing.taken_along(map, scale, bounds).unwrap_or_else(|| drawing.clone())
    }

    /// None when nothing of it is left.
    pub(crate) fn mapped_layer(&self, layer: Layer, map: &dyn Fn(P) -> P, scale: f32, view: &View, fonts: &mut dyn Fonts) -> Option<Layer> {
        let area = |area: Rect| turn_into(area, map);
        Some(match layer {
            Layer::Drawing(drawing) => Layer::Drawing(Arc::new(self.mapped(&drawing, map, scale, view, fonts))),
            Layer::Chrome(drawing) => Layer::Chrome(Arc::new(self.mapped(&drawing, map, scale, view, fonts))),
            Layer::Spotlights(holes) => Layer::Spotlights(holes.into_iter().map(area).collect()),
            Layer::Eraser(rect, color) => Layer::Eraser(area(rect), color),
            Layer::Dashed(rect) => Layer::Dashed(area(rect)),
            Layer::Band(rect, level) => Layer::Band(area(rect), level),
            Layer::Emoji(at, emoji, size) => Layer::Emoji(crate::path::whole(map(crate::path::point(at))), emoji, size * scale),
            Layer::Typing(text) => match self.mapped(&Kind::Text(*text).into(), map, scale, view, fonts).kind {
                Kind::Text(text) => Layer::Typing(Box::new(text)),
                _ => return None,
            },
            Layer::Guides(x, y) => Layer::Guides(x, y),
        })
    }

    // For the painter

    pub(crate) fn skipped(&self) -> Option<usize> {
        if let Action::Change { index, .. } = self.action { Some(index) } else { None }
    }

    /// What is seen over the finished drawings now.
    pub(crate) fn layers(&self) -> Vec<Layer> {
        let mut layers = Vec::new();
        let holes = |without: Option<usize>, new: Rect| {
            let others = self.state.list.iter().enumerate().filter(|(i, _)| Some(*i) != without);
            let mut holes: Vec<Rect> = others.filter_map(|(_, drawing)| if let Kind::Spotlight(area) = drawing.kind { Some(area) } else { None }).collect();
            holes.push(new);
            holes
        };
        match (&self.action, self.at) {
            (Action::Drag { from, .. }, Some((p, _))) if self.tool == Tool::CutOut => {
                layers.extend(self.band(*from, p).map(|(band, level)| Layer::Band(band, level)));
            }
            (Action::Drag { from, color }, Some((p, held))) => match self.dragged(*from, p, held, *color, true) {
                Some(Kind::Spotlight(area)) => {
                    // With others already there the rest is dark anyway, so only show where the new one will be.
                    let first = !self.state.list.iter().any(|drawing| matches!(drawing.kind, Kind::Spotlight(_)));
                    layers.push(if first { Layer::Spotlights(vec![area]) } else { Layer::Dashed(area) });
                }
                Some(Kind::Eraser { rect, color }) => layers.push(Layer::Eraser(rect, color)),
                Some(kind) => layers.push(Layer::Drawing(Arc::new(self.styled(kind)))),
                None => {}
            },
            (Action::Stroke { points, exact }, _) if points.len() >= 2 => {
                let (points, color) = (points.clone(), self.style.color);
                let kind = if self.tool == Tool::CurvedArrow { Kind::CurvedArrow { points, color } } else { Kind::Pen { points, color, exact: *exact } };
                layers.push(Layer::Drawing(Arc::new(self.styled(kind))));
            }
            (Action::Change { index, now, .. }, _) => layers.push(match now.kind {
                Kind::Spotlight(area) => Layer::Spotlights(holes(Some(*index), area)),
                _ => Layer::Drawing(now.clone()),
            }),
            (Action::None, Some((p, _))) if self.typing.is_none() && self.whole().contains(p) => {
                if self.tool == Tool::Magnifier {
                    layers.push(Layer::Drawing(Arc::new(self.magnifier(p).into())));
                }
                if let (Tool::Emoji, Some(emoji)) = (self.tool, &self.style.emoji) {
                    layers.push(Layer::Emoji(emoji_place(p, self.style.emoji_size), emoji.clone(), self.style.emoji_size));
                }
            }
            _ => {}
        }
        if let Some(text) = self.typing() {
            layers.push(Layer::Typing(Box::new(text.clone())));
        }
        if self.guides != (false, false) {
            layers.push(Layer::Guides(self.guides.0, self.guides.1));
        }
        if let Some(selected) = self.selected() {
            layers.push(Layer::Chrome(if let Action::Change { now, .. } = &self.action { now.clone() } else { selected.clone() }));
        }
        layers
    }

    pub(crate) fn paint<T>(&self, view: &View, fonts: &mut dyn Fonts, act: impl FnOnce(&mut Paint, &Canvas) -> T) -> T {
        self.with(view, fonts, act)
    }

    pub(crate) fn guides_at(&self, view: &View) -> Point {
        self.middle(view)
    }
}

/// Enough to tell where a drawing is and what its frame looks like.
fn paint_place(drawing: &Drawing) -> String {
    match &drawing.kind {
        Kind::Image { rect, .. } => format!("{rect:?}"),
        Kind::Pen { points, .. } => format!("{points:?}"),
        other => format!("{other:?} {} {}", drawing.weight, drawing.scale),
    }
}

fn from_number(pixel: u32) -> Color {
    Color::argb((pixel >> 24) as u8, (pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
}

fn emoji_place(p: Point, size: f32) -> Point {
    let half = (size / 2.0) as i32;
    Point { x: p.x - half, y: p.y - half }
}

pub(crate) fn cut(picture: &Image, part: Rect) -> Image {
    let part = part.intersect(Rect::new(0, 0, picture.width, picture.height));
    let row = |y: i32| &picture.pixels[(y * picture.width + part.x) as usize..(y * picture.width + part.right()) as usize];
    Image { pixels: (part.y..part.bottom()).flat_map(|y| row(y).iter().copied()).collect(), width: part.w, height: part.h }
}

/// What is left of a drawing after `black` was put on it: nothing, or a picture of the rest when a part of it is hidden.
/// It would come back otherwise, because the black is a part of the picture below then. `scale` is how large the real
/// picture is.
fn left_of(paint: &mut Paint, canvas: &Canvas, drawing: &Arc<Drawing>, black: &[Rect], scale: f32) -> Option<Arc<Drawing>> {
    let bounds = paint.bounds(drawing);
    if black.iter().any(|area| holds(*area, bounds)) {
        return None;
    }
    // A magnifier shows what is on the canvas, so it does not get sharper.
    let scale = if matches!(drawing.kind, Kind::Magnifier { .. }) { 1.0 } else { scale };
    let whole = Rect::new(0, 0, canvas.picture.width, canvas.picture.height);
    // The real picture can be a part of a pixel wider than this.
    let edge = whole.grow(i32::from(scale != 1.0));
    let area = paint.paint_bounds_in(drawing, whole).intersect(edge);
    // These change what is below them, and that is black then.
    let only_changes = matches!(drawing.kind, Kind::Blur(_) | Kind::Spotlight(_));
    if only_changes || !black.iter().any(|black| meets(*black, area)) {
        return Some(drawing.clone());
    }

    let on = |at: i32| (at as f32 * scale).round_ties_even() as i32;
    let place = Rect::edges(on(area.x), on(area.y), on(area.right()), on(area.bottom()));
    let mut image = Image { pixels: vec![0; place.w as usize * place.h as usize], width: place.w, height: place.h };
    let mut to = Surface::part(&mut image, (place.x, place.y), place);
    if scale == 1.0 {
        paint.one(&mut to, canvas, drawing);
    } else {
        let mut look = paint.view.look;
        look.scale *= scale;
        let large = View { look, picture_scale: 1.0, ..*paint.view };
        let drawing = drawing.taken_along(&|p| (p.0 * scale, p.1 * scale), scale, bounds)?;
        Paint { view: &large, fonts: &mut *paint.fonts, kept: &mut *paint.kept }.one(&mut to, canvas, &drawing);
    }
    // A shadow alone hides nothing, and nobody sees it on black.
    let is_seen = |pixel: u32| pixel >> 24 > 0 && (pixel & 0xFF_FFFF != 0 || pixel >> 24 > 128);
    let mut hides = false;
    for black in black {
        let (start, end) = (|at: i32| (at as f32 * scale + 0.001).floor() as i32, |at: i32| (at as f32 * scale - 0.001).ceil() as i32);
        let black = Rect::edges(start(black.x), start(black.y), end(black.right()), end(black.bottom())).intersect(place);
        for y in black.y..black.bottom() {
            let row = ((y - place.y) * place.w + black.x - place.x) as usize;
            let row = &mut image.pixels[row..row + black.w.max(0) as usize];
            hides |= row.iter().any(|pixel| is_seen(*pixel));
            row.fill(0);
        }
    }
    if !hides {
        return Some(drawing.clone());
    }
    let picture = Arc::new(Picture { image, per_meter: None });
    Some(Arc::new(Kind::Image { rect: area, picture, opacity: 1.0 }.into()))
}

/// Turns a magnifier into a picture of itself when what it shows will not be there any more.
fn freeze(paint: &mut Paint, canvas: &Canvas, drawing: Arc<Drawing>, when: impl Fn(Rect) -> bool) -> Arc<Drawing> {
    match drawing.kind {
        Kind::Magnifier { at, source } if when(source) => {
            let (rect, image) = paint.frozen(canvas, at, source, drawing.scale);
            let picture = Arc::new(Picture { image, per_meter: None });
            Arc::new(Drawing { other: Map::new(), ..Kind::Image { rect, picture, opacity: 1.0 }.into() })
        }
        _ => drawing,
    }
}
