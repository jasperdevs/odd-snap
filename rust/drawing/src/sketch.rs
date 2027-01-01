//! Arrows, lines, shapes and pen strokes, clean or as a person would draw them. Sizes are those of `SketchRenderer.cs`.

use crate::path::{bezier, curve, distance, ellipse, length, point, round_rect, simplify, smooth, Figure, P};
use crate::random::Random;
use crate::surface::{Mask, Surface};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::Color;

const ARROW: f32 = 6.0;
const SOFT_SHADOW: [(f32, u8); 4] = [(5.0, 14), (3.0, 24), (1.0, 42), (0.0, 58)];
const PASSES: usize = 2;

/// How it looks, for all kinds of lines.
#[derive(Clone, Copy)]
pub struct Line {
    pub color: Color,
    pub thickness: f32,
    pub shadow: bool,
}

const fn black(alpha: u8) -> Color {
    Color::argb(alpha, 0, 0, 0)
}

fn moved(figures: &[Figure], by: (f32, f32)) -> Vec<Figure> {
    figures.iter().map(|f| Figure { points: f.points.iter().map(|p| (p.0 + by.0, p.1 + by.1)).collect(), closed: f.closed }).collect()
}

fn area(rect: Rect) -> (f32, f32, f32, f32) {
    (rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

fn soft_shadow(to: &mut Surface, figures: &[Figure], width: f32) {
    for (away, alpha) in SOFT_SHADOW {
        to.stroke(&moved(figures, (away, away)), width + if away > 0.0 { 1.2 } else { 0.5 }, black(alpha));
    }
}

pub fn line(to: &mut Surface, from: P, end: P, look: Line) {
    if distance(from, end) < 2.0 {
        return;
    }
    let path = [Figure::open(vec![from, end])];
    if look.shadow {
        soft_shadow(to, &path, 3.0 * look.thickness);
    }
    to.stroke(&path, 3.2 * look.thickness, look.color);
}

fn head_size(length: f32, thickness: f32) -> f32 {
    ((12.0 + length / 15.0).clamp(12.0, 28.0) * (0.4 + 0.6 * thickness)).min(length * 0.4)
}

fn turned(p: P, around: P, angle: f32) -> P {
    let (sin, cos) = angle.sin_cos();
    let (dx, dy) = (p.0 - around.0, p.1 - around.1);
    (around.0 + dx * cos - dy * sin, around.1 + dx * sin + dy * cos)
}

fn head(to: &mut Surface, tip: P, way: P, size: f32, color: Color, width: f32) {
    let back = (tip.0 - way.0 * size, tip.1 - way.1 * size);
    let angle = 25f32.to_radians();
    let sides = [-angle, angle].map(|angle| [Figure::open(vec![turned(back, tip, angle), tip])]);
    for side in &sides {
        to.stroke(side, width, color);
    }
    if color.a > 80 && color.a < 255 {
        for side in &sides {
            to.stroke(side, (width * 0.55).max(1.4), Color { a: (f32::from(color.a) * 0.35) as u8, ..color });
        }
    }
}

pub fn arrow(to: &mut Surface, from: P, tip: P, look: Line) {
    let length = distance(from, tip);
    if length < 3.0 {
        return;
    }
    let (width, way) = (ARROW * look.thickness, ((tip.0 - from.0) / length, (tip.1 - from.1) / length));
    // All the way into the head: with a gap in between, the shadow shows through it.
    let inset = (width * 0.5).min(length * 0.2);
    let shaft = [Figure::open(vec![from, (tip.0 - way.0 * inset, tip.1 - way.1 * inset)])];
    let size = head_size(length, look.thickness);
    if look.shadow {
        soft_shadow(to, &shaft, width);
        head(to, (tip.0 + 2.0, tip.1 + 2.0), way, size, black(42), width);
    }
    to.stroke(&shaft, width, look.color);
    head(to, tip, way, size, look.color, width);
}

/// The first point that is at least so far from the end, going back along the line.
fn behind(points: &[P], reach: f32) -> Option<P> {
    let mut walked = 0.0;
    points.windows(2).rev().find_map(|pair| {
        walked += distance(pair[1], pair[0]);
        (walked >= reach).then_some(pair[0])
    })
}

pub fn curved_arrow(to: &mut Surface, points: &[Point], look: Line) {
    let mut points = smooth(&simplify(points, 2.5), 1.2);
    let length = length(&points);
    let [.., before, tip] = points[..] else { return };
    if length < 3.0 {
        return;
    }
    let (width, size) = (ARROW * look.thickness, head_size(length, look.thickness));
    let from = behind(&points, size.max(20.0)).unwrap_or(before);
    let away = distance(from, tip);
    if away < 1.0 {
        return;
    }
    let way = ((tip.0 - from.0) / away, (tip.1 - from.1) / away);
    let inset = (width * 0.5).min(length * 0.2);
    let last = points.len() - 1;
    points[last] = (tip.0 - way.0 * inset, tip.1 - way.1 * inset);
    let shaft = [Figure::open(if points.len() >= 4 { curve(&points, 0.45) } else { points })];
    if look.shadow {
        soft_shadow(to, &shaft, width);
        head(to, (tip.0 + 2.0, tip.1 + 2.0), way, size, black(42), width + 0.5);
    }
    to.stroke(&shaft, width, look.color);
    head(to, tip, way, size, look.color, width + 0.5);
}

/// `middle` is the line that `path::freehand` makes of the points.
pub fn pen(to: &mut Surface, points: &[Point], middle: &[P], exact: bool, look: Line) {
    let width = (ARROW * look.thickness).max(2.0);
    if exact && points.windows(2).all(|pair| pair[0] == pair[1]) {
        if let Some(dot) = points.first().map(|p| point(*p)) {
            to.fill(&[ellipse((dot.0 - width / 2.0, dot.1 - width / 2.0, width, width))], look.color);
        }
        return;
    }
    if middle.len() < 2 {
        return;
    }
    // Also where its shadow is, which lies a little beside it.
    let path = to.near(middle, width / 2.0 + 8.0);
    if look.shadow {
        soft_shadow(to, &path, ARROW * look.thickness);
    }
    to.stroke(&path, width, look.color);
}

pub fn shape(to: &mut Surface, rect: Rect, round: bool, filled: bool, look: Line) {
    if rect.is_empty() {
        return;
    }
    let path = [if round { ellipse(area(rect)) } else { round_rect(area(rect), 3.0) }];
    let width = 3.0 * look.thickness;
    if look.shadow {
        to.stroke(&moved(&path, (2.0, 2.0)), width, black(50));
        to.stroke(&moved(&path, (3.0, 3.0)), width, black(25));
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                if (x, y) != (0.0, 0.0) {
                    to.stroke(&moved(&path, (x, y)), width, black(60));
                }
            }
        }
    }
    if filled {
        to.fill(&path, look.color);
    }
    to.stroke(&path, width, look.color);
}

