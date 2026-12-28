//! Places. OddSnap counts real pixels from the top left of the main monitor. Core Graphics counts points from there, and
//! AppKit counts points from its bottom left. A point has as many pixels as on the densest monitor, also on the others, so
//! that nothing is lost on any of them and all of them fit together, as in the C# app.

use crate::menu::Corner;
use oddsnap_core::geometry::{Point, Rect};

/// In points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// Pixels in a point.
    pub factor: f64,
    /// Of the main monitor, in points.
    pub height: f64,
}

/// Places at the edge of a pixel can come out a hair before it.
const HAIR: f64 = 1e-6;

impl Space {
    /// From points that are counted from the top.
    pub fn pixels(self, area: Area) -> Rect {
        let round = |value: f64| (value * self.factor).round() as i32;
        Rect::edges(round(area.x), round(area.y), round(area.x + area.w), round(area.y + area.h))
    }

    /// The pixel that has this point.
    pub fn pixel(self, x: f64, y: f64) -> Point {
        let floor = |value: f64| (value * self.factor + HAIR).floor() as i32;
        Point { x: floor(x), y: floor(y) }
    }

    /// Points that are counted from the top.
    pub fn points(self, area: Rect) -> Area {
        let [x, y, w, h] = [area.x, area.y, area.w, area.h].map(|value| self.length(value));
        Area { x, y, w, h }
    }

    pub fn length(self, pixels: i32) -> f64 {
        f64::from(pixels) / self.factor
    }

    /// Between counting from the top and from the bottom, in both directions.
    pub fn flipped(self, area: Area) -> Area {
        Area { y: self.height - area.y - area.h, ..area }
    }
}

impl Area {
    /// Windows are at whole points, but what is in them can be at any pixel. So this is the window for something, and the
    /// rest of it is see-through.
    pub fn whole(self) -> Self {
        let (x, y) = ((self.x + HAIR).floor(), (self.y + HAIR).floor());
        Self { x, y, w: (self.x + self.w - HAIR).ceil() - x, h: (self.y + self.h - HAIR).ceil() - y }
    }
}

/// For every monitor that shows some of the area: which one, what to read of it in its own points, and where that goes in
/// the picture.
pub fn split(area: Rect, monitors: &[Area], space: Space) -> Vec<(usize, Area, Rect)> {
    let parts = monitors.iter().enumerate().filter_map(|(i, monitor)| {
        let pixels = space.pixels(*monitor);
        let shared = pixels.intersect(area);
        let inside = |area: Rect, corner: Rect| Rect::new(area.x - corner.x, area.y - corner.y, area.w, area.h);
        (!shared.is_empty()).then(|| (i, space.points(inside(shared, pixels)), inside(shared, area)))
    });
    parts.collect()
}

/// Where the left top of a menu goes, in points from the top, so that its corner is at this place.
pub fn menu_place((w, h): (f64, f64), at: (f64, f64), corner: Corner, right_to_left: bool) -> (f64, f64) {
    let is_at_its_start = matches!(corner, Corner::Top | Corner::Bottom | Corner::MiddleStart);
    let x = if is_at_its_start != right_to_left { at.0 } else { at.0 - w };
    let y = match corner {
        Corner::Top | Corner::TopEnd => at.1,
        Corner::Bottom | Corner::BottomEnd => at.1 - h,
        Corner::MiddleStart | Corner::MiddleEnd => at.1 - h / 2.0,
    };
    (x, y)
}

/// A picture is shown in parts of this size, so a change only takes those that it touches.
pub const TILE: i32 = 512;

/// The parts of a picture of this size, each with its number, that something changed in.
pub fn tiles(size: (i32, i32), changed: Rect) -> Vec<(usize, Rect)> {
    let changed = changed.intersect(Rect::new(0, 0, size.0, size.1));
    if changed.is_empty() {
        return Vec::new();
    }
    let across = (size.0 + TILE - 1) / TILE;
    let numbers = |from: i32, to: i32| from / TILE..=(to - 1) / TILE;
    let tile = |x: i32, y: i32| Rect::new(x * TILE, y * TILE, TILE.min(size.0 - x * TILE), TILE.min(size.1 - y * TILE));
    let row = |y: i32| numbers(changed.x, changed.right()).map(move |x| ((y * across + x) as usize, tile(x, y)));
    numbers(changed.y, changed.bottom()).flat_map(row).collect()
}

/// How many parts a picture of this size has.
pub fn tile_count((w, h): (i32, i32)) -> usize {
    ((w + TILE - 1) / TILE * ((h + TILE - 1) / TILE)).max(0) as usize
}

/// Turns of the wheel become whole steps.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel(f64);

/// How far fingers move on a touchpad for one step.
const STEP: f64 = 50.0;
/// Wheels that are turned quickly count for more, up to several steps at once.
const LINES: f64 = 5.0;

