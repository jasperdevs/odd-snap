//! What can be drawn on a capture. Never changed in place, because undo keeps the old ones.

use crate::document::Picture;
use crate::path::{whole, P};
use crate::turn;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Color;
use serde_json::{Map, Value};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub kind: Kind,
    /// Line thickness compared to normal, for drawings made of lines.
    pub weight: f32,
    /// How much larger or smaller than normal it is drawn: the picture was resized, or the drawing was.
    pub scale: f32,
    /// Wobbly, as if drawn with a pen.
    pub hand_drawn: bool,
    /// Which wobble, so it looks the same every time.
    pub seed: i32,
    /// Degrees it is turned clockwise around its own middle. Lines and pen strokes have their points turned instead.
    pub rotation: f32,
    /// What a newer version saved with it.
    pub other: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// `exact` leaves the points as they are, without smoothing.
    Pen { points: Vec<Point>, color: Color, exact: bool },
    Blur(Rect),
    Blackout(Rect),
    /// Everything outside the spotlights is darkened.
    Spotlight(Rect),
    /// Another picture on top.
    Image { rect: Rect, picture: Arc<Picture>, opacity: f32 },
    Arrow { from: Point, to: Point, color: Color },
    CurvedArrow { points: Vec<Point>, color: Color },
    Highlight { rect: Rect, color: Color },
    /// `at` is its middle.
    Step { at: Point, number: i32, color: Color },
    Eraser { rect: Rect, color: Color },
    Text(Text),
    /// `at` is the top left of the glass, and `source` what it shows.
    Magnifier { at: Point, source: Rect },
    Emoji { at: Point, emoji: String, size: f32 },
    Line { from: Point, to: Point, color: Color },
    Ruler { from: Point, to: Point },
    Rectangle { rect: Rect, color: Color, filled: bool },
    Circle { rect: Rect, color: Color, filled: bool },
    /// From a newer version. It is not shown, but still there after saving.
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub at: Point,
    pub text: String,
    /// In points.
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
    pub outline: bool,
    pub shadow: bool,
    pub background: bool,
    pub family: String,
    pub outline_width: f32,
    pub text_box: TextBox,
}

/// How the background of a text is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBox {
    /// In the color of the text, which becomes white.
    Fill,
    Dark,
    Light,
    /// From a newer version.
    Other(i32),
}

impl From<Kind> for Drawing {
    fn from(kind: Kind) -> Self {
        Self { kind, weight: 1.0, scale: 1.0, hand_drawn: false, seed: 0, rotation: 0.0, other: Map::new() }
    }
}

impl Drawing {
    pub fn thickness(&self) -> f32 {
        self.weight * self.scale
    }

    /// The box of those that are placed by one.
    pub fn rect(&self) -> Option<Rect> {
        match self.kind {
            Kind::Blur(rect) | Kind::Blackout(rect) | Kind::Spotlight(rect) => Some(rect),
            Kind::Image { rect, .. } | Kind::Highlight { rect, .. } | Kind::Eraser { rect, .. } => Some(rect),
            Kind::Rectangle { rect, .. } | Kind::Circle { rect, .. } => Some(rect),
            _ => None,
        }
    }

    fn rect_mut(&mut self) -> Option<&mut Rect> {
        match &mut self.kind {
            Kind::Blur(rect) | Kind::Blackout(rect) | Kind::Spotlight(rect) => Some(rect),
            Kind::Image { rect, .. } | Kind::Highlight { rect, .. } | Kind::Eraser { rect, .. } => Some(rect),
            Kind::Rectangle { rect, .. } | Kind::Circle { rect, .. } => Some(rect),
            _ => None,
        }
    }

