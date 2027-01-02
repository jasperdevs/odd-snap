//! What is on the screen while something is recorded or scrolled: a line around the area, darkness around that, and the
//! seconds before it starts. All of it goes in small windows beside the area. One across it would take the mouse on some
//! systems, or leave the recording blank.

use crate::canvas::Canvas;
use crate::geometry::Rect;
use crate::image::Image;
use crate::look::{Color, FRAME_EDGE};
use crate::text::{Fonts, Style};

pub const RED: Color = Color::rgb(232, 56, 56);
/// Dark with every theme, because it has to be readable on whatever is recorded.
const DISC: Color = Color::argb(200, 24, 24, 24);

/// One window of the line, with its colors multiplied by how much they cover.
pub struct Side {
    pub area: Rect,
    pub picture: Image,
}

fn pixel(color: Color) -> u32 {
    let part = |value: u8| (u32::from(value) * u32::from(color.a) + 127) / 255;
    u32::from(color.a) << 24 | part(color.r) << 16 | part(color.g) << 8 | part(color.b)
}

/// `line` is how wide the color is. Dark edges make it visible on everything.
pub fn sides(area: Rect, line: i32, color: Color) -> Vec<Side> {
    let inner = area.grow(1);
    let middle = inner.grow(line);
    let (color, edge) = (pixel(color), pixel(FRAME_EDGE));
    let side = |area: Rect| {
        let colored = middle.intersect(area);
        let inside = |x: i32, y: i32| (colored.x..colored.right()).contains(&x) && (colored.y..colored.bottom()).contains(&y);
        let pixels = (area.y..area.bottom()).flat_map(|y| (area.x..area.right()).map(move |x| (x, y)));
        let pixels = pixels.map(|(x, y)| if inside(x, y) { color } else { edge }).collect();
        Side { area, picture: Image { pixels, width: area.w, height: area.h } }
    };
    middle.grow(1).around(inner).into_iter().filter(|part| !part.is_empty()).map(side).collect()
}

/// Which parts of the screens get dark. Others stay as they are, because people go on working there.
pub fn surroundings(area: Rect, screens: &[Rect]) -> Vec<Rect> {
    let touched = screens.iter().filter(|screen| !screen.intersect(area).is_empty());
    touched.flat_map(|screen| screen.around(area.intersect(*screen))).filter(|part| !part.is_empty()).collect()
}

