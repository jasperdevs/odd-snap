//! An area of the screen that can still be changed before it is used.

use crate::geometry::{Point, Rect};

const SMALLEST: i32 = 16;

pub const LEFT: u8 = 1;
pub const TOP: u8 = 2;
pub const RIGHT: u8 = 4;
pub const BOTTOM: u8 = 8;
pub const INSIDE: u8 = 16;

/// A click takes the window under the mouse, a drag the dragged area. Nothing when that is too small.
pub fn choose(dragged: Option<Rect>, window: Rect) -> Option<Rect> {
    let area = dragged.unwrap_or(window);
    (area.w > 10 && area.h > 10).then_some(area)
}

/// The mouse stops on the last pixel of a screen, and an area ends before the pixel under it. Without this, one row
/// and one column of a screen could never be chosen.
pub fn reach_edges(mut area: Rect, end: Point, screens: &[Rect]) -> Rect {
    if area.w < 1 || area.h < 1 {
        return area;
    }
    if let Some(screen) = screens.iter().find(|screen| screen.contains(end)) {
        area.w += i32::from(end.x == screen.x + screen.w - 1 && area.x + area.w == end.x);
        area.h += i32::from(end.y == screen.y + screen.h - 1 && area.y + area.h == end.y);
    }
    area
}

/// An area that can still be moved, or resized by its edges and corners.
pub struct Resizer {
    pub area: Rect,
    limits: Rect,
    smallest: (i32, i32),
    /// How far around an edge it can be grabbed.
    reach: i32,
    drag: Option<(u8, Point, Rect)>,
}

