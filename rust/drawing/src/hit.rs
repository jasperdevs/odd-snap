//! Where drawings are, and which one is under the pointer.

use crate::drawing::{Drawing, Kind};
use crate::drawings::Tool;
use crate::paint::Paint;
use crate::path::{point, whole, P};
use crate::turn;
use oddsnap_core::geometry::{Point, Rect};
use std::sync::Arc;

const REACH: i32 = 8;
/// Tighter than with the Select tool, so there is still room to draw right next to something.
const TOOL_REACH: i32 = 5;
/// How far above a drawing the handle is that turns it.
pub const TURN_HANDLE_REACH: i32 = 24;
/// Which of the handles turns the drawing. The four before it are the corners.
pub const TURN_HANDLE: usize = 4;

pub fn meets(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

pub fn holds(outer: Rect, inner: Rect) -> bool {
    outer.x <= inner.x && outer.y <= inner.y && outer.right() >= inner.right() && outer.bottom() >= inner.bottom()
}

fn around(points: &[Point], room: i32) -> Rect {
    oddsnap_core::shape::bounds(points).map_or(Rect::EMPTY, |bounds| bounds.grow(room))
}

fn wide(room: Rect, x: i32, y: i32) -> Rect {
    Rect::new(room.x - x, room.y - y, room.w + 2 * x, room.h + 2 * y)
}

impl Paint<'_> {
    /// The box of a drawing before it is turned.
    pub fn unturned(&mut self, drawing: &Drawing) -> Rect {
        let thick = |size: f32| (size * drawing.thickness()) as i32;
        match &drawing.kind {
            Kind::Arrow { from, to, .. } => around(&[*from, *to], 8 + thick(6.0)),
            Kind::CurvedArrow { points, .. } => around(points, 8 + thick(6.0)),
            Kind::Line { from, to, .. } => around(&[*from, *to], 6 + thick(3.0)),
            Kind::Ruler { from, to } => self.ruler_bounds(*from, *to),
            Kind::Pen { points, .. } => around(points, 4),
            Kind::Step { .. } => self.step_bounds(drawing),
            Kind::Emoji { at, size, .. } => Rect::new(at.x, at.y, *size as i32, *size as i32),
            Kind::Magnifier { at, source } => glass(*at, *source, drawing.scale),
            Kind::Text(text) => self.text_bounds(text),
            _ => drawing.rect().unwrap_or(Rect::EMPTY),
        }
    }

    /// What a drawing covers.
    pub fn bounds(&mut self, drawing: &Drawing) -> Rect {
        turn::bounds(self.unturned(drawing), drawing.rotation)
    }

    /// Everything a drawing can paint on, with its shadow, outline and wobble. Rather too much than too little.
    pub fn paint_bounds_in(&mut self, drawing: &Drawing, picture: Rect) -> Rect {
        let mut area = self.unturned(drawing);
        let room = 24 + (16.0 * drawing.thickness()).ceil() as i32;
        let (mut x, mut y) = (room, room);
        match &drawing.kind {
            Kind::Unknown(_) => return Rect::EMPTY,
            // Letters can reach out of their line, like accents on top of each other or a slanted f.
            Kind::Text(text) => (x, y) = (room + text.size.ceil() as i32, room + text.size.ceil() as i32),
            // The picture of an emoji can be larger than its size.
            Kind::Emoji { size, .. } => (x, y) = (room + (size / 2.0).ceil() as i32, room + (size / 2.0).ceil() as i32),
            // A curve swings out past the points it goes through.
            Kind::Pen { .. } | Kind::CurvedArrow { .. } => (x, y) = (room + area.w / 7, room + area.h / 7),
            Kind::Ruler { from, to } => area = area.union(self.ruler_label_bounds(*from, *to, picture)),
            _ => {}
        }
        turn::bounds(wide(area, x, y), drawing.rotation)
    }

    /// Where a drawing can be taken hold of: the ends of a line, the corners of everything else, and a handle above it
    /// to turn it.
    pub fn handles(&mut self, drawing: &Drawing) -> Vec<P> {
        match &drawing.kind {
            Kind::Arrow { from, to, .. } | Kind::Line { from, to, .. } | Kind::Ruler { from, to } => return vec![point(*from), point(*to)],
            Kind::CurvedArrow { points, .. } => {
                if let [first, .., last] = points[..] {
                    return vec![point(first), point(last)];
                }
            }
            Kind::Unknown(_) => return Vec::new(),
            _ => {}
        }
        let bounds = self.unturned(drawing);
        let (frame, middle) = (bounds.grow(4), turn::middle(bounds));
        let (left, top, right, bottom) = (frame.x as f32, frame.y as f32, (frame.right() - 1) as f32, (frame.bottom() - 1) as f32);
        let mut handles = vec![(left, top), (right, top), (left, bottom), (right, bottom)];
        if drawing.can_turn() {
            handles.push((middle.0, top - TURN_HANDLE_REACH as f32));
        }
        handles.into_iter().map(|handle| turn::turn(handle, middle, drawing.rotation)).collect()
    }

    pub fn handle_at(&mut self, drawing: &Drawing, p: Point) -> Option<usize> {
        let size = self.view.look.px(22);
        // The last one first: it is the tip of an arrow, which matters most on a short one.
        self.handles(drawing).into_iter().rposition(|handle| {
            let handle = whole(handle);
            Rect::new(handle.x - size / 2, handle.y - size / 2, size, size).contains(p)
        })
    }

    /// The pointer as a turned drawing sees it, so the rest can go on as if it were upright.
    fn local(&mut self, drawing: &Drawing, p: Point) -> Point {
        if drawing.rotation == 0.0 {
            return p;
        }
        whole(turn::turn(point(p), turn::middle(self.unturned(drawing)), -drawing.rotation))
    }

    pub fn is_on(&mut self, drawing: &Drawing, p: Point) -> bool {
        self.is_on_line(drawing, p, REACH)
    }

    fn is_on_line(&mut self, drawing: &Drawing, p: Point, reach: i32) -> bool {
        let p = self.local(drawing, p);
        let (grab, thickness) = (f64::from(reach), f64::from(drawing.thickness()));
        match &drawing.kind {
            Kind::Arrow { from, to, .. } => is_near(p, &[*from, *to], grab + 3.0 * thickness),
            Kind::Line { from, to, .. } => is_near(p, &[*from, *to], grab + 2.0 * thickness),
            Kind::Ruler { from, to } => is_near(p, &[*from, *to], grab + 4.0),
            Kind::CurvedArrow { points, .. } | Kind::Pen { points, .. } => is_near(p, points, grab + 3.0 * thickness),
            Kind::Rectangle { rect, filled: false, .. } => is_on_edge(*rect, p, reach),
            Kind::Circle { rect, filled, .. } => is_on_circle(*rect, p, reach, *filled),
            _ => self.unturned(drawing).contains(p),
        }
    }

    /// The topmost drawing under the pointer.
    pub fn hit(&mut self, list: &[Arc<Drawing>], p: Point) -> Option<usize> {
        if let Some(found) = (0..list.len()).rev().find(|i| self.is_on(&list[*i], p)) {
            return Some(found);
        }
        // Inside an empty shape also counts, but only when nothing else is there. The smallest is what people mean.
        let mut best = None;
        for (i, drawing) in list.iter().enumerate().rev() {
            if !matches!(drawing.kind, Kind::Rectangle { .. } | Kind::Circle { .. }) {
                continue;
            }
            let bounds = self.unturned(drawing);
            let size = i64::from(bounds.w) * i64::from(bounds.h);
            if best.is_none_or(|(_, smallest)| size < smallest) && bounds.contains(self.local(drawing, p)) {
                best = Some((i, size));
            }
        }
        best.map(|(i, _)| i)
    }

    /// The drawing a tool picks up instead of drawing over it. Only on its line or edge: inside a box, on a photo or on
    /// a highlight is where people draw.
    pub fn hit_for_tool(&mut self, list: &[Arc<Drawing>], p: Point, tool: Tool) -> Option<usize> {
        // Pens cross their own lines all the time.
        if matches!(tool, Tool::Draw | Tool::CutOut) {
            return None;
        }
        // These are often put on the corner or edge of something.
        let stamps = matches!(tool, Tool::Step | Tool::Emoji | Tool::Magnifier | Tool::Text);
        (0..list.len()).rev().find(|i| {
            let drawing = &list[*i];
            match &drawing.kind {
                Kind::Unknown(_) => false,
                Kind::Step { .. } | Kind::Emoji { .. } | Kind::Magnifier { .. } | Kind::Text(_) => self.is_on(drawing, p),
                _ if stamps => false,
                Kind::Pen { .. } => self.is_on_line(drawing, p, TOOL_REACH),
                _ if drawing.has_ends() => self.is_on_line(drawing, p, TOOL_REACH),
                Kind::Circle { rect, .. } => is_on_circle(*rect, self.local(drawing, p), TOOL_REACH, false),
                _ => is_on_edge(self.unturned(drawing), self.local(drawing, p), TOOL_REACH),
            }
        })
    }

    /// Texts can be edited with the Text tool from anywhere in their box.
    pub fn hit_text(&mut self, list: &[Arc<Drawing>], p: Point) -> Option<usize> {
        (0..list.len()).rev().find(|i| matches!(list[*i].kind, Kind::Text(_)) && self.unturned(&list[*i]).contains(p))
    }
}