fn wobble(p: P, random: &mut Random, most: f32) -> P {
    let x = p.0 + random.around(most);
    (x, p.1 + random.around(most))
}

/// One stroke that bends a little and starts and ends a little off.
fn hand_stroke(path: &mut Vec<Figure>, from: P, to: P, random: &mut Random, thickness: f32) {
    let length = distance(from, to);
    // Long lines wobble less for their length, or they look drunk rather than drawn.
    let calm = if length < 200.0 {
        1.0
    } else if length > 500.0 {
        0.4
    } else {
        1.0 - (length - 200.0) / 500.0
    };
    let off = (3.4 * thickness * calm.max(0.6)).min(length / 9.0);
    let bow = (length / 55.0).min(7.0) * thickness;
    let across = if length < 1.0 { (0.0, 0.0) } else { (-(to.1 - from.1) / length, (to.0 - from.0) / length) };
    let bend = random.around(bow);
    let middle = 0.35 + random.part() as f32 * 0.3;
    let along = |t: f32| (from.0 + (to.0 - from.0) * t + across.0 * bend, from.1 + (to.1 - from.1) * t + across.1 * bend);
    let start = wobble(from, random, off * 0.8);
    let a = wobble(along(middle), random, off);
    let b = wobble(along((middle * 1.7).min(0.9)), random, off);
    let end = wobble(to, random, off * 0.8);
    let mut points = vec![start];
    bezier(start, a, b, end, &mut points);
    path.push(Figure::open(points));
}

fn hand_head(path: &mut Vec<Figure>, tip: P, way: P, length: f32, random: &mut Random, thickness: f32) {
    let size = head_size(length, thickness) * 1.15;
    let back = (tip.0 - way.0 * size, tip.1 - way.1 * size);
    for angle in [-0.46, 0.46] {
        for _ in 0..PASSES {
            hand_stroke(path, tip, turned(back, tip, angle), random, thickness * 0.7);
        }
    }
}

fn hand_path(to: &mut Surface, path: &[Figure], width: f32, look: Line) {
    if look.shadow {
        soft_shadow(to, path, width);
    }
    to.stroke(path, width, look.color);
}

pub fn hand_line(to: &mut Surface, from: P, end: P, seed: i32, look: Line) {
    let (mut path, mut random) = (Vec::new(), Random::new(seed));
    for _ in 0..PASSES {
        hand_stroke(&mut path, from, end, &mut random, look.thickness);
    }
    hand_path(to, &path, 2.6 * look.thickness, look);
}