impl Resizer {
    /// The area stays inside of `limits`. `handle` is how large its handles are for the mouse.
    pub fn new(area: Rect, limits: Rect, handle: i32) -> Self {
        let area = area.intersect(limits);
        // Something smaller may have been chosen on purpose.
        Self { area, limits, smallest: (area.w.min(SMALLEST), area.h.min(SMALLEST)), reach: handle / 2, drag: None }
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// What it is held by.
    pub fn grip(&self) -> Option<u8> {
        self.drag.map(|(grip, _, _)| grip)
    }

    /// Sides that are under the mouse, or `INSIDE`. 0 for none.
    pub fn grip_at(&self, point: Point) -> u8 {
        let area = self.area;
        if !area.grow(self.reach).contains(point) {
            return 0;
        }
        // Small areas keep some room in the middle to be moved by.
        let (x, y) = (self.reach.min(area.w / 4), self.reach.min(area.h / 4));
        let side = |at: i32, start: i32, length: i32, inside: i32, first: u8, last: u8| match at {
            _ if at < start + inside => first,
            _ if at >= start + length - inside => last,
            _ => 0,
        };
        match side(point.x, area.x, area.w, x, LEFT, RIGHT) | side(point.y, area.y, area.h, y, TOP, BOTTOM) {
            0 => INSIDE,
            grip => grip,
        }
    }

    /// Takes hold of what is under the mouse. False when that is nothing.
    pub fn begin(&mut self, point: Point) -> bool {
        let grip = self.grip_at(point);
        self.drag = (grip != 0).then_some((grip, point, self.area));
        self.is_dragging()
    }

    pub fn drag_to(&mut self, point: Point) {
        if let Some((grip, from, before)) = self.drag {
            self.change(grip, before, point.x - from.x, point.y - from.y);
        }
    }

    pub fn end(&mut self) {
        self.drag = None;
    }

    /// With the arrow keys: moves the area, or only its bottom right corner.
    pub fn nudge(&mut self, x: i32, y: i32, resize: bool) {
        self.change(if resize { RIGHT | BOTTOM } else { INSIDE }, self.area, x, y);
    }

    fn change(&mut self, grip: u8, start: Rect, x: i32, y: i32) {
        let limits = self.limits;
        let (far_x, far_y) = (limits.x + limits.w, limits.y + limits.h);
        if grip == INSIDE {
            self.area = Rect::new((start.x + x).clamp(limits.x, far_x - start.w), (start.y + y).clamp(limits.y, far_y - start.h), start.w, start.h);
            return;
        }
        let (mut left, mut top, mut right, mut bottom) = (start.x, start.y, start.x + start.w, start.y + start.h);
        if grip & LEFT != 0 {
            left = (left + x).clamp(limits.x, right - self.smallest.0);
        } else if grip & RIGHT != 0 {
            right = (right + x).clamp(left + self.smallest.0, far_x);
        }
        if grip & TOP != 0 {
            top = (top + y).clamp(limits.y, bottom - self.smallest.1);
        } else if grip & BOTTOM != 0 {
            bottom = (bottom + y).clamp(top + self.smallest.1, far_y);
        }
        self.area = Rect::new(left, top, right - left, bottom - top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    const AREA: Rect = Rect { x: 100, y: 100, w: 400, h: 300 };

    fn sides(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect::new(left, top, right - left, bottom - top)
    }

    fn p((x, y): (i32, i32)) -> Point {
        Point { x, y }
    }

    fn drag(area: Rect, from: (i32, i32), to: (i32, i32)) -> Rect {
        let mut resizer = Resizer::new(area, SCREEN, 22);
        assert!(resizer.begin(p(from)));
        resizer.drag_to(p(to));
        resizer.end();
        assert!(!resizer.is_dragging());
        resizer.area
    }

    #[test]
    fn corners_edges_and_the_inside_do_what_they_look_like() {
        for (from, to, expected) in [
            ((100, 100), (60, 80), sides(60, 80, 500, 400)),
            ((500, 400), (550, 430), sides(100, 100, 550, 430)),
            ((498, 250), (448, 700), sides(100, 100, 450, 400)),
            ((300, 100), (10, 150), sides(100, 150, 500, 400)),
            ((300, 250), (330, 240), Rect::new(130, 90, 400, 300)),
        ] {
            assert_eq!(drag(AREA, from, to), expected);
        }
    }

    #[test]
    fn it_stays_on_the_screen_and_never_turns_inside_out() {
        assert_eq!(drag(AREA, (300, 250), (9000, 9000)), Rect::new(1520, 780, 400, 300));
        assert_eq!(drag(AREA, (100, 100), (-50, -50)), sides(0, 0, 500, 400));
        assert_eq!(drag(AREA, (100, 100), (900, 900)), Rect::new(484, 384, 16, 16));
        assert_eq!(Resizer::new(Rect::new(-8, -8, 1936, 1096), SCREEN, 22).area, SCREEN);
        assert_eq!(drag(Rect::new(100, 100, 12, 11), (111, 110), (90, 90)), Rect::new(100, 100, 12, 11));
    }

    #[test]
    fn anything_else_is_outside_and_keys_move_by_a_pixel() {
        let mut resizer = Resizer::new(AREA, SCREEN, 22);
        assert!(!resizer.begin(p((700, 700))) && !resizer.is_dragging());
        assert_eq!(Resizer::new(Rect::new(100, 100, 20, 20), SCREEN, 22).grip_at(p((110, 110))), INSIDE);
        resizer.nudge(-1, 0, false);
        assert_eq!(resizer.area, Rect::new(99, 100, 400, 300));
        resizer.nudge(-1, 0, true);
        assert_eq!(resizer.area, Rect::new(99, 100, 399, 300));
    }

    #[test]
    fn a_click_takes_the_window_and_a_drag_the_area() {
        let (window, dragged) = (Rect::new(25, 40, 800, 600), Rect::new(100, 120, 640, 360));
        assert_eq!((choose(None, window), choose(Some(dragged), window)), (Some(window), Some(dragged)));
        assert_eq!((choose(None, Rect::EMPTY), choose(Some(Rect::new(0, 0, 10, 50)), window)), (None, None));
    }

    #[test]
    fn a_whole_screen_can_be_dragged() {
        let screens = [SCREEN, Rect::new(1920, 0, 1280, 720)];
        assert_eq!(reach_edges(Rect::new(0, 0, 1919, 1079), p((1919, 1079)), &screens), SCREEN);
        assert_eq!(reach_edges(Rect::new(0, 0, 1919, 500), p((1919, 500)), &screens), Rect::new(0, 0, 1920, 500));
        // Dragged from there to the left: the right side is where it was put.
        let left = Rect::new(100, 0, 1819, 500);
        assert_eq!(reach_edges(left, p((100, 500)), &screens), left);
    }
}
