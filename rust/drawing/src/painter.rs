//! Keeps the finished drawings as one picture, and draws only what looks different again. What moves is drawn over that.

use crate::drawing::{Drawing, Kind};
use crate::drawings::{Drawings, Layer};
use crate::hit::{glass, TURN_HANDLE_REACH};
use crate::paint::{Canvas, Paint};
use crate::path::{difference, freehand, P};
use crate::surface::Surface;
use crate::view::View;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::text::Fonts;
use std::sync::Arc;

pub struct Painter {
    /// With all finished drawings.
    finished: Image,
    /// What is on the screen, with everything that moves.
    shown: Image,
    before: Option<Painted>,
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
    stroke: Vec<P>,
}

impl Default for Painter {
    fn default() -> Self {
        let empty = Image { pixels: Vec::new(), width: 0, height: 0 };
        Self { finished: empty.clone(), shown: empty, before: None }
    }
}

impl Painter {
    pub fn picture(&self) -> &Image {
        &self.shown
    }

    /// Brings the picture up to date. Returns the part that may look different now.
    pub fn paint(&mut self, drawings: &Drawings, view: &View, fonts: &mut dyn Fonts) -> Rect {
        let layers = drawings.layers();
        let skipped = drawings.skipped();
        drawings.paint(view, fonts, |paint, canvas| {
            let whole = Rect::new(0, 0, canvas.picture.width, canvas.picture.height);
            let stroke = match stroke_in(&layers) {
                Some((points, exact)) if skipped.is_none() => freehand(points, exact),
                _ => Vec::new(),
            };
            let now = Painted {
                picture: canvas.picture.clone(),
                area: canvas.area,
                list: canvas.list.to_vec(),
                skipped,
                view: *view,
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
                    let everything = before.view.middle != now.view.middle || stale == whole;
                    (stale, if everything { whole } else { stale.union(moved_part(paint, before, &now, whole)) }.intersect(whole))
                }
                None => (whole, whole),
            };
            if !stale.is_empty() {
                paint.all(&mut Surface::new(&mut self.finished, stale), canvas, skipped);
            }
            if !dirty.is_empty() {
                for y in dirty.y..dirty.bottom() {
                    let row = (y * whole.w + dirty.x) as usize..(y * whole.w + dirty.right()) as usize;
                    self.shown.pixels[row.clone()].copy_from_slice(&self.finished.pixels[row]);
                }
                let mut to = Surface::new(&mut self.shown, dirty);
                for layer in &now.layers {
                    draw(paint, &mut to, canvas, layer, drawings.guides_at(view));
                }
            }
            self.before = Some(now);
            dirty
        })
    }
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

fn bounds(paint: &mut Paint, layer: &Layer, whole: Rect) -> Rect {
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

/// Where what is over the finished drawings changed.
fn moved_part(paint: &mut Paint, before: &Painted, now: &Painted, whole: Rect) -> Rect {
    let mut part = Rect::EMPTY;
    let gone: Vec<&Layer> = before.layers.iter().filter(|layer| !now.layers.contains(layer)).collect();
    let new: Vec<&Layer> = now.layers.iter().filter(|layer| !before.layers.contains(layer)).collect();
    let same_look = before.view.looks_like(&now.view);
    if !same_look {
        return whole;
    }
    match (&gone[..], &new[..]) {
        // The rest stays as dark as it is.
        ([Layer::Spotlights(old), old_rest @ ..], [Layer::Spotlights(holes), new_rest @ ..]) => {
            let others = |holes: &[Rect]| holes[..holes.len() - 1].to_vec();
            if others(old) != others(holes) {
                return whole;
            }
            for hole in [old, holes].into_iter().filter_map(|holes| holes.last()) {
                part = part.union(hole.grow(2));
            }
            for layer in old_rest.iter().chain(new_rest) {
                part = part.union(bounds(paint, layer, whole));
            }
        }
        // A pen stroke that gets longer is only drawn where it does, so long ones do not get slow.
        ([Layer::Drawing(old)], [Layer::Drawing(drawing)]) if before.stroke.len() >= 2 && now.stroke.len() >= 2 && same_pen(old, drawing) => {
            part = difference(&before.stroke, &now.stroke).grow((3.0 * drawing.thickness()).ceil() as i32 + 8);
        }
        _ => {
            for layer in gone.into_iter().chain(new) {
                part = part.union(bounds(paint, layer, whole));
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
fn changed_part(paint: &mut Paint, before: &Painted, now: &Painted, whole: Rect) -> Rect {
    if !Arc::ptr_eq(&before.picture, &now.picture) || before.area != now.area || !before.view.looks_like(&now.view) {
        return whole;
    }
    let same = |a: &[&Arc<Drawing>], b: &[&Arc<Drawing>]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b));
    if before.skipped == now.skipped && same(&before.list.iter().collect::<Vec<_>>(), &now.list.iter().collect::<Vec<_>>()) {
        return Rect::EMPTY;
    }

    let shown = |painted: &Painted| -> Vec<Arc<Drawing>> { painted.list.iter().enumerate().filter(|(i, _)| Some(*i) != painted.skipped).map(|(_, d)| d.clone()).collect() };
    let (old, new) = (shown(before), shown(now));
    let spotlights = |list: &[Arc<Drawing>]| -> Vec<Rect> { list.iter().filter_map(|d| if let Kind::Spotlight(area) = d.kind { Some(area) } else { None }).collect() };
    let moves_spotlight = |painted: &Painted| painted.skipped.is_some_and(|i| matches!(painted.list[i].kind, Kind::Spotlight(_)));
    if moves_spotlight(before) != moves_spotlight(now) {
        return whole;
    }
    let (old_holes, new_holes) = (spotlights(&old), spotlights(&new));
    if old_holes != new_holes {
        return whole;
    }

    let holds = |list: &[Arc<Drawing>], drawing: &Arc<Drawing>| list.iter().any(|other| Arc::ptr_eq(other, drawing));
    let stayed: Vec<_> = old.iter().filter(|drawing| holds(&new, drawing)).collect();
    // What stayed has to lie in the same order.
    if !same(&stayed, &new.iter().filter(|drawing| holds(&old, drawing)).collect::<Vec<_>>()) {
        return whole;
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

    let mut part = Rect::EMPTY;
    for drawing in changed {
        part = part.union(paint.paint_bounds_in(drawing, whole));
        if let Kind::Magnifier { at, source } = drawing.kind {
            part = part.union(glass(at, source, drawing.scale).grow(4));
        }
    }
    part.intersect(whole)
}

fn highlight(drawing: &Drawing) -> Option<Color> {
    if let Kind::Highlight { color, .. } = drawing.kind { Some(color) } else { None }
}
