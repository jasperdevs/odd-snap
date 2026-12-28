//! The arithmetic of drawings that are turned around their own middle.

use crate::path::P;
use oddsnap_core::geometry::{Point, Rect};

pub fn middle(area: Rect) -> P {
    (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0)
}

/// Clockwise, as on the screen.
pub fn turn(point: P, around: P, degrees: f32) -> P {
    if degrees == 0.0 {
        return point;
    }
    let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
    let (x, y) = (f64::from(point.0 - around.0), f64::from(point.1 - around.1));
    ((f64::from(around.0) + x * cos - y * sin) as f32, (f64::from(around.1) + x * sin + y * cos) as f32)
}

/// What a turned box covers.
pub fn bounds(area: Rect, degrees: f32) -> Rect {
    if degrees == 0.0 {
        return area;
    }
    let (left, top, right, bottom) = (area.x as f32, area.y as f32, area.right() as f32, area.bottom() as f32);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)].map(|corner| turn(corner, middle(area), degrees));
    let edge = |pick: fn(f32, f32) -> f32, of: fn(&P) -> f32| corners.iter().map(of).reduce(pick).unwrap_or(0.0);
    Rect::edges(
        edge(f32::min, |p| p.0).floor() as i32,
        edge(f32::min, |p| p.1).floor() as i32,
        edge(f32::max, |p| p.0).ceil() as i32,
        edge(f32::max, |p| p.1).ceil() as i32,
    )
}

/// How far something is turned when its handle, which starts straight above the middle, is at the mouse. Close to
/// upright or sideways it snaps there, and in steps of 15 degrees it goes all the way round.
pub fn angle(middle: P, mouse: P, in_steps: bool) -> f32 {
    let mut degrees = f64::from(mouse.1 - middle.1).atan2(f64::from(mouse.0 - middle.0)).to_degrees() + 90.0;
    let straight = (degrees / 90.0).round_ties_even() * 90.0;
    if in_steps {
        degrees = (degrees / 15.0).round_ties_even() * 15.0;
    } else if (degrees - straight).abs() < 3.0 {
        degrees = straight;
    }
    degrees %= 360.0;
    (if degrees > 180.0 {
        degrees - 360.0
    } else if degrees <= -180.0 {
        degrees + 360.0
    } else {
        degrees
    }) as f32
}

/// Which corner is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub left: bool,
    pub top: bool,
}

/// The box after a corner was dragged, before turning. The opposite corner stays where it is on the screen, also when
/// the box is turned.
pub fn resize(old: Rect, degrees: f32, corner: Corner, from: Point, to: Point, keep_shape: bool) -> Rect {
    // The drag as the drawing sees it.
    let drag = turn(((to.x - from.x) as f32, (to.y - from.y) as f32), (0.0, 0.0), -degrees);
    let (dx, dy) = (drag.0.round_ties_even() as i32, drag.1.round_ties_even() as i32);
    let mut w = (old.w + if corner.left { -dx } else { dx }).max(6);
    let mut h = (old.h + if corner.top { -dy } else { dy }).max(6);
    if keep_shape {
        let scale = (f64::from(w) / f64::from(old.w)).max(f64::from(h) / f64::from(old.h));
        let sized = |edge: i32| ((f64::from(edge) * scale).round_ties_even() as i32).max(1);
        (w, h) = (sized(old.w), sized(old.h));
    }
    let mut next = Rect::new(if corner.left { old.right() - w } else { old.x }, if corner.top { old.bottom() - h } else { old.y }, w, h);
    if degrees == 0.0 {
        return next;
    }
    // It turns around its own middle, which has moved, and the corner that should stay with it. Put that back.
    let still = (if corner.left { old.right() } else { old.x } as f32, if corner.top { old.bottom() } else { old.y } as f32);
    let (was, now) = (turn(still, middle(old), degrees), turn(still, middle(next), degrees));
    next.x += (was.0 - now.0).round_ties_even() as i32;
    next.y += (was.1 - now.1).round_ties_even() as i32;
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_clockwise_on_the_screen() {
        let turned = turn((10.0, 0.0), (0.0, 0.0), 90.0);
        assert!(turned.0.abs() < 0.001 && (turned.1 - 10.0).abs() < 0.001);
    }

    #[test]
    fn a_quarter_turn_swaps_width_and_height() {
        assert_eq!(bounds(Rect::new(0, 0, 100, 20), 90.0), Rect::new(40, -40, 20, 100));
    }

    #[test]
    fn follows_the_handle_and_snaps() {
        for (x, y, expected) in [(0.0, -50.0, 0.0), (50.0, 0.0, 90.0), (1.0, -50.0, 0.0), (-50.0, 0.0, -90.0), (50.0, -50.0, 45.0)] {
            assert!((angle((0.0, 0.0), (x, y), false) - expected).abs() < 0.001, "{x} {y}");
        }
        assert!((angle((0.0, 0.0), (30.0, -45.0), true) - 30.0).abs() < 0.001);
    }

    #[test]
    fn the_opposite_corner_stays_in_place() {
        let old = Rect::new(100, 100, 200, 80);
        let (from, to) = (Point { x: 0, y: 0 }, Point { x: 37, y: 21 });
        for degrees in [0.0, 30.0, 90.0, -135.0] {
            for (left, top) in [(false, false), (true, false), (false, true), (true, true)] {
                let next = resize(old, degrees, Corner { left, top }, from, to, false);
                let still = |area: Rect| {
                    let corner = (if left { area.right() } else { area.x } as f32, if top { area.bottom() } else { area.y } as f32);
                    turn(corner, middle(area), degrees)
                };
                let (was, now) = (still(old), still(next));
                assert!((was.0 - now.0).abs() <= 1.0 && (was.1 - now.1).abs() <= 1.0, "{degrees}");
                assert_ne!((old.w, old.h), (next.w, next.h));
            }
        }
    }

    #[test]
    fn a_turned_box_grows_along_its_own_sides() {
        // Turned a quarter, its width runs down the screen: dragging down makes it wider, not taller.
        let next = resize(Rect::new(0, 0, 100, 40), 90.0, Corner { left: false, top: false }, Point { x: 0, y: 0 }, Point { x: 0, y: 30 }, false);
        assert_eq!((next.w, next.h), (130, 40));
    }
}
