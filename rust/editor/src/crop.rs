//! Choosing what stays of a picture. All areas are in pixels of the picture itself.

use oddsnap_core::area::{Resizer, BOTTOM, INSIDE, LEFT, RIGHT, TOP};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_drawing::drawing::box_between;

/// How wide something is for how high it is.
pub type Ratio = (i32, i32);

#[derive(Default)]
pub struct Crop {
    pub ratio: Option<Ratio>,
    /// It can still be changed before it is used. Otherwise letting go of the button crops.
    pub stays: bool,
    from: Option<Point>,
    pub area: Rect,
    resizer: Option<Resizer>,
}

impl Crop {
    pub fn is_dragging(&self) -> bool {
        self.from.is_some() || self.resizer.as_ref().is_some_and(Resizer::is_dragging)
    }

    /// Whether it waits for an answer.
    pub fn is_adjusted(&self) -> bool {
        self.resizer.is_some()
    }

    pub fn forget(&mut self) {
        (self.from, self.area, self.resizer) = (None, Rect::EMPTY, None);
    }

    /// `reach` is how large a handle is.
    pub fn press(&mut self, p: Point, limits: Rect, reach: i32) {
        if self.resizer.is_some() {
            let mut resizer = Resizer::new(self.area, limits, reach);
            if resizer.begin(p) {
                self.resizer = Some(resizer);
                return;
            }
        }
        self.forget();
        self.from = Some(p);
    }

    pub fn grip_at(&self, p: Point, limits: Rect, reach: i32) -> u8 {
        match &self.resizer {
            Some(resizer) => resizer.grip().unwrap_or_else(|| Resizer::new(self.area, limits, reach).grip_at(p)),
            None => 0,
        }
    }

    pub fn drag(&mut self, p: Point, square: bool, limits: Rect) {
        let ratio = if square { Some((1, 1)) } else { self.ratio };
        if let Some(from) = self.from {
            self.area = match ratio {
                Some((1, 1)) | None => box_between(from, p, ratio.is_some()),
                Some(ratio) => {
                    let grip = if p.x < from.x { LEFT } else { RIGHT } | if p.y < from.y { TOP } else { BOTTOM };
                    in_ratio(Rect::between(from, p), grip, ratio, limits)
                }
            }
            .intersect(limits);
        } else if let Some(resizer) = &mut self.resizer {
            resizer.drag_to(p);
            let grip = resizer.grip().unwrap_or(0);
            self.area = match ratio {
                Some(ratio) if grip != INSIDE && grip != 0 => in_ratio(resizer.area, grip, ratio, limits),
                _ => resizer.area,
            };
        }
    }

    /// Returns what to keep when that is decided.
    pub fn release(&mut self, limits: Rect, reach: i32) -> Option<Rect> {
        if self.resizer.is_some() {
            self.resizer = Some(Resizer::new(self.area, limits, reach));
            return None;
        }
        self.from.take()?;
        let is_useful = self.area.w > 3 && self.area.h > 3 && self.area != limits;
        if !is_useful {
            self.forget();
        } else if self.stays {
            self.resizer = Some(Resizer::new(self.area, limits, reach));
        } else {
            return self.take();
        }
        None
    }

    pub fn take(&mut self) -> Option<Rect> {
        let area = self.area;
        self.forget();
        (!area.is_empty()).then_some(area)
    }

    pub fn nudge(&mut self, x: i32, y: i32, resize: bool, limits: Rect) {
        if let Some(resizer) = &mut self.resizer {
            *resizer = Resizer::new(self.area, limits, 1);
            resizer.nudge(x, y, resize);
            self.area = match self.ratio {
                Some(ratio) if resize => in_ratio(resizer.area, if x != 0 { RIGHT } else { BOTTOM }, ratio, limits),
                _ => resizer.area,
            };
        }
    }
}

/// The same area in a ratio. The sides that are not held stay where they are.
fn in_ratio(area: Rect, grip: u8, (w, h): Ratio, limits: Rect) -> Rect {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let (is_side, is_top) = (grip & (LEFT | RIGHT) != 0, grip & (TOP | BOTTOM) != 0);
    let wide = match (is_side, is_top) {
        (true, true) => f64::from(area.w).max(f64::from(area.h) * w / h),
        (true, false) => f64::from(area.w),
        _ => f64::from(area.h) * w / h,
    };
    // As large as there is room for in that direction.
    let room_x = if grip & LEFT != 0 { area.right() - limits.x } else { limits.right() - area.x };
    let room_y = if grip & TOP != 0 { area.bottom() - limits.y } else { limits.bottom() - area.y };
    let wide = wide.min(f64::from(room_x)).min(f64::from(room_y) * w / h);
    let (wide, high) = ((wide.round() as i32).max(1), ((wide * h / w).round() as i32).max(1));
    let x = if grip & LEFT != 0 { area.right() - wide } else { area.x };
    let y = if grip & TOP != 0 { area.bottom() - high } else { area.y };
    Rect::new(x, y, wide, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rect = Rect { x: 0, y: 0, w: 400, h: 300 };

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn letting_go_crops() {
        let mut crop = Crop::default();
        crop.press(p(10, 10), ALL, 20);
        crop.drag(p(110, 60), false, ALL);
        assert!(crop.is_dragging());
        assert_eq!(crop.release(ALL, 20), Some(Rect::new(10, 10, 100, 50)));
        crop.press(p(10, 10), ALL, 20);
        crop.drag(p(12, 60), false, ALL);
        assert_eq!((crop.release(ALL, 20), crop.area), (None, Rect::EMPTY));
        crop.press(p(-5, -5), ALL, 20);
        crop.drag(p(900, 900), false, ALL);
        assert_eq!(crop.release(ALL, 20), None);
        crop.press(p(50, 50), ALL, 20);
        crop.drag(p(100, 70), true, ALL);
        assert_eq!(crop.area.w, crop.area.h);
    }

    #[test]
    fn it_can_stay_and_keep_its_ratio() {
        let mut crop = Crop { ratio: Some((16, 9)), stays: true, ..Crop::default() };
        crop.press(p(300, 200), ALL, 20);
        crop.drag(p(140, 190), false, ALL);
        assert_eq!(crop.area, Rect::new(140, 110, 160, 90));
        assert_eq!(crop.release(ALL, 20), None);
        assert!(crop.is_adjusted() && !crop.is_dragging());
        crop.press(p(140, 110), ALL, 20);
        crop.drag(p(-900, 110), false, ALL);
        assert_eq!((crop.area.x, crop.area.right(), crop.area.bottom()), (0, 300, 200));
        crop.release(ALL, 20);
        crop.press(p(100, 100), ALL, 20);
        crop.drag(p(900, 100), false, ALL);
        assert_eq!(crop.area.right(), 400);
        crop.release(ALL, 20);
        crop.nudge(-3, 0, false, ALL);
        assert_eq!(crop.area.right(), 397);
        assert!(crop.take().is_some() && !crop.is_adjusted());
    }
}