/// A small window by itself, with round corners. `draw` gets one that is filled with `color`, and its colors are
/// multiplied afterwards like those of a `Side`.
pub fn round_window((w, h): (i32, i32), radius: i32, color: Color, draw: impl FnOnce(&mut Canvas)) -> Image {
    let mut pixels = vec![pixel(color) | 0xFF00_0000; w as usize * h as usize];
    draw(&mut Canvas::new(&mut pixels, w, h, Rect::new(0, 0, w, h)));
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let radius = (radius as f32).min(hw).min(hh);
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let dx = ((i as i32 % w) as f32 + 0.5 - hw).abs() - (hw - radius);
        let dy = ((i as i32 / w) as f32 + 0.5 - hh).abs() - (hh - radius);
        if dx > 0.0 && dy > 0.0 {
            let cover = ((radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            let part = |shift: u32| (((*pixel >> shift & 255) * cover + 127) / 255) << shift;
            *pixel = cover << 24 | part(16) | part(8) | part(0);
        }
    }
    Image { pixels, width: w, height: h }
}

/// In the middle of what is recorded.
pub fn countdown_place(area: Rect, scale: f32) -> Rect {
    let px = |n: f32| (n * scale).round() as i32;
    let side = (area.w.min(area.h) / 2).clamp(px(48.0), px(128.0));
    Rect::new(area.x + (area.w - side) / 2, area.y + (area.h - side) / 2, side, side)
}

/// The seconds that are left, multiplied like a `Side`.
pub fn countdown(seconds: u32, side: i32, fonts: &mut dyn Fonts) -> Image {
    let text = fonts.draw(&seconds.to_string(), &Style::bold(side as f32 / 2.0));
    // Centered by what is visible. A line of text also has empty space above and below.
    let covered = |i: usize| text.cover[i] > 0;
    let (w, h) = (text.width as usize, text.height as usize);
    let columns = || (0..w).filter(|x| (0..h).any(|y| covered(y * w + x)));
    let rows = || (0..h).filter(|y| (0..w).any(|x| covered(y * w + x)));
    let start = |first: Option<usize>, last: Option<usize>| (side - (first.unwrap_or(0) + last.unwrap_or(0) + 1) as i32) / 2;
    let (left, top) = (start(columns().next(), columns().next_back()), start(rows().next(), rows().next_back()));

    let radius = side as f32 / 2.0;
    let at = |x: i32, y: i32| {
        let far = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius);
        let disc = (radius - far + 0.5).clamp(0.0, 1.0) * f32::from(DISC.a) / 255.0;
        let (tx, ty) = (x - left, y - top);
        let is_text = (0..text.width).contains(&tx) && (0..text.height).contains(&ty);
        let ink = if is_text { f32::from(text.cover[(ty * text.width + tx) as usize]) / 255.0 } else { 0.0 };
        let alpha = ink + disc * (1.0 - ink);
        let gray = 255.0 * ink + f32::from(DISC.r) * disc * (1.0 - ink);
        (alpha * 255.0 + 0.5) as u32 * 0x0100_0000 + (gray + 0.5) as u32 * 0x01_0101
    };
    Image { pixels: (0..side * side).map(|i| at(i % side, i / side)).collect(), width: side, height: side }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Boxes;

    const AREA: Rect = Rect::new(100, 50, 300, 200);

    #[test]
    fn the_line_never_covers_the_area() {
        let sides = sides(AREA, 2, RED);
        assert_eq!(sides.len(), 4);
        for side in &sides {
            assert!(side.area.intersect(AREA).is_empty());
            assert_eq!(side.picture.pixels.len(), (side.area.w * side.area.h) as usize);
        }
        let all = sides.iter().fold(Rect::EMPTY, |all, side| all.union(side.area));
        assert_eq!(all, AREA.grow(4));
        let colors = |color| sides.iter().flat_map(|side| &side.picture.pixels).filter(|pixel| **pixel == color).count();
        let ring = |outer: Rect, inner: Rect| (outer.w * outer.h - inner.w * inner.h) as usize;
        assert_eq!(colors(0xFFE8_3838), ring(AREA.grow(3), AREA.grow(1)));
        assert_eq!(colors(0x7800_0000), ring(AREA.grow(4), AREA.grow(3)));
    }

    #[test]
    fn a_window_is_round_and_see_through_only_at_its_corners() {
        let window = round_window((60, 40), 8, Color::rgb(44, 44, 44), |to| to.fill(Rect::new(20, 10, 5, 5), Color::rgb(255, 255, 255)));
        let at = |x: usize, y: usize| window.pixels[y * 60 + x];
        assert_eq!((at(0, 0), at(59, 39), at(30, 0), at(0, 20), at(22, 12)), (0, 0, 0xFF2C_2C2C, 0xFF2C_2C2C, 0xFFFF_FFFF));
        assert!(window.pixels.iter().all(|p| p >> 24 >= p & 255), "multiplied");
        assert_eq!((at(2, 1), at(57, 38)), (at(57, 1), at(2, 38)));
    }

    #[test]
    fn only_screens_with_the_area_get_dark() {
        let screens = [Rect::new(0, 0, 1000, 800), Rect::new(1000, 0, 1000, 800)];
        let size = |parts: &[Rect]| parts.iter().map(|part| part.w * part.h).sum::<i32>();
        let parts = surroundings(AREA, &screens);
        assert_eq!(size(&parts), 1000 * 800 - 300 * 200);
        assert!(parts.iter().all(|part| part.intersect(AREA).is_empty() && part.right() <= 1000));
        assert_eq!(size(&surroundings(Rect::new(900, 0, 200, 800), &screens)), 1800 * 800);
        assert!(surroundings(screens[0], &screens).is_empty());
    }

    #[test]
    fn the_seconds_are_in_the_middle() {
        assert_eq!(countdown_place(AREA, 1.0), Rect::new(200, 100, 100, 100));
        assert_eq!(countdown_place(AREA, 2.0).w, 100);
        assert_eq!((countdown_place(Rect::new(0, 0, 20, 20), 1.5).w, countdown_place(Rect::new(0, 0, 2000, 2000), 1.5).w), (72, 192));
        let picture = countdown(3, 100, &mut Boxes);
        let white: Vec<i32> = (0..10_000).filter(|i| picture.pixels[*i as usize] == 0xFFFF_FFFF).collect();
        assert!(!white.is_empty() && picture.pixels[0] == 0);
        for part in [|i: i32| i % 100, |i: i32| i / 100] {
            let (first, last) = (white.iter().map(|i| part(*i)).min().unwrap(), white.iter().map(|i| part(*i)).max().unwrap());
            assert!((first + last - 99).abs() <= 1);
        }
    }
}
