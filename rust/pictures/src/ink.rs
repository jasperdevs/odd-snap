//! Where a picture has something drawn, judged against the color around each word.

use crate::paint::channel;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;

/// The place of a word. In 32 bits, as in the C# app, so that both round the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Place {
    pub fn edges(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { x: left, y: top, w: right - left, h: bottom - top }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn union(self, other: Self) -> Self {
        Self::edges(self.x.min(other.x), self.y.min(other.y), self.right().max(other.right()), self.bottom().max(other.bottom()))
    }

    pub fn grow(self, by: f32) -> Self {
        Self { x: self.x - by, y: self.y - by, w: self.w + by * 2.0, h: self.h + by * 2.0 }
    }

    pub fn ceil(self) -> Rect {
        Rect::new(self.x.ceil() as i32, self.y.ceil() as i32, self.w.ceil() as i32, self.h.ceil() as i32)
    }
}

pub struct Ink<'a> {
    image: &'a Image,
}

/// The rows to look at, and the color behind the word.
struct Look {
    top: i32,
    bottom: i32,
    background: u32,
}

/// The narrowest gap that counts as a space. Letters in one word sit closer together.
pub fn word_space(height: f32) -> i32 {
    ((height * 0.3).ceil() as i32).max(3)
}

impl<'a> Ink<'a> {
    pub fn new(image: &'a Image) -> Self {
        Self { image }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.image.width, self.image.height)
    }

    fn pixel(&self, x: i32, y: i32) -> u32 {
        self.image.pixels[(y * self.image.width + x) as usize]
    }

    fn look(&self, area: Place) -> Look {
        let top = (area.y as i32).clamp(0, self.image.height - 1);
        let bottom = ((area.bottom() + area.h * 0.15).ceil() as i32).clamp(top + 1, self.image.height);
        let x = (area.x as i32).saturating_sub(1).clamp(0, self.image.width - 1);
        // The space just above a word is its background.
        Look { top, bottom, background: self.pixel(x, (top - 2).max(0)) }
    }

    fn has_ink(&self, x: i32, look: &Look, background: u32) -> bool {
        (look.top..look.bottom).any(|y| {
            let pixel = self.pixel(x, y);
            [16, 8, 0].iter().map(|shift| channel(pixel, *shift).abs_diff(channel(background, *shift))).sum::<u32>() > 90
        })
    }

    /// Stretches with ink, split where at least `gap` columns are empty.
    pub fn segments(&self, area: Place, gap: i32) -> Vec<(i32, i32)> {
        let look = self.look(area);
        let mut found = Vec::new();
        let mut open: Option<(i32, i32)> = None;
        for x in (area.x as i32).max(0)..(area.right() as i32).min(self.image.width) {
            // A row of a page can cross differently colored areas, so compare with the pixel above.
            if self.has_ink(x, &look, self.pixel(x, (look.top - 2).max(0))) {
                open = Some((open.map_or(x, |(from, _)| from), x));
            } else if let Some((from, last)) = open.filter(|(_, last)| x - last >= gap) {
                found.push((from, last + 1));
                open = None;
            }
        }
        found.extend(open.map(|(from, last)| (from, last + 1)));
        found
    }

    /// How many columns in a row have no ink, at most.
    pub fn largest_gap(&self, area: Place) -> i32 {
        let look = self.look(area);
        let (mut largest, mut current) = (0, 0);
        for x in (area.x as i32).max(0)..(area.right().ceil() as i32).min(self.image.width) {
            current = if self.has_ink(x, &look, look.background) { 0 } else { current + 1 };
            largest = largest.max(current);
        }
        largest
    }

    /// Grows over ink that continues without a real space, up to a few letters on each side.
    pub fn whole_word(&self, area: Place) -> Place {
        let look = self.look(area);
        let (space, limit) = (word_space(area.h), (area.h * 4.0) as i32);
        let walk = |from: i32, step: i32| {
            let (mut reached, mut empty, mut x) = (from, 0, from);
            while x >= 0 && x < self.image.width && (x - from).abs() < limit && empty < space {
                if self.has_ink(x, &look, look.background) {
                    (reached, empty) = (x, 0);
                } else {
                    empty += 1;
                }
                x += step;
            }
            // Ink without any gap is a picture or a border, not the rest of a word.
            if (reached - from).abs() >= limit - space { from } else { reached }
        };
        Place::edges(walk(area.x as i32, -1) as f32, area.y, (walk(area.right() as i32, 1) + 1) as f32, area.bottom())
    }
}
