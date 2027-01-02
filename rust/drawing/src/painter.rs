//! Keeps the finished drawings as one picture, and draws only what looks different again. What moves is drawn over that.

use crate::drawing::{Drawing, Kind};
use crate::drawings::{Drawings, Layer};
use crate::hit::{glass, TURN_HANDLE_REACH};
use crate::paint::{Canvas, Kept, Paint};
use crate::path::{point, P};
use crate::surface::Surface;
use crate::view::View;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::region::Region;
use oddsnap_core::text::Fonts;
use std::collections::HashSet;
use std::sync::Arc;

pub struct Painter {
    /// With all finished drawings.
    finished: Image,
    /// What is on the screen, with everything that moves.
    shown: Image,
    before: Option<Painted>,
    /// Where it looks different since the last time.
    changed: Region,
    /// For a real picture: its drawings, next to the ones on the canvas they were made from.
    mapped: Vec<(Arc<Drawing>, Arc<Drawing>)>,
    mapped_for: Option<(Arc<Image>, f32)>,
    kept: Kept,
}

/// What it looked like last time.
struct Painted {
    picture: Arc<Image>,
    area: Rect,
    list: Vec<Arc<Drawing>>,
    skipped: Option<usize>,
    view: View,
    layers: Vec<Layer>,
    /// The line of a pen stroke that is being drawn.
    stroke: Arc<Vec<P>>,
}

impl Default for Painter {
    fn default() -> Self {
        let empty = Image { pixels: Vec::new(), width: 0, height: 0 };
        Self { finished: empty.clone(), shown: empty, before: None, changed: Region::default(), mapped: Vec::new(), mapped_for: None, kept: Kept::default() }
    }
}

impl Painter {
    pub fn picture(&self) -> &Image {
        &self.shown
    }

    /// The part that `paint` gave last, without what stayed the same in the middle of it.
    pub fn changed(&self) -> &Region {
        &self.changed
    }

    /// Brings the picture up to date. Returns the part that may look different now.
    pub fn paint(&mut self, drawings: &Drawings, view: &View, fonts: &mut dyn Fonts) -> Rect {
        let layers = drawings.layers();
        let skipped = drawings.skipped();
        let guides_at = drawings.guides_at(view);
        drawings.paint(view, fonts, |paint, canvas| self.bring_up_to_date(paint, canvas, layers, skipped, guides_at))
    }

    /// The same on the real picture, when a large one is shown smaller on the canvas. It leaves out what belongs to the
    /// window and not to the picture: `Drawings::paint_over` draws that. The area is one of the real picture.
    pub fn paint_real(&mut self, drawings: &Drawings, real: &Arc<Image>, view: &View, fonts: &mut dyn Fonts) -> Rect {
        let canvas = drawings.picture().clone();
        let mut layers = drawings.layers();
        layers.retain(|layer| !layer.is_over());
        if Arc::ptr_eq(&canvas, real) {
            let skipped = drawings.skipped();
            return drawings.paint(view, fonts, |paint, canvas| self.bring_up_to_date(paint, canvas, layers, skipped, Point::default()));
        }

        let scale = crate::view::shown_scale(real, &canvas);
        let mut look = view.look;
        look.scale *= scale;
        let large = View { look, picture_scale: 1.0, ..*view };
        let map = |p: P| (p.0 * scale, p.1 * scale);
        let list = self.map_all(drawings, real, scale, view, fonts);
        let layers = layers.into_iter().filter_map(|layer| drawings.mapped_layer(layer, &map, scale, view, fonts)).collect();
        // Moved out, because the painter changes itself while it uses this.
        let mut kept = std::mem::take(&mut self.kept);
        let on = Canvas { picture: real, area: drawings.picture_area_on(real), list: &list };
        let dirty = self.bring_up_to_date(&mut Paint { view: &large, fonts, kept: &mut kept }, &on, layers, drawings.skipped(), Point::default());
        self.kept = kept;
        dirty
    }

