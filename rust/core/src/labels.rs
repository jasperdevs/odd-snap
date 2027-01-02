//! What follows the pointer while capturing: the size of the selection, and a lens with large pixels.

use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::text::{Fonts, Style};

const LENS: i32 = 112;
/// The lens shows this many pixels in a row, with the one under the pointer in the middle.
const GRID: i32 = 11;
/// Room for its smooth edge.
const PAD: i32 = 2;
const INFO_GAP: i32 = 8;
const INFO: i32 = 48;

/// Next to the pointer, outside of the selection: right below it when dragging that way, left above it when dragging
/// back. At the edge of the screen it slides along, and only goes to the other side when it would cover the pointer.
/// `beyond` is another label at this pointer, which this one goes behind.
pub fn place(look: &Look, pointer: Point, selection: Rect, (w, h): (i32, i32), area: Rect, margin: i32, beyond: Rect) -> Rect {
    // A tiny selection has no direction yet.
    let (small, gap) = (look.px(24), look.px(12));
    let left = selection.w >= small && pointer.x < selection.x + selection.w / 2;
    let up = if beyond.is_empty() {
        selection.h >= small && pointer.y < selection.y + selection.h / 2
    } else {
        beyond.bottom() <= pointer.y
    };
    let (over, below) = (pointer.y - gap - h, pointer.y + gap);
    let mut y = match (beyond.is_empty(), up) {
        (true, true) => over,
        (true, false) => below,
        (false, true) => beyond.y - gap / 2 - h,
        (false, false) => beyond.bottom() + gap / 2,
    };
    if up && y < area.y + margin {
        y = below;
    } else if !up && y + h > area.bottom() - margin {
        y = over;
    }
    let x = if left { pointer.x - gap - w } else { pointer.x + gap };
    let keep = |v: i32, from: i32, to: i32, size: i32| v.clamp(from + margin, (from + margin).max(to - size - margin));
    Rect::new(keep(x, area.x, area.right(), w), keep(y, area.y, area.bottom(), h), w, h)
}

/// The same above the bar when there is room, for a bar that is above what is being captured.
pub fn place_tip_above(look: &Look, (w, h): (i32, i32), button: Rect, bar: Rect, area: Rect) -> Rect {
    let below = place_tip(look, (w, h), button, bar, area);
    let y = bar.y - look.px(8) - h;
    if y < area.y + look.px(4) { below } else { Rect { y, ..below } }
}

/// A tip under a button, or above it when there is no room.
pub fn place_tip(look: &Look, (w, h): (i32, i32), button: Rect, bar: Rect, area: Rect) -> Rect {
    let (gap, margin) = (look.px(8), look.px(4));
    let below = bar.bottom() + gap;
    let y = if below + h > area.bottom() - margin { bar.y - gap - h } else { below };
    let x = button.x + (button.w - w) / 2;
    Rect::new(x.clamp(area.x + margin, (area.x + margin).max(area.right() - w - margin)), y, w, h)
}

fn tip_style(look: &Look) -> Style {
    Style::plain(12.0 * look.scale)
}

pub fn tip(look: &Look, fonts: &mut dyn Fonts, text: &str) -> (i32, i32) {
    let (w, h) = fonts.measure(text, &tip_style(look));
    (w + look.px(8) * 2, h + look.px(4) * 2)
}

pub fn draw_tip(to: &mut Canvas, look: &Look, fonts: &mut dyn Fonts, text: &str, at: Rect) {
    to.surface(at, CONTROL_RADIUS as f32 * look.scale, look);
    let mask = fonts.draw(text, &tip_style(look));
    to.fill_mask(&mask.cover, Rect::new(at.x + look.px(8), at.y + look.px(4), mask.width, mask.height), look.text);
}

fn size_style(look: &Look) -> Style {
    Style::bold(12.0 * look.scale)
}

pub fn size_text(selection: Rect) -> String {
    format!("{} × {}", selection.w, selection.h)
}

/// How large the label with the size is. `detail` is a second line.
pub fn size_label(look: &Look, fonts: &mut dyn Fonts, selection: Rect, detail: Option<&str>) -> (i32, i32) {
    let (mut w, h) = fonts.measure(&size_text(selection), &size_style(look));
    if let Some(detail) = detail {
        w = w.max(fonts.measure(detail, &size_style(look)).0);
    }
    (w + look.px(8) * 2, (h - 1) * (1 + i32::from(detail.is_some())) + look.px(4) * 2)
}

