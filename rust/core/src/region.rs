//! The parts of a window that look different. One rectangle around all of them is often most of the screen, though only
//! a few lines in it changed.

use crate::geometry::Rect;

/// Any number of rectangles. They can cover each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Region {
    parts: Vec<Rect>,
}

/// More of them cost more than they save.
const MOST: usize = 300;

impl From<Rect> for Region {
    fn from(part: Rect) -> Self {
        let mut region = Self::default();
        region.add(part);
        region
    }
}

impl Region {
    pub fn add(&mut self, part: Rect) {
        if part.is_empty() {
            return;
        }
        if self.parts.len() >= MOST {
            self.parts = vec![self.bounds()];
        }
        self.parts.push(part);
    }

    pub fn add_all(&mut self, other: &Region) {
        other.parts.iter().for_each(|part| self.add(*part));
    }

    /// What is in one of two rectangles, but not deep inside of both. `edge` is how far from its edge something in them
    /// depends on where that is.
    pub fn add_between(&mut self, before: Rect, now: Rect, edge: i32) {
        let same = before.grow(-edge).intersect(now.grow(-edge));
        for area in [before, now] {
            area.around(same).into_iter().for_each(|part| self.add(part));
        }
    }

    /// Everything close to a straight line.
    pub fn add_line(&mut self, a: (f32, f32), b: (f32, f32), reach: f32) {
        self.add_triangle([a, b, b], reach);
    }

    /// The same for three corners, with what is between them.
    pub fn add_triangle(&mut self, corners: [(f32, f32); 3], reach: f32) {
        const HIGH: i32 = 24;
        let sides = [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b]));
        let edge = |pick: fn(f32, f32) -> f32| pick(corners[0].1, pick(corners[1].1, corners[2].1));
        let (top, bottom) = ((edge(f32::min) - reach).floor() as i32, (edge(f32::max) + reach).ceil() as i32);
        let step = HIGH.max((bottom - top) / 80 + 1);
        let mut y = top;
        while y < bottom {
            let end = (y + step).min(bottom);
            // Where the sides are between these rows, and as far beside them as a round end reaches.
            let (high, low) = (y as f32 - reach, end as f32 + reach);
            let (mut left, mut right) = (f32::MAX, f32::MIN);
            for (a, b) in sides {
                if a.1.max(b.1) < high || a.1.min(b.1) > low {
                    continue;
                }
                let at = |y: f32| if a.1 == b.1 { None } else { Some(a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0)) };
                for x in [at(high).unwrap_or(a.0), at(low).unwrap_or(b.0)] {
                    (left, right) = (left.min(x), right.max(x));
                }
            }
            if left <= right {
                self.add(Rect::edges((left - reach).floor() as i32, y, (right + reach).ceil() as i32, end));
            }
            y = end;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn parts(&self) -> &[Rect] {
        &self.parts
    }

    pub fn clear(&mut self) {
        self.parts.clear();
    }

    /// One rectangle around all of it.
    pub fn bounds(&self) -> Rect {
        self.parts.iter().fold(Rect::EMPTY, |all, part| all.union(*part))
    }

    /// What of it is in a rectangle.
    pub fn within(&self, area: Rect) -> Self {
        self.map(|part| part.intersect(area))
    }

    /// Each part as something else.
    pub fn map(&self, change: impl Fn(Rect) -> Rect) -> Self {
        Self { parts: self.parts.iter().map(|part| change(*part)).filter(|part| !part.is_empty()).collect() }
    }

    /// The same as parts that do not cover each other, from the top down.
    pub fn rows(&self) -> Rows {
        let mut edges: Vec<i32> = self.parts.iter().flat_map(|part| [part.y, part.bottom()]).collect();
        edges.sort_unstable();
        edges.dedup();
        let mut rows = Rows { bounds: self.bounds(), ..Rows::default() };
        let mut here: Vec<(i32, i32)> = Vec::new();
        for pair in edges.windows(2) {
            here.clear();
            here.extend(self.parts.iter().filter(|part| part.y <= pair[0] && part.bottom() >= pair[1]).map(|part| (part.x, part.right())));
            here.sort_unstable();
            let start = rows.spans.len();
            for (from, to) in &here {
                match rows.spans[start..].last_mut() {
                    Some(last) if last.1 >= *from => last.1 = last.1.max(*to),
                    _ => rows.spans.push((*from, *to)),
                }
            }
            let band = rows.bands.len() as u32;
            rows.bands.push((pair[0], pair[1], start, rows.spans.len()));
            rows.at.extend((pair[0]..pair[1]).map(|_| band));
        }
        rows
    }
}

/// A region for drawing: which pixels of each row are in it.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    bounds: Rect,
    /// From and up to which row, and where its spans are.
    bands: Vec<(i32, i32, usize, usize)>,
    /// From and up to which pixel, from left to right.
    spans: Vec<(i32, i32)>,
    /// The band of each row.
    at: Vec<u32>,
}

