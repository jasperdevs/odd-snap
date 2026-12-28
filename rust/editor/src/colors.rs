//! The color popup: all shades of a color, a bar with all colors, the number of the chosen one, saved colors, and how
//! lines look. As in `RegionOverlayForm.ColorSpectrum.cs` and `DrawingStyle.cs`.

use crate::ink::{body, faded, floats, grown, Ink, Side, P};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_drawing::drawings::WEIGHTS;

pub const FILL: usize = WEIGHTS.len();
pub const HAND_DRAWN: usize = FILL + 1;
pub const SHADOW: usize = FILL + 2;
pub const LINE_BUTTONS: usize = FILL + 3;

/// What a line button does, in English.
pub fn line_name(button: usize) -> &'static str {
    ["Very thin lines", "Thin lines", "Normal lines", "Thick lines", "Fill shapes", "Hand-drawn style", "Outline and shadow on drawings"][button]
}

/// Hue from 0 to 360, the others from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub hue: f32,
    pub strength: f32,
    pub light: f32,
}

impl Shade {
    pub fn color(self) -> Color {
        let hue = self.hue.rem_euclid(360.0);
        let full = self.light * self.strength;
        let between = full * (1.0 - (hue / 60.0 % 2.0 - 1.0).abs());
        let (r, g, b) = match (hue / 60.0) as i32 {
            0 => (full, between, 0.0),
            1 => (between, full, 0.0),
            2 => (0.0, full, between),
            3 => (0.0, between, full),
            4 => (between, 0.0, full),
            _ => (full, 0.0, between),
        };
        let part = |v: f32| ((v + self.light - full) * 255.0).round_ties_even() as u8;
        Color::rgb(part(r), part(g), part(b))
    }

    pub fn of(color: Color) -> Self {
        let (r, g, b) = (f32::from(color.r) / 255.0, f32::from(color.g) / 255.0, f32::from(color.b) / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let apart = most - least;
        let hue = if apart <= 0.0 {
            0.0
        } else if most == r {
            60.0 * ((g - b) / apart % 6.0)
        } else if most == g {
            60.0 * ((b - r) / apart + 2.0)
        } else {
            60.0 * ((r - g) / apart + 4.0)
        };
        Self { hue: if hue < 0.0 { hue + 360.0 } else { hue }, strength: if most <= 0.0 { 0.0 } else { apart / most }, light: most }
    }
}

/// How lines are drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    pub weight: f32,
    pub filled: bool,
    pub hand_drawn: bool,
    pub shadow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Shades,
    Hues,
    Saved(usize),
    /// The plus after the saved colors.
    Save,
    Line(usize),
}

/// Where everything in the popup is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub area: Rect,
    scale: f32,
}

const WIDTH: i32 = 232;
const SHADES: i32 = 152;
/// Between the rows and around everything.
const GAP: i32 = 12;
const ROW: i32 = 24;
const LINE_ROW: i32 = 32;

pub fn size(look: &Look, with_lines: bool) -> (i32, i32) {
    let gap = look.px(GAP);
    let lines = if with_lines { gap + look.px(LINE_ROW) } else { 0 };
    (look.px(WIDTH) + gap * 2, gap * 5 + look.px(SHADES) + look.px(12) + look.px(ROW) * 2 + lines)
}

impl Layout {
    pub fn new(look: &Look, area: Rect) -> Self {
        Self { area, scale: look.scale }
    }

    fn px(&self, size: i32) -> i32 {
        ((size as f32 * self.scale).round() as i32).max(1)
    }

    fn shades(&self) -> Rect {
        let gap = self.px(GAP);
        Rect::new(self.area.x + gap, self.area.y + gap, self.px(WIDTH), self.px(SHADES))
    }

    fn hues(&self) -> Rect {
        let above = self.shades();
        Rect::new(above.x, above.bottom() + self.px(GAP), above.w, self.px(12))
    }

    fn number(&self) -> Rect {
        let above = self.hues();
        Rect::new(above.x, above.bottom() + self.px(GAP), above.w, self.px(ROW))
    }

    /// The plus comes after the last saved color.
    fn saved(&self, index: usize) -> Rect {
        let (above, size) = (self.number(), self.px(ROW));
        Rect::new(above.x + index as i32 * (size + self.px(8)), above.bottom() + self.px(GAP), size, size)
    }

    pub fn line_button(&self, index: usize) -> Rect {
        let (above, gap, count) = (self.saved(0), self.px(4), LINE_BUTTONS as i32);
        let width = (self.px(WIDTH) - gap * (count - 1)) / count;
        Rect::new(above.x + index as i32 * (width + gap), above.bottom() + self.px(GAP), width, self.px(LINE_ROW))
    }