impl Wheel {
    /// `is_fine`: from a touchpad or a mouse like one, which tells points and not lines.
    pub fn turn(&mut self, by: f64, is_fine: bool) -> i32 {
        if by == 0.0 {
            return 0;
        }
        if !is_fine {
            self.0 = 0.0;
            return (by.abs() / LINES).round().max(1.0).copysign(by) as i32;
        }
        if self.0 * by < 0.0 {
            self.0 = 0.0;
        }
        self.0 += by / STEP;
        let steps = self.0.trunc();
        self.0 -= steps;
        steps as i32
    }
}

/// How many points a program scrolls for `amount`, of which 120 are a step of Windows: that moves most programs there by
/// 100 pixels. `rest` keeps what is less than a point.
pub fn scrolled(amount: i32, rest: &mut f64) -> i32 {
    *rest += f64::from(amount) * 100.0 / 120.0;
    let whole = rest.trunc();
    *rest -= whole;
    whole as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETINA: Space = Space { factor: 2.0, height: 982.0 };

    fn area(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area { x, y, w, h }
    }

    #[test]
    fn places_go_there_and_back() {
        let window = Rect::new(-1921, 33, 801, 605);
        assert_eq!(RETINA.points(window), area(-960.5, 16.5, 400.5, 302.5));
        assert_eq!(RETINA.pixels(RETINA.flipped(RETINA.flipped(RETINA.points(window)))), window);
        // The bottom of the main monitor is 0 for AppKit.
        assert_eq!(RETINA.flipped(area(0.0, 900.0, 10.0, 82.0)).y, 0.0);
        assert_eq!(RETINA.flipped(area(0.0, -100.0, 10.0, 100.0)).y, 982.0);
        assert_eq!(RETINA.pixel(10.5, 0.499_999_999), Point { x: 21, y: 1 });
        assert_eq!(RETINA.pixel(-0.25, 3.0), Point { x: -1, y: 6 });
    }

    #[test]
    fn windows_have_room_for_half_a_point() {
        assert_eq!(area(-10.5, 3.0, 20.5, 4.5).whole(), area(-11.0, 3.0, 21.0, 5.0));
        assert_eq!(area(7.000_000_1, 0.0, 9.999_999_9, 1.0).whole(), area(7.0, 0.0, 10.0, 1.0));
    }

    #[test]
    fn an_area_over_two_monitors_is_split() {
        // The second one is less dense, and has the pixels of the first all the same.
        let monitors = [area(0.0, 0.0, 1512.0, 982.0), area(1512.0, -98.0, 1920.0, 1080.0)];
        let parts = split(Rect::new(3000, 100, 200, 50), &monitors, RETINA);
        assert_eq!(parts, [
            (0, area(1500.0, 50.0, 12.0, 25.0), Rect::new(0, 0, 24, 50)),
            (1, area(0.0, 148.0, 88.0, 25.0), Rect::new(24, 0, 176, 50)),
        ]);
        assert!(split(Rect::new(0, 4000, 10, 10), &monitors, RETINA).is_empty());
    }

    #[test]
    fn menus_open_from_the_corner_that_was_asked() {
        let place = |corner, turned| menu_place((100.0, 40.0), (500.0, 300.0), corner, turned);
        assert_eq!([place(Corner::Top, false), place(Corner::Top, true)], [(500.0, 300.0), (400.0, 300.0)]);
        assert_eq!([place(Corner::BottomEnd, false), place(Corner::BottomEnd, true)], [(400.0, 260.0), (500.0, 260.0)]);
        assert_eq!([place(Corner::MiddleStart, false), place(Corner::MiddleEnd, false)], [(500.0, 280.0), (400.0, 280.0)]);
    }

    #[test]
    fn only_changed_tiles_are_made_again() {
        let size = (1200, 700);
        let all = tiles(size, Rect::new(0, 0, 1200, 700));
        assert_eq!((all.len(), tile_count(size)), (6, 6));
        assert_eq!(all.iter().map(|(_, tile)| tile.w * tile.h).sum::<i32>(), 1200 * 700);
        assert!(all.iter().enumerate().all(|(i, (number, _))| i == *number));
        assert_eq!(tiles(size, Rect::new(511, 512, 2, 1)), [(3, Rect::new(0, 512, 512, 188)), (4, Rect::new(512, 512, 512, 188))]);
        assert!(tiles(size, Rect::new(1200, 0, 5, 5)).is_empty() && tiles((0, 0), Rect::new(0, 0, 5, 5)).is_empty());
    }

    #[test]
    fn small_steps_of_a_touchpad_add_up() {
        let mut wheel = Wheel::default();
        assert_eq!([20.0, 20.0, 20.0, 120.0].map(|by| wheel.turn(by, true)), [0, 0, 1, 2]);
        assert_eq!([-20.0, -40.0].map(|by| wheel.turn(by, true)), [0, -1]);
        assert_eq!([0.1, -1.0, 12.0, 0.0].map(|by| wheel.turn(by, false)), [1, -1, 2, 0]);
    }

    #[test]
    fn a_notch_is_a_hundred_points() {
        let mut rest = 0.0;
        assert_eq!([120, -240].map(|amount| scrolled(amount, &mut rest)), [100, -200]);
        assert_eq!((0..12).map(|_| scrolled(1, &mut rest)).sum::<i32>(), 10);
    }
}