    /// Everything that is placed by points. The source of a magnifier is not: moving the glass leaves it.
    fn each_point(&mut self, mut place: impl FnMut(Point) -> Point) {
        match &mut self.kind {
            Kind::Arrow { from, to, .. } | Kind::Line { from, to, .. } | Kind::Ruler { from, to } => (*from, *to) = (place(*from), place(*to)),
            Kind::Pen { points, .. } | Kind::CurvedArrow { points, .. } => points.iter_mut().for_each(|p| *p = place(*p)),
            Kind::Step { at, .. } | Kind::Magnifier { at, .. } | Kind::Emoji { at, .. } => *at = place(*at),
            Kind::Text(text) => text.at = place(text.at),
            _ => {}
        }
    }

    /// None for those whose color should not be used for the next drawing, like a highlight.
    pub fn color(&self) -> Option<Color> {
        match self.kind {
            Kind::Arrow { color, .. } | Kind::CurvedArrow { color, .. } | Kind::Line { color, .. } | Kind::Pen { color, .. } => Some(color),
            Kind::Rectangle { color, .. } | Kind::Circle { color, .. } | Kind::Step { color, .. } => Some(color),
            Kind::Text(Text { color, .. }) => Some(color),
            _ => None,
        }
    }

    pub fn with_color(&self, new: Color) -> Self {
        let mut drawing = self.clone();
        match &mut drawing.kind {
            Kind::Arrow { color, .. } | Kind::CurvedArrow { color, .. } | Kind::Line { color, .. } | Kind::Pen { color, .. } => *color = new,
            Kind::Rectangle { color, .. } | Kind::Circle { color, .. } | Kind::Step { color, .. } => *color = new,
            Kind::Text(Text { color, .. }) | Kind::Highlight { color, .. } => *color = new,
            _ => {}
        }
        drawing
    }

    pub fn can_be_hand_drawn(&self) -> bool {
        matches!(self.kind, Kind::Arrow { .. } | Kind::CurvedArrow { .. } | Kind::Line { .. } | Kind::Rectangle { .. } | Kind::Circle { .. })
    }

    pub fn takes_weight(&self) -> bool {
        self.can_be_hand_drawn() || matches!(self.kind, Kind::Pen { .. } | Kind::Step { .. })
    }

    /// Lines and arrows turn by dragging an end. What works on the picture below it stays upright, and so does a step
    /// number.
    pub fn can_turn(&self) -> bool {
        matches!(
            self.kind,
            Kind::Text(_) | Kind::Emoji { .. } | Kind::Image { .. } | Kind::Rectangle { .. } | Kind::Circle { .. } | Kind::Highlight { .. } | Kind::Pen { .. }
        )
    }

    /// Has a handle at each end, not a frame.
    pub fn has_ends(&self) -> bool {
        matches!(self.kind, Kind::Arrow { .. } | Kind::Line { .. } | Kind::Ruler { .. } | Kind::CurvedArrow { .. })
    }

    /// Whether a new one stays ready to adjust. Not those that are usually made several in a row, close together.
    pub fn stays_at_hand(&self) -> bool {
        !matches!(self.kind, Kind::Pen { .. } | Kind::Step { .. } | Kind::Emoji { .. } | Kind::Magnifier { .. } | Kind::Eraser { .. })
    }

    /// Always keeps its shape when a corner is dragged.
    pub(crate) fn keeps_shape(&self) -> bool {
        matches!(self.kind, Kind::Image { .. } | Kind::Emoji { .. } | Kind::Text(_) | Kind::Step { .. } | Kind::Magnifier { .. })
    }

    pub fn moved(&self, dx: i32, dy: i32) -> Self {
        let mut drawing = self.clone();
        drawing.each_point(|p| Point { x: p.x + dx, y: p.y + dy });
        if let Some(rect) = drawing.rect_mut() {
            (rect.x, rect.y) = (rect.x + dx, rect.y + dy);
        }
        drawing
    }