pub fn draw_size(to: &mut Canvas, look: &Look, fonts: &mut dyn Fonts, selection: Rect, detail: Option<&str>, at: Rect) {
    to.surface(at, CONTROL_RADIUS as f32 * look.scale, look);
    let mut y = at.y + look.px(4);
    let size = size_text(selection);
    for (text, color) in std::iter::once((size.as_str(), look.text)).chain(detail.map(|detail| (detail, look.quiet()))) {
        let text = fonts.draw(text, &size_style(look));
        to.fill_mask(&text.cover, Rect::new(at.x + look.px(8), y, text.width, text.height), color);
        y += text.height - 1;
    }
}

pub fn lens(look: &Look, with_color: bool) -> (i32, i32) {
    let info = if with_color { look.px(INFO_GAP) + look.px(INFO) } else { 0 };
    (look.px(LENS) + PAD * 2, look.px(LENS) + PAD * 2 + info)
}

/// The color as people write it, without the `#`.
pub fn hex(pixel: u32) -> String {
    format!("{:06X}", pixel & 0xFF_FFFF)
}

/// `picture` gives the pixel at a place, or None outside of the picture.
pub fn draw_lens(
    to: &mut Canvas, look: &Look, fonts: &mut dyn Fonts, at: Rect, pointer: Point, with_color: bool,
    picture: impl Fn(Point) -> Option<u32>,
) {
    let size = look.px(LENS);
    let lens = Rect::new(at.x + PAD, at.y + PAD, size, size);
    let radius = look.px(SURFACE_RADIUS) as f32;
    to.surface(lens, radius, look);
    let cell = 10;
    let middle = GRID / 2 * cell;
    to.fill_round_with(lens.grow(-2), radius - 2.0, |x, y| {
        let (x, y) = ((x - lens.x) * GRID * cell / size, (y - lens.y) * GRID * cell / size);
        // A white line around the pixel in the middle.
        let around = |v: i32| (middle - 1..=middle + cell).contains(&v);
        let edge = |v: i32| v == middle - 1 || v == middle + cell;
        if around(x) && around(y) && (edge(x) || edge(y)) {
            return Color::rgb(255, 255, 255);
        }
        let from = Point { x: pointer.x - GRID / 2 + x / cell, y: pointer.y - GRID / 2 + y / cell };
        let [b, g, r, _] = picture(from).unwrap_or(0).to_le_bytes();
        // A line between the pixels.
        let more = if x % cell == cell - 1 || y % cell == cell - 1 { 15 } else { 0 };
        Color::rgb(r.saturating_add(more), g.saturating_add(more), b.saturating_add(more))
    });
    let (near, far, line) = (look.px(2), look.px(11), look.px(2));
    let (x, y) = (lens.x + size / 2, lens.y + size / 2);
    for arm in [
        Rect::new(x - far, y - line / 2, far - near, line),
        Rect::new(x + near, y - line / 2, far - near, line),
        Rect::new(x - line / 2, y - far, line, far - near),
        Rect::new(x - line / 2, y + near, line, far - near),
    ] {
        to.fill_round(arm, line as f32 / 2.0, look.accent);
    }
    if !with_color {
        return;
    }
    let pixel = picture(pointer).unwrap_or(0);
    let [b, g, r, _] = pixel.to_le_bytes();
    let info = Rect::new(lens.x, lens.bottom() + look.px(INFO_GAP), size, look.px(INFO));
    to.surface(info, radius, look);
    let lines = [(format!("#{}", hex(pixel)), Style::bold(14.0 * look.scale), 5), (format!("{r}, {g}, {b}"), Style::plain(12.0 * look.scale), 25)];
    for (text, style, y) in lines {
        let text = fonts.draw(&text, &style);
        to.fill_mask(&text.cover, Rect::new(info.x + (info.w - text.width) / 2, info.y + look.px(y), text.width, text.height), look.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_stay_outside_of_the_selection_and_on_the_screen() {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let area = Rect::new(0, 0, 1000, 800);
        let at = |x, y, selection, beyond| place(&look, Point { x, y }, selection, (60, 20), area, 3, beyond);
        assert_eq!(at(500, 400, Rect::new(300, 200, 200, 200), Rect::EMPTY), Rect::new(512, 412, 60, 20));
        assert_eq!(at(300, 200, Rect::new(300, 200, 200, 200), Rect::EMPTY), Rect::new(228, 168, 60, 20));
        // In the corner it goes over the pointer and slides to the left.
        assert_eq!(at(990, 795, Rect::new(300, 200, 690, 595), Rect::EMPTY), Rect::new(937, 763, 60, 20));
        assert_eq!(at(500, 400, Rect::EMPTY, Rect::new(512, 412, 60, 20)), Rect::new(512, 438, 60, 20));
    }
}
