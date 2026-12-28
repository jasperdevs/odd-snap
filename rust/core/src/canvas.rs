//! Draws on the pixels of a picture: blue, green, red, alpha, from the top row down.

use crate::geometry::{Point, Rect};
use crate::look::{Color, Look};

pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: i32,
    /// Nothing outside of it changes.
    clip: Rect,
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
        Self { pixels, width, clip: clip.intersect(Rect::new(0, 0, width, height)) }
    }

    fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [u32] {
        let start = y as usize * self.width as usize;
        &mut self.pixels[start + left as usize..start + right as usize]
    }

    pub fn copy(&mut self, from: &[u32]) {
        assert_eq!(from.len(), self.pixels.len());
        let clip = self.clip;
        for y in clip.y..clip.bottom() {
            let start = y as usize * self.width as usize;
            let part = start + clip.x as usize..start + clip.right() as usize;
            self.pixels[part.clone()].copy_from_slice(&from[part]);
        }
    }

    pub fn fill(&mut self, area: Rect, color: Color) {
        let area = area.intersect(self.clip);
        for y in area.y..area.bottom() {
            for pixel in self.row(y, area.x, area.right()) {
                *pixel = mix(*pixel, color, 255);
            }
        }
    }

    pub fn fill_round(&mut self, area: Rect, radius: f32, color: Color) {
        self.fill_round_with(area, radius, |_, _| color);
    }

    /// `color` gives the color of each pixel.
    pub fn fill_round_with(&mut self, area: Rect, radius: f32, color: impl Fn(i32, i32) -> Color) {
        let shown = area.intersect(self.clip);
        let (hw, hh) = (area.w as f32 / 2.0, area.h as f32 / 2.0);
        let radius = radius.min(hw).min(hh);
        for y in shown.y..shown.bottom() {
            let dy = ((y - area.y) as f32 + 0.5 - hh).abs() - (hh - radius);
            for (i, pixel) in self.row(y, shown.x, shown.right()).iter_mut().enumerate() {
                let dx = ((shown.x - area.x) as f32 + i as f32 + 0.5 - hw).abs() - (hw - radius);
                let cover = if dx <= 0.0 || dy <= 0.0 { 1.0 } else { (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) };
                if cover > 0.0 {
                    *pixel = mix(*pixel, color(shown.x + i as i32, y), (cover * 255.0 + 0.5) as u32);
                }
            }
        }
    }

    /// A line just inside of a box with round corners.
    pub fn ring(&mut self, area: Rect, radius: f32, width: i32, color: Color) {
        let (shown, inner) = (area.intersect(self.clip), area.grow(-width));
        for y in shown.y..shown.bottom() {
            for (x, pixel) in (shown.x..).zip(self.row(y, shown.x, shown.right())) {
                let cover = covered(area, radius, x, y) - covered(inner, (radius - width as f32).max(0.0), x, y);
                if cover > 0.0 {
                    *pixel = mix(*pixel, color, (cover * 255.0 + 0.5) as u32);
                }
            }
        }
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
        let shown = area.intersect(self.clip);
        for y in shown.y..shown.bottom() {
            let from = ((y - area.y) * area.w + shown.x - area.x) as usize;
            for (pixel, cover) in self.row(y, shown.x, shown.right()).iter_mut().zip(&mask[from..]) {
                if *cover != 0 {
                    *pixel = mix(*pixel, color, u32::from(*cover));
                }
            }
        }
    }

    /// Everything but what is inside of a shape.
    pub fn fill_outside(&mut self, outline: &[Point], color: Color) {
        let figure = [crate::shape::figure(outline)];
        let mut spans = Vec::new();
        for y in self.clip.y..self.clip.bottom() {
            crate::shape::spans(&figure, y as f32 + 0.5, true, &mut spans);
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
        let mask = crate::shape::line_mask(points, closed, width, area);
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
    fn half_covered_is_half_mixed() {
        assert_eq!(mix(0xFF00_0000, Color::rgb(255, 255, 255), 128), 0xFF80_8080);
        assert_eq!(mix(0xFFFF_FFFF, Color::argb(110, 0, 0, 0), 255), 0xFF91_9191);
    }
}