    pub fn part_at(&self, p: Point, saved: usize, with_lines: bool) -> Option<Part> {
        let hues = self.hues();
        if self.shades().grow(4).contains(p) {
            return Some(Part::Shades);
        }
        if Rect::new(hues.x - 4, hues.y - 6, hues.w + 8, hues.h + 12).contains(p) {
            return Some(Part::Hues);
        }
        if let Some(line) = (0..LINE_BUTTONS).find(|i| with_lines && self.line_button(*i).contains(p)) {
            return Some(Part::Line(line));
        }
        let index = (0..=saved).find(|i| self.saved(*i).contains(p))?;
        Some(if index == saved { Part::Save } else { Part::Saved(index) })
    }

    /// The shade when the shades or the hues are dragged to here.
    pub fn dragged(&self, part: Part, p: Point, shade: Shade) -> Shade {
        let along = |at: i32, start: i32, long: i32| ((at - start) as f32 / long as f32).clamp(0.0, 1.0);
        let (shades, hues) = (self.shades(), self.hues());
        match part {
            Part::Shades => Shade { strength: along(p.x, shades.x, shades.w), light: 1.0 - along(p.y, shades.y, shades.h), ..shade },
            Part::Hues => Shade { hue: along(p.x, hues.x, hues.w) * 360.0, ..shade },
            _ => shade,
        }
    }

    pub fn draw(&self, ink: &mut Ink, shade: Shade, chosen: Color, saved: &[Color], lines: Option<Lines>, hovered: Option<Part>) {
        ink.surface(self.area);
        self.draw_shades(ink, shade);
        let row = self.number();
        let preview = Rect::new(row.x, row.y, row.h, row.h);
        ink.control(preview, chosen);
        let number = format!("#{:02X}{:02X}{:02X}", chosen.r, chosen.g, chosen.b);
        let left = preview.right() + self.px(8);
        ink.text(&number, &body(ink.look), Rect::edges(left, row.y, row.right(), row.bottom()), Side::Left, ink.look.text);

        for (i, color) in saved.iter().enumerate() {
            let area = self.saved(i);
            ink.control(area, *color);
            if *color == chosen {
                let reach = 2.5 * self.scale;
                ink.ring(grown(floats(area), reach), CONTROL_RADIUS as f32 * self.scale + reach, 2.0 * self.scale, ink.look.accent);
            }
        }
        let save = self.saved(saved.len());
        ink.control(save, ink.look.hover);
        ink.icon("plus", false, self.px(16), save, ink.look.text);

        for i in 0..LINE_BUTTONS {
            if let Some(lines) = lines {
                self.draw_line_button(ink, i, lines, hovered == Some(Part::Line(i)));
            }
        }
    }

    fn draw_shades(&self, ink: &mut Ink, shade: Shade) {
        let area = self.shades();
        let full = Shade { strength: 1.0, light: 1.0, ..shade }.color();
        ink.to.fill_round_with(area, CONTROL_RADIUS as f32 * self.scale, |x, y| {
            // White on the left, black below.
            let (right, dark) = ((x - area.x) as f32 / area.w as f32, (y - area.y) as f32 / area.h as f32);
            let part = |v: u8| ((255.0 + (f32::from(v) - 255.0) * right) * (1.0 - dark)).round() as u8;
            Color::rgb(part(full.r), part(full.g), part(full.b))
        });
        let at = (area.x as f32 + shade.strength * area.w as f32, area.y as f32 + (1.0 - shade.light) * area.h as f32);
        self.draw_handle(ink, at, shade.color());

        let hues = self.hues();
        ink.to.fill_round_with(hues, hues.h as f32 / 2.0, |x, _| {
            Shade { hue: (x - hues.x) as f32 / hues.w as f32 * 360.0, strength: 1.0, light: 1.0 }.color()
        });
        self.draw_handle(ink, (hues.x as f32 + shade.hue / 360.0 * hues.w as f32, hues.y as f32 + hues.h as f32 / 2.0), full);
    }

    /// A dot of the color it points at, with a white rim that can be seen on every color.
    fn draw_handle(&self, ink: &mut Ink, at: P, color: Color) {
        for (radius, color) in [(9.0, Color::argb(110, 0, 0, 0)), (8.0, Color::rgb(255, 255, 255)), (6.0, color)] {
            ink.dot(at, radius * self.scale, color);
        }
    }

