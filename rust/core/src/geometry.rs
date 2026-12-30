#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// A rectangle of whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const EMPTY: Rect = Rect { x: 0, y: 0, w: 0, h: 0 };

    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn edges(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self::new(left, top, right - left, bottom - top)
    }

    pub fn between(a: Point, b: Point) -> Self {
        Self::edges(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub const fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }

    pub fn grow(self, by: i32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + by * 2, self.h + by * 2)
    }

    pub fn intersect(self, other: Self) -> Self {
        let r = Self::edges(
            self.x.max(other.x),
            self.y.max(other.y),
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        if r.is_empty() { Self::EMPTY } else { r }
    }

    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self::edges(
            self.x.min(other.x),
            self.y.min(other.y),
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        )
    }

    /// The parts of this area around a hole in it: above, below, left and right. Some can be empty.
    pub fn around(self, hole: Self) -> [Self; 4] {
        let hole = hole.intersect(self);
        if hole.is_empty() {
            return [self, Self::EMPTY, Self::EMPTY, Self::EMPTY];
        }
        [
            Self::edges(self.x, self.y, self.right(), hole.y),
            Self::edges(self.x, hole.bottom(), self.right(), self.bottom()),
            Self::edges(self.x, hole.y, hole.x, hole.bottom()),
            Self::edges(hole.right(), hole.y, self.right(), hole.bottom()),
        ]
    }
}

/// Where the top of a menu goes on a Mac, so that all of it is on its screen and nothing has to be scrolled to. Counted
/// upwards, as macOS does. One that is taller than the screen begins at its top.
pub fn menu_top(top: f64, height: f64, (screen_bottom, screen_top): (f64, f64)) -> f64 {
    const EDGE: f64 = 6.0;
    top.max((screen_bottom + EDGE + height).min(screen_top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_near_the_bottom_moves_up() {
        let screen = (0.0, 768.0);
        assert_eq!(menu_top(400.0, 120.0, screen), 400.0);
        assert_eq!(menu_top(95.0, 120.0, screen), 126.0);
        assert_eq!(menu_top(95.0, 900.0, screen), 768.0);
        assert_eq!(menu_top(-700.0, 120.0, (-768.0, 0.0)), -642.0);
    }

    #[test]
    fn around_covers_everything_but_the_hole_once() {
        let area = Rect::new(-3, 2, 20, 15);
        for hole in [Rect::new(0, 5, 4, 4), Rect::new(-10, 0, 12, 6), Rect::new(-3, 2, 20, 15), Rect::EMPTY] {
            for y in 0..20 {
                for x in -5..20 {
                    let p = Point { x, y };
                    let times = area.around(hole).iter().filter(|r| !r.is_empty() && r.contains(p)).count();
                    assert_eq!(times, usize::from(area.contains(p) && !hole.contains(p)), "{hole:?} {p:?}");
                }
            }
        }
    }
}
