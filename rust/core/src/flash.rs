//! A short white flash over what was captured, like that of a camera.

use crate::geometry::Rect;

const STRENGTH: f64 = 0.18;
/// In milliseconds.
pub const LENGTH: f64 = 110.0;

/// Not when animations are off. A whole white screen is too much, also when it was dragged from corner to corner and
/// misses a pixel.
pub fn is_wanted(area: Rect, screens: &[Rect], animations: bool) -> bool {
    let close = area.grow(2);
    animations && !area.is_empty() && !screens.iter().any(|screen| close.intersect(*screen) == *screen)
}

/// How white it is, from 0 to 1: at once, then gone quickly at first and softly at the end. White looks stronger on a
/// screen where the system mixes light and not colors.
pub fn level(ms: f64, mixes_light: bool) -> f64 {
    let level = STRENGTH * (1.0 - ms / LENGTH).clamp(0.0, 1.0).powf(1.6);
    if mixes_light { level.powf(1.5) } else { level }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_and_never_the_whole_screen() {
        let screens = [Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1280, 720)];
        for (area, wanted) in [
            (Rect::new(100, 100, 300, 200), true),
            (Rect::new(0, 0, 1919, 1079), false),
            (Rect::new(0, 0, 1920, 1000), true),
            (Rect::new(0, 0, 3200, 1080), false),
            (Rect::EMPTY, false),
        ] {
            assert_eq!(is_wanted(area, &screens, true), wanted, "{area:?}");
            assert!(!is_wanted(area, &screens, false), "{area:?}");
        }
        assert_eq!((level(0.0, false), level(LENGTH, false), level(500.0, true)), (STRENGTH, 0.0, 0.0));
        assert!(level(30.0, false) > level(60.0, false) && level(30.0, true) < level(30.0, false));
    }
}