/// How large and where the glass of a magnifier is.
pub fn glass(at: Point, source: Rect, scale: f32) -> Rect {
    let size = (source.w as f32 * 3.0 * scale).round_ties_even() as i32;
    Rect::new(at.x, at.y, size, size)
}

fn is_on_edge(rect: Rect, p: Point, reach: i32) -> bool {
    let inner = rect.grow(-reach);
    rect.grow(reach).contains(p) && (inner.is_empty() || !inner.contains(p))
}

fn is_on_circle(rect: Rect, p: Point, reach: i32, filled: bool) -> bool {
    let (rx, ry) = ((f64::from(rect.w) / 2.0).max(1.0), (f64::from(rect.h) / 2.0).max(1.0));
    let (x, y) = ((f64::from(p.x - rect.x) - rx) / rx, (f64::from(p.y - rect.y) - ry) / ry);
    let (away, reach) = ((x * x + y * y).sqrt(), f64::from(reach) / rx.min(ry));
    away <= 1.0 + reach && (filled || away >= 1.0 - reach)
}

fn is_near(p: Point, line: &[Point], reach: f64) -> bool {
    let near = |from: Point, to: Point| {
        let (dx, dy) = (f64::from(to.x - from.x), f64::from(to.y - from.y));
        let (px, py) = (f64::from(p.x - from.x), f64::from(p.y - from.y));
        let length = dx * dx + dy * dy;
        let along = if length < 1.0 { 0.0 } else { ((px * dx + py * dy) / length).clamp(0.0, 1.0) };
        let (x, y) = (px - along * dx, py - along * dy);
        x * x + y * y <= reach * reach
    };
    match line {
        [dot] => near(*dot, *dot),
        _ => line.windows(2).any(|pair| near(pair[0], pair[1])),
    }
}