pub fn hand_arrow(to: &mut Surface, from: P, tip: P, seed: i32, look: Line) {
    let length = distance(from, tip);
    if length < 3.0 {
        return;
    }
    let (mut path, mut random) = (Vec::new(), Random::new(seed));
    for _ in 0..PASSES {
        hand_stroke(&mut path, from, tip, &mut random, look.thickness);
    }
    hand_head(&mut path, tip, ((tip.0 - from.0) / length, (tip.1 - from.1) / length), length, &mut random, look.thickness);
    hand_path(to, &path, 4.0 * look.thickness, look);
}

pub fn hand_curved_arrow(to: &mut Surface, points: &[Point], seed: i32, look: Line) {
    let points = smooth(&simplify(points, 2.5), 1.2);
    let length = length(&points);
    let [first, .., tip] = points[..] else { return };
    if length < 3.0 {
        return;
    }
    let (mut path, mut random) = (Vec::new(), Random::new(seed));
    for _ in 0..PASSES {
        // The tip stays where it was put.
        let mut wobbly: Vec<P> = points[..points.len() - 1].iter().map(|p| wobble(*p, &mut random, 2.6 * look.thickness)).collect();
        wobbly.push(tip);
        path.push(Figure::open(if wobbly.len() >= 3 { curve(&wobbly, 0.5) } else { wobbly }));
    }
    let from = behind(&points, head_size(length, look.thickness).max(20.0 * look.thickness)).unwrap_or(first);
    let away = distance(from, tip);
    if away >= 1.0 {
        hand_head(&mut path, tip, ((tip.0 - from.0) / away, (tip.1 - from.1) / away), length, &mut random, look.thickness);
    }
    hand_path(to, &path, 4.0 * look.thickness, look);
}

pub fn hand_shape(to: &mut Surface, rect: Rect, round: bool, filled: bool, seed: i32, look: Line) {
    if rect.is_empty() {
        return;
    }
    let mut random = Random::new(seed);
    if filled {
        hatch(to, rect, round, &mut random, look);
    }
    let mut path = Vec::new();
    if round {
        hand_circle(&mut path, rect, &mut random, look.thickness);
    } else {
        let (left, top, right, bottom) = (rect.x as f32, rect.y as f32, rect.right() as f32, rect.bottom() as f32);
        let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
        for i in 0..PASSES * 4 {
            hand_stroke(&mut path, corners[i % 4], corners[(i + 1) % 4], &mut random, look.thickness);
        }
    }
    hand_path(to, &path, 2.6 * look.thickness, look);
}

fn hand_circle(path: &mut Vec<Figure>, rect: Rect, random: &mut Random, thickness: f32) {
    const COUNT: i32 = 12;
    let (rx, ry) = (rect.w as f32 / 2.0, rect.h as f32 / 2.0);
    let (cx, cy) = (rect.x as f32 + rx, rect.y as f32 + ry);
    let loose = (4.2 * thickness).min(rx.min(ry) * 0.14);
    for _ in 0..PASSES {
        // Each round starts somewhere near the top and goes a little past where it began.
        let start = -std::f64::consts::FRAC_PI_2 + (random.part() - 0.5) * 0.7;
        let past = 0.15 + random.part() * 0.25;
        let wide = rx + random.around(loose);
        let high = ry + random.around(loose);
        let points: Vec<P> = (0..=COUNT)
            .map(|i| {
                let angle = start + (std::f64::consts::TAU + past) * f64::from(i) / f64::from(COUNT);
                wobble((cx + angle.cos() as f32 * wide, cy + angle.sin() as f32 * high), random, loose * 0.6)
            })
            .collect();
        path.push(Figure::open(curve(&points, 0.55)));
    }
}

/// Fills a shape with slanted strokes.
fn hatch(to: &mut Surface, rect: Rect, round: bool, random: &mut Random, look: Line) {
    let (gap, reach) = ((8.0 * look.thickness).max(5.0), rect.h as f32);
    let mut strokes = Vec::new();
    let mut x = rect.x as f32 - reach + gap / 2.0;
    while x < rect.right() as f32 {
        hand_stroke(&mut strokes, (x, rect.bottom() as f32), (x + reach, rect.y as f32), random, look.thickness * 0.6);
        x += gap;
    }
    // The wobble is made for all of it, so it does not depend on what is drawn.
    let mut inside = Mask::new(to.clip());
    to.cover(&[if round { ellipse(area(rect)) } else { round_rect(area(rect), 0.0) }], &mut inside);
    to.stroke_within(&strokes, 1.7 * look.thickness, look.color, &inside);
}
