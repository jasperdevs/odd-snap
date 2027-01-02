//! Puts drawings on a picture. Sizes and colors are those of `RegionOverlayForm.Paint*.cs` and `Tools.cs`.

use crate::drawing::{Drawing, Kind, Text, TextBox};
use crate::hit::glass;
use crate::path::{ellipse, freehand, point, round_rect, Figure, P};
use crate::sketch::{self, Line};
use crate::surface::{scaled, Mask, Surface};
use crate::turn;
use crate::view::View;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, CONTROL_RADIUS, FRAME_EDGE, FRAME_LINE};
use oddsnap_core::text::{self, Fonts, Style};
use std::collections::HashMap;
use std::sync::Arc;

const SPOTLIGHT_SHADE: Color = Color::argb(150, 0, 0, 0);
const HIGHLIGHT_ALPHA: u8 = 92;
const WHITE: Color = Color::rgb(255, 255, 255);
const PLACEHOLDER: &str = "Type here...";
type Area = (f32, f32, f32, f32);

/// The font, its size, and the text.
#[derive(Clone, PartialEq, Eq, Hash)]
struct TextKey {
    text: String,
    family: Option<String>,
    size: u32,
    bold: bool,
    italic: bool,
}

struct Letters {
    mask: text::Mask,
    /// Where there is something in it.
    ink: Rect,
}

/// What takes long to make and is needed with every move of the mouse.
#[derive(Default)]
pub struct Kept {
    letters: HashMap<TextKey, Arc<Letters>>,
    outlines: HashMap<(TextKey, u32, u8), Arc<text::Mask>>,
    emojis: HashMap<(String, i32), Option<Arc<Image>>>,
    pictures: Vec<(Arc<crate::document::Picture>, Arc<Image>)>,
    redacted: Option<(Arc<Image>, Vec<Rect>, Arc<Image>)>,
    /// Pen strokes, and the line that is made of each.
    lines: Vec<(Vec<Point>, bool, Arc<Vec<P>>)>,
}

impl Kept {
    /// `freehand`, which takes long for a long stroke.
    pub fn line(&mut self, points: &[Point], exact: bool) -> Arc<Vec<P>> {
        if let Some((_, _, line)) = self.lines.iter().find(|(from, as_exact, _)| *as_exact == exact && from == points) {
            return line.clone();
        }
        let line = Arc::new(freehand(points, exact));
        if self.lines.len() >= 12 {
            self.lines.remove(0);
        }
        self.lines.push((points.to_vec(), exact, line.clone()));
        line
    }
}

/// Enough for every text on a picture, but not for every size while one is resized.
const MOST_KEPT: usize = 60;

/// What drawings are painted on, and what is on it.
#[derive(Clone, Copy)]
pub struct Canvas<'a> {
    pub picture: &'a Arc<Image>,
    /// The picture without a background that was added around it. Only that gets dark around spotlights.
    pub area: Rect,
    /// All drawings, also one that is just being changed.
    pub list: &'a [Arc<Drawing>],
}

pub struct Paint<'a> {
    pub view: &'a View,
    pub fonts: &'a mut dyn Fonts,
    pub kept: &'a mut Kept,
}

fn luma(color: Color) -> u32 {
    (u32::from(color.r) * 299 + u32::from(color.g) * 587 + u32::from(color.b) * 114) / 1000
}

fn moved(area: Area, by: f32) -> Area {
    (area.0 + by, area.1 + by, area.2, area.3)
}

fn rounded(area: Area) -> Rect {
    let whole = |v: f32| v.round_ties_even() as i32;
    Rect::new(whole(area.0), whole(area.1), whole(area.2), whole(area.3))
}