    /// A drawing that is still the same gets the same one again, so only what changed is painted.
    fn map_all(&mut self, drawings: &Drawings, real: &Arc<Image>, scale: f32, view: &View, fonts: &mut dyn Fonts) -> Vec<Arc<Drawing>> {
        if !self.mapped_for.as_ref().is_some_and(|(picture, by)| Arc::ptr_eq(picture, real) && *by == scale) {
            self.mapped.clear();
            self.mapped_for = Some((real.clone(), scale));
        }
        let old = std::mem::take(&mut self.mapped);
        let map = |p: P| (p.0 * scale, p.1 * scale);
        self.mapped = drawings
            .list()
            .iter()
            .map(|drawing| {
                let known = old.iter().find(|(from, _)| Arc::ptr_eq(from, drawing));
                let mapped = known.map_or_else(|| Arc::new(drawings.mapped(drawing, &map, scale, view, fonts)), |(_, mapped)| mapped.clone());
                (drawing.clone(), mapped)
            })
            .collect();
        self.mapped.iter().map(|(_, mapped)| mapped.clone()).collect()
    }

    fn bring_up_to_date(&mut self, paint: &mut Paint, canvas: &Canvas, layers: Vec<Layer>, skipped: Option<usize>, guides_at: Point) -> Rect {
        let whole = Rect::new(0, 0, canvas.picture.width, canvas.picture.height);
        let stroke = match stroke_in(&layers) {
            Some((points, exact)) if skipped.is_none() => paint.kept.line(points, exact),
            _ => Arc::default(),
        };
        let now = Painted {
            picture: canvas.picture.clone(),
            area: canvas.area,
            list: canvas.list.to_vec(),
            skipped,
            view: *paint.view,
            layers,
            stroke,
        };
        if (self.shown.width, self.shown.height) != (whole.w, whole.h) {
            self.finished = Image { pixels: vec![0; whole.w as usize * whole.h as usize], width: whole.w, height: whole.h };
            self.shown = self.finished.clone();
            self.before = None;
        }

        let (stale, dirty) = match &self.before {
            Some(before) => {
                let stale = changed_part(paint, before, &now, whole);
                let everything = before.view.middle != now.view.middle || stale.bounds() == whole;
                let mut dirty = if everything { Region::from(whole) } else { stale.clone() };
                if !everything {
                    dirty.add_all(&moved_part(paint, before, &now, whole));
                }
                (stale, dirty.within(whole))
            }
            None => (Region::from(whole), Region::from(whole)),
        };
        if !stale.is_empty() {
            paint.all(&mut Surface::within(&mut self.finished, (0, 0), &stale.rows()), canvas, skipped);
        }
        if !dirty.is_empty() {
            let rows = dirty.rows();
            let mut to = Surface::within(&mut self.shown, (0, 0), &rows);
            to.copy(&self.finished);
            for layer in &now.layers {
                draw(paint, &mut to, canvas, layer, guides_at);
            }
        }
        self.before = Some(now);
        self.changed = dirty;
        self.changed.bounds()
    }
}

pub(crate) fn turn_into(area: Rect, map: &dyn Fn(P) -> P) -> Rect {
    let whole = |p: (i32, i32)| crate::path::whole(map((p.0 as f32, p.1 as f32)));
    Rect::between(whole((area.x, area.y)), whole((area.right(), area.bottom())))
}

fn stroke_in(layers: &[Layer]) -> Option<(&[Point], bool)> {
    layers.iter().find_map(|layer| match layer {
        Layer::Drawing(drawing) => match &drawing.kind {
            Kind::Pen { points, exact, .. } => Some((points.as_slice(), *exact)),
            _ => None,
        },
        _ => None,
    })
}

fn draw(paint: &mut Paint, to: &mut Surface, canvas: &Canvas, layer: &Layer, middle: Point) {
    let whole = Rect::new(0, 0, canvas.picture.width, canvas.picture.height);
    match layer {
        Layer::Drawing(drawing) => paint.one(to, canvas, drawing),
        Layer::Spotlights(holes) => paint.spotlights(to, holes, canvas.area),
        Layer::Eraser(area, color) => {
            to.fill_rect(*area, Color { a: 180, ..*color });
            paint.dashed(to, *area);
        }
        Layer::Dashed(area) => paint.dashed(to, *area),
        Layer::Band(band, level) => paint.band(to, *band, *level),
        Layer::Emoji(at, emoji, size) => paint.emoji(to, *at, emoji, *size, 0.6),
        Layer::Typing(text) => paint.typing(to, text),
        Layer::Chrome(drawing) => paint.chrome(to, drawing),
        Layer::Guides(x, y) => paint.guides(to, middle, whole, (*x, *y)),
    }
}