impl Rows {
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// The pixels of a row between two places that are in it.
    pub fn spans(&self, y: i32, left: i32, right: i32) -> impl Iterator<Item = (i32, i32)> + '_ {
        let band = usize::try_from(y - self.bounds.y).ok().and_then(|y| self.at.get(y));
        let spans = band.map_or(&[][..], |band| {
            let (_, _, from, to) = self.bands[*band as usize];
            &self.spans[from..to]
        });
        spans.iter().map(move |(from, to)| (left.max(*from), right.min(*to))).filter(|(from, to)| from < to)
    }

    /// Whether any of it is in a rectangle.
    pub fn meets(&self, area: Rect) -> bool {
        let area = area.intersect(self.bounds);
        if area.is_empty() {
            return false;
        }
        let (first, last) = (self.at[(area.y - self.bounds.y) as usize], self.at[(area.bottom() - 1 - self.bounds.y) as usize]);
        self.bands[first as usize..=last as usize].iter().any(|(_, _, from, to)| self.spans[*from..*to].iter().any(|(from, to)| *from < area.right() && *to > area.x))
    }

    /// Rectangles that do not cover each other.
    pub fn parts(&self) -> impl Iterator<Item = Rect> + '_ {
        self.bands.iter().flat_map(|(top, bottom, from, to)| self.spans[*from..*to].iter().map(move |(left, right)| Rect::edges(*left, *top, *right, *bottom)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;

    #[test]
    fn rows_cover_the_same_pixels_once() {
        let mut region = Region::default();
        for part in [Rect::new(3, 4, 10, 10), Rect::new(8, 2, 20, 5), Rect::new(13, 4, 2, 3), Rect::new(0, 30, 4, 1), Rect::new(6, 30, 3, 5), Rect::EMPTY] {
            region.add(part);
        }
        let rows = region.rows();
        assert_eq!(rows.bounds(), Rect::new(0, 2, 28, 33));
        for y in -1..40 {
            for x in -1..40 {
                let p = Point { x, y };
                let inside = region.parts().iter().any(|part| part.contains(p));
                assert_eq!(rows.spans(y, -100, 100).filter(|(from, to)| (*from..*to).contains(&x)).count(), usize::from(inside), "{p:?}");
                assert_eq!(rows.parts().filter(|part| part.contains(p)).count(), usize::from(inside), "{p:?}");
                assert_eq!(rows.meets(Rect::new(x, y, 1, 1)), inside, "{p:?}");
            }
        }
        assert!(!rows.meets(Rect::new(0, 15, 50, 15)) && rows.meets(Rect::new(0, 15, 50, 16)));
        assert_eq!(Region::default().rows().bounds(), Rect::EMPTY);
    }

    #[test]
    fn a_line_and_a_triangle_are_covered() {
        for corners in [[(10.0, 10.0), (300.0, 500.0), (40.0, 90.0)], [(5.0, 5.0), (400.0, 5.0), (400.0, 5.0)], [(9.0, 300.0), (9.0, 2.0), (300.0, 301.0)], [(7.0, 7.0); 3]] {
            let mut region = Region::default();
            region.add_triangle(corners, 3.0);
            for i in 0..=60 {
                for j in 0..=60 - i {
                    let parts = [i as f32 / 60.0, j as f32 / 60.0, (60 - i - j) as f32 / 60.0];
                    let sum = |of: fn(&(f32, f32)) -> f32| corners.iter().zip(parts).map(|(corner, part)| of(corner) * part).sum::<f32>();
                    for (dx, dy) in [(0.0, 0.0), (2.9, 0.0), (-2.9, 0.0), (0.0, 2.9), (0.0, -2.9), (2.0, 2.0), (-2.0, -2.0)] {
                        let p = Point { x: (sum(|p| p.0) + dx).floor() as i32, y: (sum(|p| p.1) + dy).floor() as i32 };
                        assert!(region.parts().iter().any(|part| part.contains(p)), "{p:?} of {corners:?}");
                    }
                }
            }
        }
        // A long thin one is not most of the screen.
        let mut region = Region::default();
        region.add_line((0.0, 0.0), (2000.0, 1000.0), 4.0);
        let size: i32 = region.parts().iter().map(|part| part.w * part.h).sum();
        assert!(size < 120_000, "{size}");
    }

    #[test]
    fn between_two_areas_only_the_edges_are_different() {
        let (a, b) = (Rect::new(10, 10, 100, 80), Rect::new(10, 10, 103, 90));
        let mut region = Region::default();
        region.add_between(a, b, 4);
        let inside = |p: Point| region.parts().iter().any(|part| part.contains(p));
        assert!(!inside(Point { x: 50, y: 50 }) && inside(Point { x: 111, y: 50 }) && inside(Point { x: 50, y: 95 }) && inside(Point { x: 11, y: 50 }));
    }
}
