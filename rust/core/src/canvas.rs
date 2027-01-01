//! Draws on the pixels of a picture: blue, green, red, alpha, from the top row down.

use crate::geometry::{Point, Rect};
use crate::look::{Color, Look};
use crate::region::Rows;

pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: i32,
    /// Nothing outside of it changes.
    clip: Rect,
    /// And nothing outside of these.
    rows: Option<&'a Rows>,
}

/// One color over all pixels of a row. `alpha` goes to 255, and nothing is see-through after it.
pub fn mix_row(row: &mut [u32], color: u32, alpha: u32) {
    if alpha == 255 {
        return row.fill(0xFF00_0000 | color);
    }
    let rest = 255 - alpha;
    // Two channels at once, which have room for it. This is the same as dividing by 255.
    let add = |shift: u32| (color >> shift & 0xFF_00FF) * alpha + 0x7F_007F + 0x1_0001;
    let (even, odd) = (add(0), add(8));
    let part = |under: u32, add: u32| {
        let sum = (under & 0xFF_00FF) * rest + add;
        sum + ((sum - 0x1_0001) >> 8 & 0xFF_00FF)
    };
    for pixel in row {
        *pixel = 0xFF00_0000 | part(*pixel, even) >> 8 & 0xFF_00FF | part(*pixel >> 8, odd) & 0xFF00;
    }
}

fn number(color: Color) -> u32 {
    u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b)
}

fn mix(under: u32, color: Color, cover: u32) -> u32 {
    let alpha = u32::from(color.a) * cover / 255;
    if alpha == 255 {
        return 0xFF00_0000 | u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b);
    }
    let part = |shift: u32, over: u8| ((under >> shift & 255) * (255 - alpha) + u32::from(over) * alpha + 127) / 255;
    0xFF00_0000 | part(16, color.r) << 16 | part(8, color.g) << 8 | part(0, color.b)
}

/// How much of a pixel a box with round corners covers.
fn covered(area: Rect, radius: f32, x: i32, y: i32) -> f32 {
    if !area.contains(Point { x, y }) {
        return 0.0;
    }
    let (hw, hh) = (area.w as f32 / 2.0, area.h as f32 / 2.0);
    let radius = radius.min(hw).min(hh);
    let dx = ((x - area.x) as f32 + 0.5 - hw).abs() - (hw - radius);
    let dy = ((y - area.y) as f32 + 0.5 - hh).abs() - (hh - radius);
    if dx <= 0.0 || dy <= 0.0 { 1.0 } else { (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) }
}

impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], width: i32, height: i32, clip: Rect) -> Self {
        assert_eq!(pixels.len(), width as usize * height as usize);
        Self { pixels, width, clip: clip.intersect(Rect::new(0, 0, width, height)), rows: None }
    }

    /// Changes only what is in `rows`.
    pub fn with_rows(pixels: &'a mut [u32], width: i32, height: i32, rows: &'a Rows) -> Self {
        Self { rows: Some(rows), ..Self::new(pixels, width, height, rows.bounds()) }
    }

    /// Whether anything in an area can change.
    pub fn reaches(&self, area: Rect) -> bool {
        let area = area.intersect(self.clip);
        !area.is_empty() && self.rows.is_none_or(|rows| rows.meets(area))
    }

    /// Gives each row of an area that may change: its first pixel, and all of them.
    fn each_row(&mut self, area: Rect, mut change: impl FnMut(i32, i32, &mut [u32])) {
        let area = area.intersect(self.clip);
        for y in area.y..area.bottom() {
            let start = y as usize * self.width as usize;
            let mut row = |left: i32, right: i32| change(left, y, &mut self.pixels[start + left as usize..start + right as usize]);
            match self.rows {
                None => row(area.x, area.right()),
                Some(rows) => rows.spans(y, area.x, area.right()).for_each(|(left, right)| row(left, right)),
            }
        }
    }

    pub fn copy(&mut self, from: &[u32]) {
        assert_eq!(from.len(), self.pixels.len());
        let width = self.width as usize;
        self.each_row(self.clip, |x, y, row| {
            let count = row.len();
            row.copy_from_slice(&from[y as usize * width + x as usize..][..count]);
        });
    }

    pub fn fill(&mut self, area: Rect, color: Color) {
        self.each_row(area, |_, _, row| mix_row(row, number(color), u32::from(color.a)));
    }

    pub fn fill_round(&mut self, area: Rect, radius: f32, color: Color) {
        let corner = radius.max(0.0).ceil() as i32 + 1;
        if area.w <= corner * 2 || area.h <= corner * 2 {
            return self.fill_round_with(area, radius, |_, _| color);
        }
        // Only the corners are round.
        for y in [area.y, area.bottom() - corner] {
            self.fill_round_part(area, radius, Rect::new(area.x, y, corner, corner), |_, _| color);
            self.fill_round_part(area, radius, Rect::new(area.right() - corner, y, corner, corner), |_, _| color);
            self.fill(Rect::new(area.x + corner, y, area.w - corner * 2, corner), color);
        }
        self.fill(Rect::new(area.x, area.y + corner, area.w, area.h - corner * 2), color);
    }

    /// `color` gives the color of each pixel.
    pub fn fill_round_with(&mut self, area: Rect, radius: f32, color: impl Fn(i32, i32) -> Color) {
        self.fill_round_part(area, radius, area, color);
    }

    fn fill_round_part(&mut self, area: Rect, radius: f32, part: Rect, color: impl Fn(i32, i32) -> Color) {
        let (hw, hh) = (area.w as f32 / 2.0, area.h as f32 / 2.0);
        let radius = radius.min(hw).min(hh);
        self.each_row(part, |left, y, row| {
            let dy = ((y - area.y) as f32 + 0.5 - hh).abs() - (hh - radius);
            for (i, pixel) in row.iter_mut().enumerate() {
                let dx = ((left - area.x) as f32 + i as f32 + 0.5 - hw).abs() - (hw - radius);
                let cover = if dx <= 0.0 || dy <= 0.0 { 1.0 } else { (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) };
                if cover > 0.0 {
                    *pixel = mix(*pixel, color(left + i as i32, y), (cover * 255.0 + 0.5) as u32);
                }
            }
        });
    }

    /// A line just inside of a box with round corners.
    pub fn ring(&mut self, area: Rect, radius: f32, width: i32, color: Color) {
        let inner = area.grow(-width);
        self.each_row(area, |left, y, row| {
            for (x, pixel) in (left..).zip(row) {
                let cover = covered(area, radius, x, y) - covered(inner, (radius - width as f32).max(0.0), x, y);
                if cover > 0.0 {
                    *pixel = mix(*pixel, color, (cover * 255.0 + 0.5) as u32);
                }
            }
        });
    }

    /// The back of a bar, a menu or a label.
    pub fn surface(&mut self, area: Rect, radius: f32, look: &Look) {
        self.fill_round(area, radius, look.surface);
        self.edge(area, radius, look);
    }

    /// The line around a surface that a contrast theme has.
    pub fn edge(&mut self, area: Rect, radius: f32, look: &Look) {
        if look.has_contrast {
            self.ring(area, radius, look.px(1), look.text);
        }
    }

    /// The back of a button that the pointer is on.
    pub fn hover(&mut self, area: Rect, radius: f32, look: &Look) {
        match look.has_contrast {
            true => self.ring(area, radius, look.px(2), look.accent),
            false => self.fill_round(area, radius, look.hover),
        }
    }

    /// Around the button that the keyboard is on.
    pub fn focus(&mut self, area: Rect, radius: f32, look: &Look) {
        self.ring(area.grow(1), radius + 1.0, look.px(2), look.text);
        self.ring(area.grow(1 - look.px(2)), radius, look.px(1), look.surface);
    }

    /// The back of one of several choices. Gives the color for what is on it.
    pub fn choice(&mut self, area: Rect, radius: f32, look: &Look, is_chosen: bool, is_hovered: bool) -> Color {
        if is_chosen {
            let a = if is_hovered && !look.has_contrast { 230 } else { 255 };
            self.fill_round(area, radius, Color { a, ..look.accent });
            return look.on_accent;
        }
        if is_hovered {
            self.hover(area, radius, look);
        }
        look.text
    }

    /// `mask` says for each pixel of an area how much of it is covered.
    pub fn fill_mask(&mut self, mask: &[u8], area: Rect, color: Color) {
        self.each_row(area, |left, y, row| {
            let from = ((y - area.y) * area.w + left - area.x) as usize;
            for (pixel, cover) in row.iter_mut().zip(&mask[from..]) {
                if *cover != 0 {
                    *pixel = mix(*pixel, color, u32::from(*cover));
                }
            }
        });
    }

    /// Everything but what is inside of a shape.
    pub fn fill_outside(&mut self, outline: &[Point], color: Color) {
        let sides = crate::shape::Sides::new(&crate::shape::figure(outline), self.clip.y, self.clip.bottom());
        let mut spans = Vec::new();
        for y in self.clip.y..self.clip.bottom() {
            sides.spans(y, &mut spans);
            let mut left = self.clip.x;
            for (from, to) in &spans {
                self.fill(Rect::edges(left, y, *from, y + 1), color);
                left = left.max(*to);
            }
            self.fill(Rect::edges(left, y, self.clip.right(), y + 1), color);
        }
    }

    /// One line through all points with round corners. Where it crosses itself it is not darker.
    pub fn line(&mut self, points: &[Point], closed: bool, width: f32, color: Color) {
        let Some(bounds) = crate::shape::bounds(points) else { return };
        let area = bounds.grow(width as i32 / 2 + 2).intersect(self.clip);
        if area.is_empty() {
            return;
        }
        let rows = self.rows;
        let mask = crate::shape::line_mask_where(points, closed, width, area, |piece| rows.is_none_or(|rows| rows.meets(piece)));
        self.fill_mask(&mask, area, color);
    }
}