pub(crate) fn bounds(paint: &mut Paint, layer: &Layer, whole: Rect) -> Rect {
    match layer {
        Layer::Drawing(drawing) => paint.paint_bounds_in(drawing, whole),
        Layer::Chrome(drawing) => {
            // Rather too much: the handle above it, and the handles themselves.
            let around = TURN_HANDLE_REACH + paint.view.look.px(22);
            paint.bounds(drawing).grow(around)
        }
        Layer::Spotlights(_) | Layer::Guides(..) => whole,
        Layer::Eraser(area, _) | Layer::Dashed(area) | Layer::Band(area, _) => area.grow(2),
        Layer::Emoji(at, _, size) => Rect::new(at.x, at.y, size.ceil() as i32, size.ceil() as i32).grow((size / 2.0).ceil() as i32 + 2),
        Layer::Typing(text) => {
            let drawing: Drawing = Kind::Text(crate::drawing::Text::clone(text)).into();
            paint.paint_bounds_in(&drawing, whole).grow(paint.view.look.px(9))
        }
    }
}

/// How far from its edge the round corners and the smooth edge of an area reach.
const CORNER: i32 = 9;

/// How far from the line in its middle a shape reaches, with its shadow.
fn reach_of_shape(drawing: &Drawing) -> i32 {
    (1.5 * drawing.thickness()).ceil() as i32 + 6
}

/// Where a layer is, without the empty middle of a shape.
pub(crate) fn places(paint: &mut Paint, layer: &Layer, whole: Rect) -> Region {
    let all = bounds(paint, layer, whole);
    if let Layer::Dashed(area) = layer {
        let mut region = Region::default();
        all.around(area.grow(-2)).into_iter().for_each(|part| region.add(part));
        return region;
    }
    let (Layer::Drawing(drawing) | Layer::Chrome(drawing)) = layer else { return all.into() };
    if drawing.rotation != 0.0 {
        return all.into();
    }
    let (mut region, size) = (Region::default(), drawing.thickness());
    if let Layer::Chrome(_) = layer {
        let handles = paint.handles(drawing);
        let (size, frame) = (paint.view.look.px(9) as f32 / 2.0 + 3.0, paint.unturned(drawing).grow(4));
        if !drawing.has_ends() {
            let line = paint.view.look.px(2) + 4;
            frame.grow(line).around(frame.grow(-line)).into_iter().for_each(|part| region.add(part));
        }
        for handle in &handles {
            region.add_line(*handle, *handle, size);
        }
        if let (false, Some(handle)) = (drawing.has_ends(), handles.get(crate::hit::TURN_HANDLE)) {
            region.add_line(*handle, (handle.0, frame.y as f32), 6.0);
        }
        return region;
    }
    match &drawing.kind {
        Kind::Rectangle { rect, filled: false, .. } if !drawing.hand_drawn => {
            let reach = reach_of_shape(drawing);
            rect.grow(reach).around(rect.grow(-reach)).into_iter().for_each(|part| region.add(part));
        }
        Kind::Circle { rect, filled: false, .. } if !drawing.hand_drawn => {
            // As straight pieces, and how far the round line is from the middle of one.
            const PIECES: i32 = 40;
            let (rx, ry) = (rect.w as f32 / 2.0, rect.h as f32 / 2.0);
            let (reach, middle) = (reach_of_shape(drawing) as f32 + rx.max(ry) * 0.0032, (rect.x as f32 + rx, rect.y as f32 + ry));
            let at = |i: i32| {
                let (sin, cos) = (i as f32 / PIECES as f32 * std::f32::consts::TAU).sin_cos();
                (middle.0 + cos * rx, middle.1 + sin * ry)
            };
            (0..PIECES).for_each(|i| region.add_line(at(i), at(i + 1), reach));
        }
        Kind::Line { from, to, .. } => {
            let wobble = if drawing.hand_drawn { 16.0 * size } else { 0.0 };
            region.add_line(point(*from), point(*to), 2.0 * size + 8.0 + wobble);
        }
        Kind::Arrow { from, to, .. } => {
            let wobble = if drawing.hand_drawn { 16.0 * size } else { 0.0 };
            region.add_line(point(*from), point(*to), 3.0 * size + 8.0 + wobble);
            // The head, which is at most so long.
            region.add_line(point(*to), point(*to), 34.0 * (0.4 + 0.6 * size) + 3.0 * size + 8.0 + wobble);
        }
        Kind::Ruler { from, to } => {
            region.add_line(point(*from), point(*to), paint.view.scaled(11.0) + 6.0);
            region.add(paint.ruler_label_bounds(*from, *to, whole).grow(3));
        }
        _ => return all.into(),
    }
    region.within(all)
}