fn floats(rect: Rect) -> Area {
    (rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

fn near(v: f32) -> i32 {
    (v + 0.5).floor() as i32
}

fn whole_picture(image: &Image) -> Rect {
    Rect::new(0, 0, image.width, image.height)
}

/// The room that GDI+ leaves before and after text, which boxes around it were made for.
fn side(size: f32) -> f32 {
    size / 6.0
}

impl Paint<'_> {
    fn letters(&mut self, text: &str, style: &Style) -> (TextKey, Arc<Letters>) {
        let key = TextKey { text: text.to_owned(), family: style.family.clone(), size: style.size.to_bits(), bold: style.bold, italic: style.italic };
        if let Some(letters) = self.kept.letters.get(&key) {
            return (key, letters.clone());
        }
        let mask = self.fonts.draw(text, style);
        let inside = |i: &usize| mask.cover[*i] > 0;
        let all = 0..mask.cover.len();
        let ink = match (all.clone().find(inside), all.clone().rfind(inside)) {
            (Some(first), Some(last)) => {
                let width = mask.width as usize;
                let columns = all.filter(inside).map(|i| i % width);
                let (left, right) = columns.fold((width, 0), |(left, right), x| (left.min(x), right.max(x + 1)));
                Rect::edges(left as i32, (first / width) as i32, right as i32, (last / width) as i32 + 1)
            }
            _ => Rect::EMPTY,
        };
        let letters = Arc::new(Letters { mask, ink });
        if self.kept.letters.len() >= MOST_KEPT {
            self.kept.letters.clear();
        }
        self.kept.letters.insert(key.clone(), letters.clone());
        (key, letters)
    }

    fn text_style(&self, text: &Text) -> Style {
        Style { family: (!text.family.is_empty()).then(|| text.family.clone()), size: self.view.font(text.size), bold: text.bold, italic: text.italic }
    }

    /// The box around a text, also the one that is drawn as its background.
    fn text_box(&mut self, text: &Text) -> Area {
        let style = self.text_style(text);
        let shown = if text.text.is_empty() { PLACEHOLDER } else { &text.text };
        let (_, letters) = self.letters(shown, &style);
        let (ink, start) = (letters.ink, side(style.size));
        let (x, y, w, h) = if ink.is_empty() {
            (0.0, 0.0, letters.mask.width.max(1) as f32, letters.mask.height.max(1) as f32)
        } else {
            let x = start + ink.x as f32;
            (x, ink.y as f32, (ink.w as f32).max(start + letters.mask.width as f32 - x), ink.h as f32)
        };
        let (wide, high) = if text.background { (16.0, 12.0) } else { (8.0, 8.0) };
        (text.at.x as f32 + x - wide / 2.0, text.at.y as f32 + y - high / 2.0, w + wide, h + high)
    }

    pub fn text_bounds(&mut self, text: &Text) -> Rect {
        rounded(self.text_box(text))
    }

    fn step_size(&mut self, drawing: &Drawing, number: i32) -> (f32, Style, f32, f32) {
        let scale = drawing.scale
            * if drawing.weight < 1.0 {
                0.75
            } else if drawing.weight > 1.0 {
                1.6
            } else {
                1.0
            };
        let style = Style::bold(self.view.font(11.0 * scale * self.view.ui_scale));
        let (_, letters) = self.letters(&number.to_string(), &style);
        // At least round.
        let height = letters.mask.height as f32 + style.size / 8.0 + 8.0 * scale;
        let width = (letters.mask.width as f32 + 2.0 * side(style.size) + 16.0 * scale).max(height);
        (scale, style, width, height)
    }

    pub fn step_bounds(&mut self, drawing: &Drawing) -> Rect {
        let Kind::Step { at, number, .. } = drawing.kind else { return Rect::EMPTY };
        let (_, _, width, height) = self.step_size(drawing, number);
        rounded((at.x as f32 - width / 2.0, at.y as f32 - height / 2.0, width, height))
    }

    /// The line with its marks, and the largest label on either side of it.
    pub fn ruler_bounds(&self, from: Point, to: Point) -> Rect {
        let line = Rect::between(from, to).grow(self.view.look.px(16));
        let size = (self.view.scaled(300.0), self.view.scaled(48.0));
        [beside(from, to, size, 1.0), beside(to, from, size, 1.0)].into_iter().map(outer).fold(line, Rect::union)
    }

    pub fn ruler_label_bounds(&mut self, from: Point, to: Point, picture: Rect) -> Rect {
        outer(self.ruler_label(from, to, picture).area)
    }

    fn ruler_label(&mut self, from: Point, to: Point, picture: Rect) -> RulerLabel {
        let (length, details) = describe_ruler(from, to, self.view.picture_scale);
        let size = self.view.scaled(12.0);
        let styles = [Style::bold(size), Style::plain(size)];
        let wide = |mask: &text::Mask| mask.width as f32 + 2.0 * side(size);
        let (_, first) = self.letters(&length, &styles[0]);
        let mut width = wide(&first.mask);
        let second_at = width + self.view.scaled(8.0);
        if !details.is_empty() {
            width = second_at + wide(&self.letters(&details, &styles[1]).1.mask);
        }
        let room = self.view.scaled(10.0);
        let all = (width + room * 2.0, first.mask.height as f32 + size / 8.0 + room);
        let inside = |area: Area| area.0 >= picture.x as f32 && area.1 >= picture.y as f32 && area.0 + area.2 <= picture.right() as f32 && area.1 + area.3 <= picture.bottom() as f32;
        let (label, other) = (beside(from, to, all, 1.0), beside(from, to, all, -1.0));
        RulerLabel { area: if inside(label) || !inside(other) { label } else { other }, texts: [length, details], styles, second_at }
    }

    fn redacted(&mut self, canvas: &Canvas) -> Arc<Image> {
        let areas: Vec<Rect> = canvas.list.iter().filter_map(|drawing| if let Kind::Blackout(area) = drawing.kind { Some(area) } else { None }).collect();
        if areas.is_empty() {
            return canvas.picture.clone();
        }
        if let Some((from, old, picture)) = &self.kept.redacted {
            if Arc::ptr_eq(from, canvas.picture) && *old == areas {
                return picture.clone();
            }
        }
        let mut copy = Image::clone(canvas.picture);
        let mut to = Surface::new(&mut copy, whole_picture(canvas.picture));
        for area in &areas {
            to.set(*area, |_, _| Some(0xFF00_0000));
        }
        let copy = Arc::new(copy);
        self.kept.redacted = Some((canvas.picture.clone(), areas, copy.clone()));
        copy
    }

    /// The picture and all finished drawings, without the one at `skipped`, which is shown while it changes.
    pub fn all(&mut self, to: &mut Surface, canvas: &Canvas, skipped: Option<usize>) {
        let picture = canvas.picture;
        to.copy(picture);
        let shown: Vec<&Drawing> = canvas.list.iter().enumerate().filter(|(i, _)| Some(*i) != skipped).map(|(_, drawing)| &**drawing).collect();
        // Under the other drawings, so an arrow that points into a spotlight stays bright. While one is being moved
        // they are all painted with it instead.
        if !skipped.is_some_and(|i| matches!(canvas.list[i].kind, Kind::Spotlight(_))) {
            let holes: Vec<Rect> = shown.iter().filter_map(|drawing| if let Kind::Spotlight(area) = drawing.kind { Some(area) } else { None }).collect();
            self.spotlights(to, &holes, canvas.area);
        }

        let mut blurred: Vec<Rect> = Vec::new();
        let mut highlighted: Vec<Color> = Vec::new();
        for drawing in &shown {
            match drawing.kind {
                Kind::Spotlight(_) | Kind::Unknown(_) => {}
                // Those of one color are drawn together, wherever they are, so they are not darker where they meet.
                Kind::Highlight { color, .. } => {
                    if !highlighted.contains(&color) {
                        highlighted.push(color);
                        let same = |other: &&&Drawing| matches!(other.kind, Kind::Highlight { color: other, .. } if other == color);
                        self.highlights(to, shown.iter().filter(same).copied(), color);
                    }
                }
                _ if !to.reaches(self.paint_bounds_in(drawing, whole_picture(picture))) => {}
                Kind::Blur(area) => {
                    self.blur(to, canvas, area, drawing.scale, &blurred);
                    blurred.push(area);
                }
                _ => self.one(to, canvas, drawing),
            }
        }
    }

    pub fn one(&mut self, to: &mut Surface, canvas: &Canvas, drawing: &Drawing) {
        let turns = drawing.rotation != 0.0 && !matches!(drawing.kind, Kind::Eraser { .. } | Kind::Blackout(_) | Kind::Blur(_));
        if turns {
            let middle = turn::middle(self.unturned(drawing));
            to.turn(middle, drawing.rotation);
        }
        self.upright(to, canvas, drawing);
        to.upright();
    }

    fn upright(&mut self, to: &mut Surface, canvas: &Canvas, drawing: &Drawing) {
        let look = |color: Color| Line { color, thickness: drawing.thickness(), shadow: self.view.shadow };
        let (hand, seed) = (drawing.hand_drawn, drawing.seed);
        match &drawing.kind {
            Kind::Arrow { from, to: tip, color } if hand => sketch::hand_arrow(to, point(*from), point(*tip), seed, look(*color)),
            Kind::Arrow { from, to: tip, color } => sketch::arrow(to, point(*from), point(*tip), look(*color)),
            Kind::Line { from, to: end, color } if hand => sketch::hand_line(to, point(*from), point(*end), seed, look(*color)),
            Kind::Line { from, to: end, color } => sketch::line(to, point(*from), point(*end), look(*color)),
            Kind::CurvedArrow { points, color } if hand => sketch::hand_curved_arrow(to, points, seed, look(*color)),
            Kind::CurvedArrow { points, color } => sketch::curved_arrow(to, points, look(*color)),
            Kind::Pen { points, color, exact } => {
                let line = self.kept.line(points, *exact);
                sketch::pen(to, points, &line, *exact, look(*color));
            }
            Kind::Rectangle { rect, color, filled } if hand => sketch::hand_shape(to, *rect, false, *filled, seed, look(*color)),
            Kind::Rectangle { rect, color, filled } => sketch::shape(to, *rect, false, *filled, look(*color)),
            Kind::Circle { rect, color, filled } if hand => sketch::hand_shape(to, *rect, true, *filled, seed, look(*color)),
            Kind::Circle { rect, color, filled } => sketch::shape(to, *rect, true, *filled, look(*color)),
            Kind::Eraser { rect, color } => to.fill_rect(*rect, *color),
            Kind::Blur(area) => self.blur(to, canvas, *area, drawing.scale, &[]),
            Kind::Blackout(area) => to.set(*area, |_, _| Some(0xFF00_0000)),
            Kind::Highlight { color, .. } => self.highlights(to, [drawing].into_iter(), *color),
            Kind::Ruler { from, to: end } => self.ruler(to, *from, *end, whole_picture(canvas.picture)),
            Kind::Image { rect, picture, opacity } => {
                if !rect.is_empty() {
                    let image = self.sized(picture, rect.w, rect.h);
                    to.picture(&image, *rect, *opacity);
                }
            }
            Kind::Step { at, number, color } => self.step(to, drawing, *at, *number, *color),
            Kind::Text(text) => self.text(to, text),
            Kind::Magnifier { at, source } => self.magnifier(to, canvas, *at, *source, drawing.scale),
            Kind::Emoji { at, emoji, size } => self.emoji(to, *at, emoji, *size, 1.0),
            Kind::Spotlight(_) | Kind::Unknown(_) => {}
        }
    }

    fn sized(&mut self, picture: &Arc<crate::document::Picture>, width: i32, height: i32) -> Arc<Image> {
        let pictures = &mut self.kept.pictures;
        if let Some((_, sized)) = pictures.iter().find(|(from, sized)| Arc::ptr_eq(from, picture) && (sized.width, sized.height) == (width, height)) {
            return sized.clone();
        }
        let sized = Arc::new(scaled(&picture.image, width, height));
        if pictures.len() >= 8 {
            pictures.remove(0);
        }
        pictures.push((picture.clone(), sized.clone()));
        sized
    }

    /// Darkens everything except the given areas.
    pub fn spotlights(&mut self, to: &mut Surface, holes: &[Rect], picture: Rect) {
        let holes: Vec<Rect> = holes.iter().copied().filter(|hole| !hole.is_empty()).collect();
        if holes.is_empty() {
            return;
        }
        let mut bright = Mask::new(picture.intersect(to.clip()));
        for hole in holes {
            to.cover(&[round_rect(floats(hole), 6.0)], &mut bright);
        }
        to.fill_mask(&bright, SPOTLIGHT_SHADE, true);
    }

    fn highlights<'d>(&mut self, to: &mut Surface, drawings: impl Iterator<Item = &'d Drawing>, color: Color) {
        let areas: Vec<(Rect, f32)> = drawings.filter_map(|drawing| drawing.rect().filter(|rect| !rect.is_empty()).map(|rect| (rect, drawing.rotation))).collect();
        let around = areas.iter().fold(Rect::EMPTY, |all, (rect, degrees)| all.union(turn::bounds(*rect, *degrees).grow(1)));
        let mut mask = Mask::new(around.intersect(to.clip()));
        to.sharp(true);
        for (rect, degrees) in areas {
            to.turn(turn::middle(rect), degrees);
            to.cover(&[round_rect(floats(rect), 5.0)], &mut mask);
        }
        to.upright();
        to.sharp(false);
        to.fill_mask(&mask, Color { a: HIGHLIGHT_ALPHA, ..color }, false);
    }

    fn blur(&mut self, to: &mut Surface, canvas: &Canvas, area: Rect, scale: f32, done: &[Rect]) {
        if area.w < 3 || area.h < 3 {
            return;
        }
        let area = area.intersect(whole_picture(canvas.picture));
        if area.is_empty() {
            return;
        }
        // Larger when the picture was shown smaller while blurring, so the same text stays just as hidden.
        let block = (((area.w.min(area.h) as f32 / scale / 12.0).clamp(6.0, 18.0) * scale).ceil() as i32).max(2);
        let (columns, rows) = ((area.w / block).max(1), (area.h / block).max(1));
        let from = self.redacted(canvas);
        let middle = |at: i32, start: i32, size: i32, count: i32| {
            let (at, size, count) = (i64::from(at - start), i64::from(size), i64::from(count));
            let block = (2 * at + 1) * count / (2 * size);
            start + ((2 * block + 1) * size / (2 * count)) as i32
        };
        let columns: Vec<i32> = (area.x..area.right()).map(|x| middle(x, area.x, area.w, columns)).collect();
        let rows: Vec<i32> = (area.y..area.bottom()).map(|y| middle(y, area.y, area.h, rows)).collect();
        // Where two meet, only the first is seen.
        let done: Vec<Rect> = done.iter().copied().filter(|done| !done.intersect(area).is_empty()).collect();
        to.blocks(area, &from, &columns, &rows, |x, y| done.iter().any(|done| done.contains(Point { x, y })), !done.is_empty());
    }

    pub fn text(&mut self, to: &mut Surface, text: &Text) {
        let (mut color, mut outline) = (text.color, text.outline);
        if text.background {
            let area = self.text_box(text);
            let path = [round_rect(area, 8.0)];
            if text.shadow {
                to.fill(&[round_rect(moved(area, 2.0), 8.0)], Color::argb(55, 0, 0, 0));
            }
            match text.text_box {
                TextBox::Dark => to.fill(&path, Color::argb(200, 20, 20, 20)),
                TextBox::Light => to.fill(&path, Color::argb(235, 255, 255, 255)),
                TextBox::Fill | TextBox::Other(_) => to.fill(&path, color),
            }
            if text.text_box == TextBox::Fill {
                if outline {
                    to.stroke(&path, 1.25, Color::argb(60, 0, 0, 0));
                }
                color = WHITE;
            }
            // A box already separates the text from the picture.
            outline = false;
        }
        if text.text.is_empty() {
            return;
        }

        let style = self.text_style(text);
        let (key, letters) = self.letters(&text.text, &style);
        let at = (near(text.at.x as f32 + side(style.size)), text.at.y);
        if text.shadow {
            to.letters(&letters.mask, (at.0 + 2, at.1 + 2), Color::argb(50, 0, 0, 0));
            to.letters(&letters.mask, (at.0 + 3, at.1 + 3), Color::argb(25, 0, 0, 0));
        }
        if outline {
            let around = if luma(color) < 70 { Color::argb(235, 255, 255, 255) } else { Color::argb(220, 0, 0, 0) };
            let width = if text.outline_width.is_nan() { 2.0 } else { text.outline_width.clamp(1.0, 8.0) };
            let key = (key, width.to_bits(), around.a);
            let mask = self.kept.outlines.get(&key).cloned().unwrap_or_else(|| {
                let mask = Arc::new(outline_of(&letters.mask, side(style.size).fract(), width, around.a));
                if self.kept.outlines.len() >= MOST_KEPT {
                    self.kept.outlines.clear();
                }
                self.kept.outlines.insert(key, mask.clone());
                mask
            });
            let room = (mask.width - letters.mask.width) / 2;
            to.letters(&mask, (at.0 - room, at.1 - room), Color { a: 255, ..around });
        }
        to.letters(&letters.mask, at, color);
    }

    fn step(&mut self, to: &mut Surface, drawing: &Drawing, at: Point, number: i32, color: Color) {
        let (scale, style, width, height) = self.step_size(drawing, number);
        let area = (at.x as f32 - width / 2.0, at.y as f32 - height / 2.0, width, height);
        to.fill(&[round_rect((area.0 + scale, area.1 + 2.0 * scale, width, height), height / 2.0)], Color::argb(50, 0, 0, 0));
        let badge = [round_rect(area, height / 2.0)];
        to.fill(&badge, color);
        to.stroke(&badge, 1.0, Color::argb(40, 255, 255, 255));
        let (_, letters) = self.letters(&number.to_string(), &style);
        let (x, y) = (at.x as f32 - letters.mask.width as f32 / 2.0, at.y as f32 - (letters.mask.height as f32 + style.size / 8.0) / 2.0);
        to.letters(&letters.mask, (near(x), near(y)), if luma(color) > 140 { Color::rgb(20, 20, 20) } else { WHITE });
    }

    fn ruler(&mut self, to: &mut Surface, from: Point, end: Point, picture: Rect) {
        let label = self.ruler_label(from, end, picture);
        let (start, stop) = (point(from), point(end));
        let length = crate::path::distance(start, stop);
        // From here on whole numbers lie between pixels, so a line of two pixels is sharp when it is straight.
        to.sharp(true);
        if length >= 1.0 {
            let along = ((stop.0 - start.0) / length, (stop.1 - start.1) / length);
            // Across the line, away from the label.
            let mut across = (-along.1, along.0);
            let away = (label.area.0 + label.area.2 / 2.0 - (start.0 + stop.0) / 2.0, label.area.1 + label.area.3 / 2.0 - (start.1 + stop.1) / 2.0);
            if across.0 * away.0 + across.1 * away.1 > 0.0 {
                across = (-across.0, -across.1);
            }
            let scaled = |size: f32| self.view.scaled(size);
            let (thick, thin) = (scaled(2.0).round_ties_even().max(2.0), scaled(1.0).round_ties_even().max(1.0));
            let mark = |at: f32, near: f32, far: f32| {
                let on = |out: f32| (start.0 + along.0 * at + across.0 * out, start.1 + along.1 * at + across.1 * out);
                (on(near), on(far))
            };

            // A mark every 10 pixels, longer at 50 and at 100, like on a real ruler.
            let step = 10.0 / self.view.picture_scale;
            let every = if step >= scaled(5.0) { 1 } else { 5 };
            // Half a pixel along the line, so that a mark of one pixel is sharp on a straight ruler.
            let half = if thin % 2.0 == 1.0 { 0.5 } else { 0.0 };
            let marks: Vec<(P, P)> = (1..)
                .map(|i| i * every)
                .take_while(|i| (*i as f32) * step < length - step / 2.0)
                .map(|i| {
                    let long = if i % 10 == 0 {
                        11.0
                    } else if i % 5 == 0 {
                        8.0
                    } else {
                        5.0
                    };
                    mark(i as f32 * step + half, 0.0, scaled(long))
                })
                .collect();
            let out = scaled(9.0);
            let line: Vec<Figure> = [(start, stop), mark(0.0, -out, out), mark(length, -out, out)].map(|(a, b)| Figure::open(vec![a, b])).into();

            // White with a dark edge can be seen on every picture.
            let edge = Color::argb(200, 0, 0, 0);
            let flat = |width: f32| marks.iter().map(|(a, b)| flat_line(*a, *b, width)).collect::<Vec<_>>();
            to.fill(&flat(thin + 2.0), edge);
            to.stroke(&line, thick + 2.0, edge);
            to.fill(&flat(thin), WHITE);
            to.stroke(&line, thick, WHITE);
        }

        to.fill(&[round_rect(label.area, self.view.scaled(CONTROL_RADIUS as f32))], self.view.look.surface);
        to.sharp(false);
        let dark = self.view.is_dark();
        let second = if dark { Color::argb(197, 255, 255, 255) } else { Color::argb(158, 0, 0, 0) };
        let room = self.view.scaled(10.0);
        let (x, y) = (label.area.0 + room + side(label.styles[0].size), label.area.1 + room / 2.0);
        for (i, (x, color)) in [(x, self.view.look.text), (x + label.second_at, second)].into_iter().enumerate() {
            if !label.texts[i].is_empty() {
                let (_, letters) = self.letters(&label.texts[i], &label.styles[i]);
                to.letters(&letters.mask, (near(x), near(y)), color);
            }
        }
    }

    fn magnifier(&mut self, to: &mut Surface, canvas: &Canvas, at: Point, source: Rect, scale: f32) {
        let area = glass(at, source, scale);
        if area.is_empty() || source.is_empty() {
            return;
        }
        let dark = self.view.is_dark();
        let back = if dark { Color::argb(200, 56, 56, 56) } else { Color::argb(200, 255, 255, 255) };
        to.fill(&[ellipse(floats(area.grow(2)))], back);

        let circle = [ellipse(floats(area))];
        let mut inside = Mask::new(area.grow(1).intersect(to.clip()));
        to.cover(&circle, &mut inside);
        let from = self.redacted(canvas);
        let zoom = area.w as f32 / source.w as f32;
        let part = |at: i32, start: i32, first: i32| first + ((at - start) as f32 + 0.5).div_euclid(zoom) as i32;
        to.fill_with(&inside, |x, y| {
            let p = Point { x: part(x, area.x, source.x), y: part(y, area.y, source.y) };
            (source.contains(p) && whole_picture(&from).contains(p)).then(|| from.pixels[(p.y * from.width + p.x) as usize])
        });

        let (x, y) = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        let (close, far) = (self.view.scaled(3.0), self.view.scaled(10.0));
        let cross = [((x - far, y), (x - close, y)), ((x + close, y), (x + far, y)), ((x, y - far), (x, y - close)), ((x, y + close), (x, y + far))];
        to.sharp(true);
        to.stroke_within(&cross.map(|(a, b)| Figure::open(vec![a, b])), self.view.scaled(2.0), self.view.look.accent, &inside);
        to.sharp(false);
        to.stroke(&circle, 1.0, if dark { Color::argb(70, 255, 255, 255) } else { Color::argb(70, 0, 0, 0) });
    }

    /// A magnifier as a picture, with some room around it.
    pub fn frozen(&mut self, canvas: &Canvas, at: Point, source: Rect, scale: f32) -> (Rect, Image) {
        let area = glass(at, source, scale).grow(4);
        let mut image = Image { pixels: vec![0; area.w as usize * area.h as usize], width: area.w, height: area.h };
        self.magnifier(&mut Surface::part(&mut image, (area.x, area.y), area), canvas, at, source, scale);
        (area, image)
    }

    pub fn emoji(&mut self, to: &mut Surface, at: Point, emoji: &str, size: f32, opacity: f32) {
        let key = (emoji.to_owned(), size.round().max(1.0) as i32);
        if self.kept.emojis.len() >= MOST_KEPT {
            self.kept.emojis.clear();
        }
        let size = key.1;
        let picture = self.kept.emojis.entry(key).or_insert_with(|| self.fonts.emoji(emoji, size).map(Arc::new));
        if let Some(picture) = picture {
            to.picture(picture, Rect::new(at.x, at.y, picture.width, picture.height), opacity);
        }
    }

    /// The frame and handles of a selected drawing.
    pub fn chrome(&mut self, to: &mut Surface, drawing: &Drawing) {
        let handles = self.handles(drawing);
        let bounds = self.unturned(drawing);
        if !drawing.has_ends() && !bounds.is_empty() {
            let frame = floats(bounds.grow(4));
            let middle = turn::middle(bounds);
            to.turn(middle, drawing.rotation);
            self.frame(to, frame);
            to.upright();
            if let Some(handle) = handles.get(crate::hit::TURN_HANDLE) {
                // A stem, so it is clear what the handle above belongs to.
                let stem = [turn::turn((frame.0 + frame.2 / 2.0, frame.1), middle, drawing.rotation), *handle];
                to.fill(&[flat_line(stem[0], stem[1], 3.5)], FRAME_EDGE);
                to.fill(&[flat_line(stem[0], stem[1], 1.5)], FRAME_LINE);
            }
        }
        for handle in handles {
            self.handle(to, handle);
        }
    }

    fn frame(&mut self, to: &mut Surface, frame: Area) {
        let line = self.view.look.px(2) as f32;
        to.sharp(true);
        to.fill(&ring(frame, line + 2.0), FRAME_EDGE);
        to.fill(&ring(frame, line), FRAME_LINE);
        to.sharp(false);
    }

    fn handle(&mut self, to: &mut Surface, at: P) {
        let size = self.view.look.px(9) as f32;
        let area = (at.0 - size / 2.0, at.1 - size / 2.0, size, size);
        to.fill(&[ellipse((area.0 - 1.0, area.1 - 1.0, size + 2.0, size + 2.0))], FRAME_EDGE);
        to.fill(&[ellipse(area)], FRAME_LINE);
    }

    pub fn text_handles(&mut self, text: &Text) -> [P; 4] {
        let (x, y, w, h) = self.text_box(text);
        [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
    }

    /// A text while it is typed. Where the caret is only the window knows.
    pub fn typing(&mut self, to: &mut Surface, text: &Text) {
        let frame = self.text_bounds(text);
        self.dashed(to, frame);
        self.text(to, text);
        if text.text.is_empty() {
            let style = self.text_style(text);
            let (_, letters) = self.letters(PLACEHOLDER, &style);
            to.letters(&letters.mask, (near(text.at.x as f32 + side(style.size)), text.at.y), self.view.look.muted);
        }
        for handle in self.text_handles(text) {
            self.handle(to, handle);
        }
    }

    /// The frame around a text, where its letters begin, and their font.
    pub fn typed(&mut self, text: &Text) -> (Rect, Point, Style) {
        let style = self.text_style(text);
        (self.text_bounds(text), Point { x: near(text.at.x as f32 + side(style.size)), y: text.at.y }, style)
    }

    pub fn dashed(&mut self, to: &mut Surface, area: Rect) {
        let color = self.view.look.text;
        let mut at = 0;
        let mut dot = |x: i32, y: i32| {
            if at % 4 != 3 {
                to.fill_rect(Rect::new(x, y, 1, 1), color);
            }
            at += 1;
        };
        (area.x..area.right()).for_each(|x| dot(x, area.y));
        (area.y..area.bottom()).for_each(|y| dot(area.right(), y));
        (area.x + 1..=area.right()).rev().for_each(|x| dot(x, area.bottom()));
        (area.y + 1..=area.bottom()).rev().for_each(|y| dot(area.x, y));
    }

    /// What would be cut out.
    pub fn band(&mut self, to: &mut Surface, band: Rect, level: bool) {
        to.fill_rect(band, Color::argb(90, 232, 17, 35));
        let edge = Color::argb(230, 232, 17, 35);
        for at in (0..if level { band.w } else { band.h }).step_by(8) {
            if level {
                let long = 6.min(band.w - at);
                [band.y, band.bottom()].into_iter().for_each(|y| to.fill_rect(Rect::new(band.x + at, y - 1, long, 2), edge));
            } else {
                let long = 6.min(band.h - at);
                [band.x, band.right()].into_iter().for_each(|x| to.fill_rect(Rect::new(x - 1, band.y + at, 2, long), edge));
            }
        }
    }

    /// Lines through the middle, while something snaps to it.
    pub fn guides(&mut self, to: &mut Surface, middle: Point, picture: Rect, shown: (bool, bool)) {
        let (shadow, line) = (Color::argb(28, 0, 0, 0), Color { a: 150, ..self.view.look.text });
        if shown.0 {
            to.fill_rect(Rect::new(middle.x, picture.y, 3, picture.h), shadow);
            (picture.y..picture.bottom()).step_by(10).for_each(|y| to.fill_rect(Rect::new(middle.x, y, 1, 6.min(picture.bottom() - y)), line));
        }
        if shown.1 {
            to.fill_rect(Rect::new(picture.x, middle.y, picture.w, 3), shadow);
            (picture.x..picture.right()).step_by(10).for_each(|x| to.fill_rect(Rect::new(x, middle.y, 6.min(picture.right() - x), 1), line));
        }
    }
}

struct RulerLabel {
    area: Area,
    texts: [String; 2],
    styles: [Style; 2],
    second_at: f32,
}

fn outer(area: Area) -> Rect {
    Rect::edges(area.0.floor() as i32, area.1.floor() as i32, (area.0 + area.2).ceil() as i32, (area.1 + area.3).ceil() as i32)
}

/// A label next to the middle of a line.
fn beside(from: Point, to: Point, size: (f32, f32), way: f32) -> Area {
    let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
    let length = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = if length < 1.0 { (0.0, -1.0) } else { (dy / length, -dx / length) };
    let away = (nx.abs() * size.0 / 2.0 + ny.abs() * size.1 / 2.0 + 12.0) * way;
    ((from.x + to.x) as f32 / 2.0 + nx * away - size.0 / 2.0, (from.y + to.y) as f32 / 2.0 + ny * away - size.1 / 2.0, size.0, size.1)
}

/// The length, and for a slanted line also how wide, how high and how steep it is. Up is positive.
pub fn describe_ruler(from: Point, to: Point, scale: f32) -> (String, String) {
    let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
    let length = format!("{} px", ((dx * dx + dy * dy).sqrt() * scale).round_ties_even());
    if dx == 0.0 || dy == 0.0 {
        return (length, String::new());
    }
    // The same line has the same angle, from whichever end it was drawn.
    let angle = (-dy / dx).atan() * 180.0 / std::f32::consts::PI;
    (length, format!("{} \u{d7} {}   {angle:.1}\u{b0}", (dx.abs() * scale).round(), (dy.abs() * scale).round()))
}

/// A line that ends where it ends, without round caps.
fn flat_line(a: P, b: P, width: f32) -> Figure {
    let length = crate::path::distance(a, b).max(0.001);
    let (x, y) = ((b.1 - a.1) / length * width / 2.0, (a.0 - b.0) / length * width / 2.0);
    Figure::closed(vec![(a.0 + x, a.1 + y), (b.0 + x, b.1 + y), (b.0 - x, b.1 - y), (a.0 - x, a.1 - y)])
}

/// A box drawn with a line of this width, with sharp corners.
fn ring(area: Area, width: f32) -> [Figure; 2] {
    let corners = |by: f32| {
        let (left, top, right, bottom) = (area.0 - by, area.1 - by, area.0 + area.2 + by, area.1 + area.3 + by);
        vec![(left, top), (right, top), (right, bottom), (left, bottom)]
    };
    let mut inner = corners(-width / 2.0);
    // The other way round, which makes a hole.
    inner.reverse();
    [Figure::closed(corners(width / 2.0)), Figure::closed(inner)]
}

/// The text drawn around itself in circles of up to `width`. All of these over each other make one mask.
fn outline_of(letters: &text::Mask, start: f32, width: f32, alpha: u8) -> text::Mask {
    let steps = if width <= 1.5 { 8 } else { 16 };
    let mut times: HashMap<(i32, i32), u16> = HashMap::new();
    let mut radius = width;
    while radius > 0.5 {
        for i in 0..steps {
            let angle = f64::from(i) * std::f64::consts::TAU / f64::from(steps);
            // Letters start on a whole pixel, so what matters is where they land after that.
            let x = near(start + (angle.cos() * f64::from(radius)) as f32) - near(start);
            *times.entry((x, near((angle.sin() * f64::from(radius)) as f32))).or_default() += 1;
        }
        radius -= 1.5;
    }

    let room = width.ceil() as i32 + 1;
    let (w, h) = (letters.width + 2 * room, letters.height + 2 * room);
    // What still shows through is multiplied for each layer. As logarithms that is an addition, which is fast.
    const FINE: f32 = 1000.0;
    let hidden: Vec<u16> = (0..256).map(|cover| (-(1.0 - cover as f32 / 255.0 * f32::from(alpha) / 255.0).ln() * FINE).round() as u16).collect();
    let single: Vec<u16> = letters.cover.iter().map(|cover| hidden[usize::from(*cover)]).collect();
    let mut sum = vec![0u16; w as usize * h as usize];
    for ((x, y), times) in times {
        for (row, from) in single.chunks_exact(letters.width.max(1) as usize).enumerate() {
            let at = (row as i32 + y + room) as usize * w as usize + (x + room) as usize;
            for (sum, from) in sum[at..at + from.len()].iter_mut().zip(from) {
                *sum = sum.saturating_add(from.saturating_mul(times));
            }
        }
    }
    let cover = sum.into_iter().map(|sum| ((1.0 - (-f32::from(sum) / FINE).exp()) * 255.0).round() as u8).collect();
    text::Mask { cover, width: w, height: h }
}