/// For a window with round corners: what is outside of them becomes see-through.
pub fn round_corners(pixels: &mut [u32], width: i32, radius: f32) {
    let height = pixels.len() as i32 / width;
    for y in 0..height {
        for x in 0..width {
            let beside = |at: i32, size: i32| (radius - (at as f32 + 0.5).min(size as f32 - at as f32 - 0.5)).max(0.0);
            let (dx, dy) = (beside(x, width), beside(y, height));
            if dx > 0.0 && dy > 0.0 {
                let cover = ((radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                let pixel = &mut pixels[(y * width + x) as usize];
                // Windows wants the colors already multiplied.
                *pixel = [0, 8, 16, 24].iter().fold(0, |all, shift| {
                    let channel = ((*pixel >> shift & 255) * cover + 127) / 255;
                    all | channel << shift
                });
            }
        }
    }
}

/// The screen has no transparency, but Windows leaves that part of its pixels undefined.
pub fn make_opaque(pixels: &mut [u32]) {
    for pixel in pixels {
        *pixel |= 0xFF00_0000;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_outside_the_clip_changes() {
        let mut pixels = vec![0xFF10_2030; 40 * 30];
        let clip = Rect::new(5, 6, 7, 8);
        let mut canvas = Canvas::new(&mut pixels, 40, 30, clip);
        canvas.fill(Rect::new(-10, -10, 90, 90), Color::argb(100, 255, 0, 0));
        canvas.fill_round(Rect::new(-2, -2, 30, 30), 9.0, Color::rgb(0, 255, 0));
        canvas.fill_mask(&[255; 400], Rect::new(0, 0, 20, 20), Color::rgb(0, 0, 255));
        for (i, pixel) in pixels.iter().enumerate() {
            let p = Point { x: i as i32 % 40, y: i as i32 / 40 };
            assert_eq!(*pixel != 0xFF10_2030, clip.contains(p), "{p:?}");
        }
    }

    #[test]
    fn in_a_contrast_theme_a_line_shows_where_things_are() {
        let (black, white, blue) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255), Color::rgb(0, 0, 255));
        let look = Look::of_contrast_theme(black, white, blue, white, 1.0);
        let mut pixels = vec![0xFF80_8080; 40 * 40];
        let mut canvas = Canvas::new(&mut pixels, 40, 40, Rect::new(0, 0, 40, 40));
        canvas.surface(Rect::new(5, 5, 30, 30), 8.0, &look);
        assert_eq!(canvas.choice(Rect::new(10, 10, 20, 20), 4.0, &look, false, true), white);
        let at = |x: usize, y: usize| pixels[y * 40 + x] & 0xFF_FFFF;
        assert_eq!([at(4, 20), at(5, 20), at(6, 20), at(5, 5)], [0x80_8080, 0xFF_FFFF, 0, 0x80_8080]);
        assert_eq!([at(9, 20), at(10, 20), at(11, 20), at(12, 20), at(20, 20)], [0, 0xFF, 0xFF, 0, 0]);
    }

    #[test]
    fn a_row_is_mixed_as_one_pixel_is() {
        for alpha in 0..=255 {
            for over in [0u8, 1, 77, 128, 254, 255] {
                let color = Color { r: over, g: 255 - over, b: over / 2, a: alpha };
                let under: Vec<u32> = (0..256).map(|v| 0xFF00_0000 | v << 16 | (255 - v) << 8 | (v * 7 % 256)).collect();
                let mut row = under.clone();
                mix_row(&mut row, number(color), u32::from(alpha));
                assert!(row.iter().zip(under).all(|(row, under)| *row == mix(under, color, 255)), "{color:?}");
            }
        }
    }

    #[test]
    fn with_rows_only_those_change_and_as_always() {
        let mut region = crate::region::Region::default();
        [Rect::new(3, 2, 20, 9), Rect::new(15, 5, 30, 20), Rect::new(0, 30, 60, 3), Rect::new(-9, 50, 20, 200)].map(|part| region.add(part.intersect(Rect::new(0, 0, 60, 60))));
        let rows = region.rows();
        let draw = |to: &mut Canvas| {
            to.fill(Rect::new(1, 1, 50, 50), Color::argb(99, 20, 200, 9));
            to.fill_round(Rect::new(4, 3, 52, 50), 9.5, Color::argb(150, 250, 20, 9));
            to.fill_round(Rect::new(7, 7, 9, 9), 9.5, Color::argb(150, 250, 20, 90));
            to.ring(Rect::new(2, 2, 40, 40), 7.0, 3, Color::argb(150, 2, 20, 200));
            let line: Vec<Point> = [(3, 3), (50, 20), (20, 55), (9, 9), (55, 40)].map(|(x, y)| Point { x, y }).into();
            to.line(&line, true, 4.0, Color::argb(120, 0, 0, 0));
            to.fill_outside(&line, Color::argb(110, 0, 0, 0));
        };
        let under: Vec<u32> = (0..3600u32).map(|i| 0xFF00_0000 | i.wrapping_mul(0x9E37_79B9) >> 8).collect();
        let (mut all, mut part) = (under.clone(), under.clone());
        draw(&mut Canvas::new(&mut all, 60, 60, Rect::new(0, 0, 60, 60)));
        draw(&mut Canvas::with_rows(&mut part, 60, 60, &rows));
        for i in 0..3600 {
            let is_in = rows.meets(Rect::new(i % 60, i / 60, 1, 1));
            assert_eq!(part[i as usize], if is_in { all[i as usize] } else { under[i as usize] }, "{i}");
        }
    }

    #[test]
    fn half_covered_is_half_mixed() {
        assert_eq!(mix(0xFF00_0000, Color::rgb(255, 255, 255), 128), 0xFF80_8080);
        assert_eq!(mix(0xFFFF_FFFF, Color::argb(110, 0, 0, 0), 255), 0xFF91_9191);
    }
}