/// Where a layer looks different from another one that took its place.
fn between(paint: &mut Paint, old: &Layer, new: &Layer, whole: Rect) -> Region {
    let mut region = Region::default();
    if let (Layer::Drawing(a), Layer::Drawing(b)) = (old, new) {
        // What is in both of two areas of one color looks the same.
        let reach = match (&a.kind, &b.kind) {
            _ if a.hand_drawn || b.hand_drawn || a.rotation != 0.0 || b.rotation != 0.0 || a.weight != b.weight || a.scale != b.scale => None,
            (Kind::Rectangle { color, filled: true, .. }, Kind::Rectangle { color: other, filled: true, .. }) if color == other => Some(reach_of_shape(a)),
            (Kind::Highlight { color, .. }, Kind::Highlight { color: other, .. }) if color == other => Some(CORNER),
            (Kind::Blackout(_), Kind::Blackout(_)) => Some(1),
            _ => None,
        };
        if let (Some(reach), Some(a), Some(b)) = (reach, a.rect(), b.rect()) {
            region.add_between(a.grow(reach), b.grow(reach), reach * 2);
            return region;
        }
    }
    region = places(paint, old, whole);
    region.add_all(&places(paint, new, whole));
    region
}

/// Where two lines are different. How much of a pixel a line covers says the closest piece of it alone, so only the
/// pieces matter that one of them has and the other has not. Smoothing looks at the whole stroke, so now and then a new
/// point also moves a part from long before it.
fn difference(before: &[P], after: &[P], reach: f32) -> Region {
    let same = before.iter().zip(after).take_while(|(a, b)| a == b).count().saturating_sub(1);
    let (before, after) = (&before[same..], &after[same..]);
    let sign = |pair: &[P]| [pair[0].0, pair[0].1, pair[1].0, pair[1].1].map(f32::to_bits);
    let [old, new] = [before, after].map(|line| line.windows(2).map(sign).collect::<HashSet<_>>());
    let mut region = Region::default();
    for (line, other) in [(before, &new), (after, &old)] {
        // A few pieces after each other make one rectangle.
        let mut part = Rect::EMPTY;
        for pair in line.windows(2).filter(|pair| !other.contains(&sign(pair))) {
            let (a, b) = (pair[0], pair[1]);
            let edges = [(a.0.min(b.0) - reach).floor(), (a.1.min(b.1) - reach).floor(), (a.0.max(b.0) + reach).ceil(), (a.1.max(b.1) + reach).ceil()].map(|v| v as i32);
            let piece = Rect::edges(edges[0], edges[1], edges[2], edges[3]);
            let both = part.union(piece);
            if both.w.max(both.h) > 48 + 2 * reach as i32 {
                region.add(part);
                part = piece;
            } else {
                part = both;
            }
        }
        region.add(part);
    }
    region
}

/// Where what is over the finished drawings changed.
fn moved_part(paint: &mut Paint, before: &Painted, now: &Painted, whole: Rect) -> Region {
    let mut part = Region::default();
    let gone: Vec<&Layer> = before.layers.iter().filter(|layer| !now.layers.contains(layer)).collect();
    let new: Vec<&Layer> = now.layers.iter().filter(|layer| !before.layers.contains(layer)).collect();
    let same_look = before.view.looks_like(&now.view);
    if !same_look {
        return whole.into();
    }
    match (&gone[..], &new[..]) {
        // The rest stays as dark as it is.
        ([Layer::Spotlights(old), old_rest @ ..], [Layer::Spotlights(holes), new_rest @ ..]) => {
            let others = |holes: &[Rect]| holes[..holes.len() - 1].to_vec();
            // Only the first one makes it dark around it.
            let is_any = |holes: &[Rect]| holes.iter().any(|hole| !hole.is_empty());
            if others(old) != others(holes) || is_any(old) != is_any(holes) {
                return whole.into();
            }
            if let (Some(old), Some(new)) = (old.last(), holes.last()) {
                part.add_between(old.grow(2), new.grow(2), CORNER + 2);
            }
            for layer in old_rest.iter().chain(new_rest) {
                part.add_all(&places(paint, layer, whole));
            }
        }
        // A pen stroke that gets longer is only drawn where it does, so long ones do not get slow.
        ([Layer::Drawing(old)], [Layer::Drawing(drawing)]) if before.stroke.len() >= 2 && now.stroke.len() >= 2 && same_pen(old, drawing) => {
            part = difference(&before.stroke, &now.stroke, 3.0 * drawing.thickness() + 8.0);
        }
        ([old], [new]) => part = between(paint, old, new, whole),
        _ => {
            for layer in gone.into_iter().chain(new) {
                part.add_all(&places(paint, layer, whole));
            }
        }
    }
    part
}