    /// As its box becomes another one.
    pub fn stretched(&self, old: Rect, next: Rect) -> Self {
        let mut drawing = self.clone();
        let (x, y) = (f64::from(next.w) / f64::from(old.w), f64::from(next.h) / f64::from(old.h));
        let grow = x as f32;
        match &mut drawing.kind {
            // These only have ends.
            Kind::Arrow { .. } | Kind::Line { .. } | Kind::Ruler { .. } | Kind::CurvedArrow { .. } => return drawing,
            Kind::Emoji { size, .. } => *size = (*size * grow).max(8.0),
            Kind::Text(text) => text.size = (text.size * grow).clamp(6.0, 400.0),
            Kind::Step { .. } => drawing.scale = (drawing.scale * grow).clamp(0.4, 12.0),
            Kind::Magnifier { .. } => drawing.scale = (drawing.scale * grow).clamp(0.35, 8.0),
            _ => {}
        }
        drawing.each_point(|p| Point {
            x: next.x + (f64::from(p.x - old.x) * x).round_ties_even() as i32,
            y: next.y + (f64::from(p.y - old.y) * y).round_ties_even() as i32,
        });
        if let Some(rect) = drawing.rect_mut() {
            *rect = next;
        }
        drawing
    }

    /// `bounds` is its box before turning. A pen stroke is only points: they are what turns, and its handle starts
    /// upright again next time.
    pub fn turned(&self, bounds: Rect, degrees: f32) -> Self {
        let mut drawing = self.clone();
        if matches!(self.kind, Kind::Pen { .. }) {
            drawing.each_point(|p| whole(turn::turn(crate::path::point(p), turn::middle(bounds), degrees)));
        } else {
            drawing.rotation = degrees;
        }
        drawing
    }

    /// One end somewhere else. The whole of a curve turns and stretches with it. `end` is 0 for the start and 1 for the tip.
    pub fn with_end(&self, end: usize, p: Point, steps: bool) -> Self {
        let mut drawing = self.clone();
        match &mut drawing.kind {
            Kind::Arrow { from, to, .. } | Kind::Line { from, to, .. } | Kind::Ruler { from, to } => {
                if end == 0 {
                    *from = straighten(*to, p, steps);
                } else {
                    *to = straighten(*from, p, steps);
                }
            }
            Kind::CurvedArrow { points, .. } => *points = stretch_curve(points, end, p),
            _ => {}
        }
        drawing
    }

    /// Goes along when the picture below is cropped, cut, turned or resized. None when nothing is left of it.
    ///
    /// `map` says where a point of the old picture ends up. `scale` is how much larger things get: line thickness and
    /// text follow. `bounds` is what it covers, for those that are placed by a single point.
    pub fn taken_along(&self, map: &dyn Fn(P) -> P, scale: f32, bounds: Rect) -> Option<Self> {
        let mut drawing = self.clone();
        // Stays upright, and its middle stays on the same spot.
        let upright = |at: Point| {
            let middle = turn::middle(bounds);
            let to = map(middle);
            whole((to.0 - (middle.0 - at.x as f32) * scale, to.1 - (middle.1 - at.y as f32) * scale))
        };
        match &mut drawing.kind {
            Kind::Emoji { at, size, .. } => (*at, *size) = (upright(*at), (*size * scale).max(1.0)),
            Kind::Text(text) => {
                text.at = upright(text.at);
                text.size = (text.size * scale).max(1.0);
                text.outline_width *= scale;
            }
            Kind::Magnifier { at, source } => {
                *at = upright(*at);
                let middle = map((source.x as f32 + source.w as f32 / 2.0, source.y as f32 + source.h as f32 / 2.0));
                let edge = ((source.w as f32 * scale).round_ties_even() as i32).max(3);
                let start = whole((middle.0 - edge as f32 / 2.0, middle.1 - edge as f32 / 2.0));
                *source = Rect::new(start.x, start.y, edge, edge);
            }
            _ => {
                drawing.scale *= scale;
                drawing.each_point(|p| whole(map(crate::path::point(p))));
            }
        }

        let hides = matches!(self.kind, Kind::Blur(_) | Kind::Blackout(_) | Kind::Eraser { .. });
        if let Some(rect) = drawing.rect_mut() {
            let (a, b) = (map((rect.x as f32, rect.y as f32)), map((rect.right() as f32, rect.bottom() as f32)));
            let (low, high) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
            *rect = if hides {
                // May only get larger by rounding, never smaller.
                let (floor, ceil) = (|v: f32| (v + 0.001).floor() as i32, |v: f32| (v - 0.001).ceil() as i32);
                Rect::edges(floor(low.0), floor(low.1), ceil(high.0), ceil(high.1))
            } else {
                let (low, high) = (whole(low), whole(high));
                Rect::edges(low.x, low.y, high.x, high.y)
            };
            if rect.is_empty() {
                return None;
            }
        }

        if drawing.rotation != 0.0 {
            // Mirrored, it turns the other way.
            let (origin, across, down) = (map((0.0, 0.0)), map((1.0, 0.0)), map((0.0, 1.0)));
            if (across.0 - origin.0) * (down.1 - origin.1) - (across.1 - origin.1) * (down.0 - origin.0) < 0.0 {
                drawing.rotation = -drawing.rotation;
            }
        }
        Some(drawing)
    }
}

