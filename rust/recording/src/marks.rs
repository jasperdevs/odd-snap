//! Draws the clicks and keys of an overlay on a picture of a recording.

use crate::overlay::{Circle, Moment};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::Rect;
use oddsnap_core::look::{Color, SURFACE_RADIUS};
use oddsnap_core::text::{Fonts, Style};

/// A text of this height, as bold as the system has it.
fn style(size: f32) -> Style {
    Style::bold(size)
}

fn circle(to: &mut Canvas, circle: &Circle) {
    let half = circle.width.unwrap_or(0.0) / 2.0;
    let reach = (circle.radius + half).ceil() as i32 + 1;
    let area = Rect::new(circle.at.x - reach, circle.at.y - reach, reach * 2 + 1, reach * 2 + 1);
    to.fill_round_with(area, 0.0, |x, y| {
        let far = ((x - circle.at.x) as f32).hypot((y - circle.at.y) as f32);
        // A disc ends at its radius, and a ring is a line of this width along it.
        let inside = circle.width.map_or(circle.radius - far, |_| half - (far - circle.radius).abs());
        let cover = (inside + 0.5).clamp(0.0, 1.0);
        Color { a: (f32::from(circle.opacity) * cover + 0.5) as u8, ..circle.color }
    });
}

impl Moment {
    pub fn paint(&self, pixels: &mut [u32], fonts: &mut dyn Fonts) {
        let mut to = Canvas::new(pixels, self.picture.w, self.picture.h, Rect::new(0, 0, self.picture.w, self.picture.h));
        for each in self.circles() {
            circle(&mut to, &each);
        }
        if self.keys.is_empty() {
            return;
        }
        let (w, h) = fonts.measure(&self.keys, &style(self.text_size()));
        let Some(place) = self.key_box((w as f32, h as f32), SURFACE_RADIUS as f32) else { return };
        let whole = |n: f32| n.round() as i32;
        let area = Rect::new(whole(place.x), whole(place.y), whole(place.w), whole(place.h));
        to.fill_round(area, place.radius, Color { a: place.opacity, ..place.color });
        let text = fonts.draw(&self.keys, &style(place.text_size));
        let at = Rect::new(area.x + (area.w - text.width) / 2, area.y + (area.h - text.height) / 2, text.width, text.height);
        to.fill_mask(&text.cover, at, Color::argb(place.text_opacity, 255, 255, 255));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::ClickMark;
    use crate::Size;
    use oddsnap_core::geometry::Point;
    use oddsnap_core::text::Boxes;

    const GRAY: u32 = 0xFF80_8080;

    fn painted(moment: &Moment) -> Vec<u32> {
        let mut pixels = vec![GRAY; moment.picture.pixels()];
        moment.paint(&mut pixels, &mut Boxes);
        pixels
    }

    fn moment(clicks: Vec<ClickMark>, keys: &str) -> Moment {
        Moment { picture: Size::new(900, 900), clicks, keys: keys.into(), keys_opacity: 1.0 }
    }

    #[test]
    fn a_click_is_a_disc_and_then_a_ring() {
        let click = |held, progress| moment(vec![ClickMark { at: Point { x: 100, y: 100 }, left: true, held, progress }], "");
        let at = |pixels: &[u32], x: usize| pixels[100 * 900 + x];
        let held = painted(&click(true, 1.0));
        assert!(at(&held, 100) != GRAY && at(&held, 116) != GRAY && at(&held, 118) == GRAY);
        let ring = painted(&click(false, 0.5));
        let radius = 100 + (12.0f32 + 22.0 * 0.75).round() as usize;
        assert!(at(&ring, 100) == GRAY && at(&ring, radius) != GRAY && at(&ring, radius + 4) == GRAY);
        // At the edge of the picture nothing is out of it.
        painted(&moment(vec![ClickMark { at: Point { x: -5, y: 899 }, left: false, held: true, progress: 0.1 }], ""));
    }

    #[test]
    fn nothing_is_painted_outside_of_the_areas() {
        for (w, h) in [(300, 260), (900, 900), (2560, 1440)] {
            let click = |x, y, held, progress| ClickMark { at: Point { x, y }, left: true, held, progress };
            let clicks = vec![click(100, 60, true, 0.99), click(w - 3, 2, false, 0.9), click(200, 100, true, 0.0)];
            let moment = Moment { picture: Size::new(w, h), ..moment(clicks, "Ctrl + Shift + S") };
            let areas = moment.areas();
            for (i, pixel) in painted(&moment).into_iter().enumerate() {
                let at = Point { x: i as i32 % w, y: i as i32 / w };
                assert!(pixel == GRAY || areas.iter().any(|area| area.contains(at)), "{at:?} in {w}x{h}");
            }
        }
    }

    #[test]
    fn keys_are_in_a_box_at_the_bottom() {
        let pixels = painted(&moment(Vec::new(), "Ctrl + S"));
        let changed: Vec<usize> = (0..pixels.len()).filter(|i| pixels[*i] != GRAY).collect();
        let (left, right) = (changed.iter().map(|i| i % 900).min().unwrap(), changed.iter().map(|i| i % 900).max().unwrap());
        assert!((left + right).abs_diff(899) <= 1 && right - left > 60);
        assert!(changed[0] / 900 > 780 && changed[changed.len() - 1] / 900 == 871);
        assert!(pixels.contains(&0xFFFF_FFFF));
        assert_eq!(painted(&moment(Vec::new(), "")), vec![GRAY; 810_000]);
        // One that is too long gets smaller.
        let long = painted(&moment(Vec::new(), &"W".repeat(200)));
        assert!((0..900).all(|y| long[y * 900] == GRAY && long[y * 900 + 899] == GRAY));
    }
}