fn same_pen(a: &Drawing, b: &Drawing) -> bool {
    let pen = |drawing: &Drawing| match &drawing.kind {
        // One that stays in place is a dot, which is drawn differently.
        Kind::Pen { points, color, exact } => Some((*color, *exact, *exact && points.windows(2).all(|pair| pair[0] == pair[1]))),
        _ => None,
    };
    pen(a).is_some() && pen(a) == pen(b) && a.thickness() == b.thickness()
}

/// Where finished drawings look different. When that is not certain, everywhere.
fn changed_part(paint: &mut Paint, before: &Painted, now: &Painted, whole: Rect) -> Region {
    if !Arc::ptr_eq(&before.picture, &now.picture) || before.area != now.area || !before.view.looks_like(&now.view) {
        return whole.into();
    }
    let same = |a: &[&Arc<Drawing>], b: &[&Arc<Drawing>]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b));
    if before.skipped == now.skipped && same(&before.list.iter().collect::<Vec<_>>(), &now.list.iter().collect::<Vec<_>>()) {
        return Region::default();
    }

    let shown = |painted: &Painted| -> Vec<Arc<Drawing>> { painted.list.iter().enumerate().filter(|(i, _)| Some(*i) != painted.skipped).map(|(_, d)| d.clone()).collect() };
    let (old, new) = (shown(before), shown(now));
    let spotlights = |list: &[Arc<Drawing>]| -> Vec<Rect> { list.iter().filter_map(|d| if let Kind::Spotlight(area) = d.kind { Some(area) } else { None }).collect() };
    let moves_spotlight = |painted: &Painted| painted.skipped.is_some_and(|i| matches!(painted.list[i].kind, Kind::Spotlight(_)));
    if moves_spotlight(before) != moves_spotlight(now) {
        return whole.into();
    }
    let (old_holes, new_holes) = (spotlights(&old), spotlights(&new));
    if old_holes != new_holes {
        return whole.into();
    }

    let holds = |list: &[Arc<Drawing>], drawing: &Arc<Drawing>| list.iter().any(|other| Arc::ptr_eq(other, drawing));
    let stayed: Vec<_> = old.iter().filter(|drawing| holds(&new, drawing)).collect();
    // What stayed has to lie in the same order.
    if !same(&stayed, &new.iter().filter(|drawing| holds(&old, drawing)).collect::<Vec<_>>()) {
        return whole.into();
    }

    let mut changed: Vec<&Arc<Drawing>> = old.iter().filter(|drawing| !holds(&new, drawing)).chain(new.iter().filter(|drawing| !holds(&old, drawing))).collect();
    // Highlights of one color are drawn together, at the place of the first one in the order.
    fn first(list: &[Arc<Drawing>], wanted: Color) -> Option<&Arc<Drawing>> {
        list.iter().find(|drawing| highlight(drawing) == Some(wanted))
    }
    let mut colors: Vec<Color> = changed.iter().filter_map(|drawing| highlight(drawing)).collect();
    colors.dedup();
    for color in colors {
        let still = matches!((first(&old, color), first(&new, color)), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        if !still {
            changed.extend(old.iter().chain(&new).filter(|drawing| highlight(drawing) == Some(color)));
        }
    }
    // These show the picture with everything blacked out, also what is about to be moved.
    let black = |list: &[Arc<Drawing>]| -> Vec<Rect> { list.iter().filter_map(|d| if let Kind::Blackout(area) = d.kind { Some(area) } else { None }).collect() };
    if black(&before.list) != black(&now.list) {
        changed.extend(new.iter().filter(|drawing| matches!(drawing.kind, Kind::Blur(_) | Kind::Magnifier { .. })));
    }

    let mut part = Region::default();
    for drawing in changed {
        part.add_all(&places(paint, &Layer::Drawing(drawing.clone()), whole));
        if let Kind::Magnifier { at, source } = drawing.kind {
            part.add(glass(at, source, drawing.scale).grow(4));
        }
    }
    part.within(whole)
}

fn highlight(drawing: &Drawing) -> Option<Color> {
    if let Kind::Highlight { color, .. } = drawing.kind { Some(color) } else { None }
}