    fn draw_line_button(&self, ink: &mut Ink, index: usize, lines: Lines, is_hovered: bool) {
        let (button, text, scale) = (self.line_button(index), ink.look.text, self.scale);
        let is_on = match index {
            FILL => lines.filled,
            HAND_DRAWN => lines.hand_drawn,
            SHADOW => lines.shadow,
            _ => WEIGHTS[index] == lines.weight,
        };
        ink.button(button, is_on, is_hovered, false);
        let middle = (button.x as f32 + button.w as f32 / 2.0, button.y as f32 + button.h as f32 / 2.0);
        match index {
            FILL => {
                let size = self.px(16) as f32;
                let shape = (middle.0 - size / 2.0, middle.1 - size / 2.0, size, size);
                ink.round(shape, 3.0, if is_on { text } else { faded(text, 70) });
                ink.ring(shape, 3.0, 1.5, text);
            }
            HAND_DRAWN => ink.line(&wave(button, scale), 1.8 * scale, text),
            SHADOW => {
                let (size, shift) = (12.0 * scale, 3.5 * scale);
                let shape = (middle.0 - (size + shift) / 2.0, middle.1 - (size + shift) / 2.0, size, size);
                ink.round((shape.0 + shift, shape.1 + shift, size, size), 3.0, faded(text, if is_on { 150 } else { 60 }));
                ink.round(shape, 3.0, ink.look.surface);
                ink.ring(shape, 3.0, 1.5, text);
            }
            _ => {
                let inset = self.px(8);
                ink.line(&[((button.x + inset) as f32, middle.1), ((button.right() - inset) as f32, middle.1)], 3.5 * scale * WEIGHTS[index], text);
            }
        }
    }
}

/// A line that goes up and down once more than a straight one would.
fn wave(button: Rect, scale: f32) -> Vec<P> {
    let (left, wide, middle) = (button.x as f32, button.w as f32, button.y as f32 + button.h as f32 / 2.0);
    let (inset, swing) = (7.0 * scale, 5.0 * scale);
    let points = [(left + inset, middle + swing / 2.0), (left + wide * 0.38, middle - swing), (left + wide * 0.6, middle + swing), (left + wide - inset, middle - swing / 2.0)];
    // The curve that GDI+ puts through points, with a tension of 0.6.
    let slope = |i: usize| {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(3)]);
        ((b.0 - a.0) * 0.6 / 3.0, (b.1 - a.1) * 0.6 / 3.0)
    };
    let mut line = vec![points[0]];
    for i in 0..3 {
        let (from, to, out, into) = (points[i], points[i + 1], slope(i), slope(i + 1));
        let (a, b) = ((from.0 + out.0, from.1 + out.1), (to.0 - into.0, to.1 - into.1));
        for step in 1..=12 {
            let (t, u) = (step as f32 / 12.0, 1.0 - step as f32 / 12.0);
            let mix = |f: f32, a: f32, b: f32, e: f32| u * u * u * f + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * e;
            line.push((mix(from.0, a.0, b.0, to.0), mix(from.1, a.1, b.1, to.1)));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_is_found_again() {
        for r in (0..=255u8).step_by(15) {
            for g in (0..=255u8).step_by(15) {
                for b in (0..=255u8).step_by(15) {
                    let color = Color::rgb(r, g, b);
                    assert_eq!(Shade::of(color).color(), color);
                }
            }
        }
    }

    #[test]
    fn everything_has_its_place() {
        for scale in [1.0, 1.5] {
            let look = Look::new(true, Color::rgb(76, 194, 255), scale);
            let (w, h) = size(&look, true);
            let layout = Layout::new(&look, Rect::new(10, 20, w, h));
            let middle = |area: Rect| Point { x: area.x + area.w / 2, y: area.y + area.h / 2 };
            assert_eq!(layout.part_at(middle(layout.saved(1)), 2, true), Some(Part::Saved(1)));
            assert_eq!(layout.part_at(middle(layout.saved(2)), 2, true), Some(Part::Save));
            assert_eq!(layout.part_at(middle(layout.saved(3)), 2, true), None);
            assert_eq!(layout.part_at(middle(layout.line_button(6)), 2, true), Some(Part::Line(6)));
            assert_eq!(layout.part_at(middle(layout.line_button(6)), 2, false), None);
            // The same space below as above.
            assert_eq!(layout.line_button(0).bottom() + look.px(GAP), layout.area.bottom());
            assert!(layout.saved(6).right() <= layout.shades().right());
            let corner = Point { x: layout.shades().right() + 50, y: layout.shades().y - 9 };
            let red = Shade { hue: 0.0, strength: 0.2, light: 0.3 };
            assert_eq!(layout.dragged(Part::Shades, corner, red).color(), Color::rgb(255, 0, 0));
        }
    }
}