/// In steps of 45 degrees, if wanted.
pub fn straighten(from: Point, to: Point, steps: bool) -> Point {
    if !steps {
        return to;
    }
    let (dx, dy) = (f64::from(to.x - from.x), f64::from(to.y - from.y));
    let step = std::f64::consts::FRAC_PI_4;
    let (length, angle) = ((dx * dx + dy * dy).sqrt(), (dy.atan2(dx) / step).round_ties_even() * step);
    Point { x: from.x + (angle.cos() * length).round_ties_even() as i32, y: from.y + (angle.sin() * length).round_ties_even() as i32 }
}

/// Level or upright, if wanted.
pub fn level(from: Point, to: Point, wanted: bool) -> Point {
    if !wanted {
        to
    } else if (to.x - from.x).abs() >= (to.y - from.y).abs() {
        Point { y: from.y, ..to }
    } else {
        Point { x: from.x, ..to }
    }
}

/// The box between two points, as wide as it is high if wanted.
pub fn box_between(from: Point, to: Point, square: bool) -> Rect {
    if !square {
        return Rect::between(from, to);
    }
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let size = dx.abs().max(dy.abs());
    let away = |d: i32| if d < 0 { -size } else { size };
    Rect::between(from, Point { x: from.x + away(dx), y: from.y + away(dy) })
}

fn stretch_curve(points: &[Point], end: usize, p: Point) -> Vec<Point> {
    let [first, .., last] = *points else { return points.to_vec() };
    let (still, old) = if end == 0 { (last, first) } else { (first, last) };
    let (ox, oy) = ((old.x - still.x) as f32, (old.y - still.y) as f32);
    let (nx, ny) = ((p.x - still.x) as f32, (p.y - still.y) as f32);
    let length = ox * ox + oy * oy;
    if length < 1.0 || nx * nx + ny * ny < 25.0 {
        return points.to_vec();
    }
    let (stretch, turn) = ((nx * ox + ny * oy) / length, (ny * ox - nx * oy) / length);
    points
        .iter()
        .map(|point| {
            let (x, y) = ((point.x - still.x) as f32, (point.y - still.y) as f32);
            whole((still.x as f32 + x * stretch - y * turn, still.y as f32 + x * turn + y * stretch))
        })
        .collect()
}

/// Where a point goes when a band is removed: points in it end up on the seam.
pub fn close_gap(p: P, band: Rect, horizontal: bool) -> P {
    let close = |at: f32, start: i32, size: i32| if at <= start as f32 { at } else { (at - size as f32).max(start as f32) };
    if horizontal { (p.0, close(p.1, band.y, band.h)) } else { (close(p.0, band.x, band.w), p.1) }
}
