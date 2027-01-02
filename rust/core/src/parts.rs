//! Parts of a window, such as panes, lists and buttons, so a capture can take one of them.

use crate::geometry::{Point, Rect};

/// A smaller one is a letter or an icon.
const SMALLEST: i32 = 16;
/// One this close to the one around it looks the same.
const SAME: i32 = 4;

/// `nested` are around one point, the largest first. Leaves out what is too small or nearly the same as the one around
/// it, and cuts each to what is inside of the window.
pub fn simplify(nested: &[Rect], window: Rect) -> Vec<Rect> {
    let mut parts = Vec::new();
    let mut around = window;
    for part in nested {
        let part = part.intersect(around);
        let gaps = [part.x - around.x, part.y - around.y, around.right() - part.right(), around.bottom() - part.bottom()];
        if part.w >= SMALLEST && part.h >= SMALLEST && gaps.iter().any(|gap| *gap >= SAME) {
            parts.push(part);
            around = part;
        }
    }
    parts
}

/// The part that is this many steps inside of the window, or the innermost there is. The window when the pointer is
/// over none of them.
pub fn part_at(parts: &[Rect], steps: usize, p: Point, window: Rect) -> Rect {
    parts.iter().take(steps).rev().find(|part| part.contains(p)).copied().unwrap_or(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect::new(100, 100, 800, 600);

    #[test]
    fn only_parts_that_can_be_told_apart() {
        let nested = [Rect::new(100, 100, 800, 600), Rect::new(102, 101, 797, 598), Rect::new(90, 140, 300, 700), Rect::new(120, 150, 100, 40), Rect::new(125, 155, 10, 10)];
        assert_eq!(simplify(&nested, WINDOW), [Rect::new(100, 140, 290, 560), Rect::new(120, 150, 100, 40)]);
    }

    #[test]
    fn steps_go_as_far_in_as_there_are_parts() {
        let parts = [Rect::new(100, 140, 290, 560), Rect::new(120, 150, 100, 40)];
        let p = |x, y| Point { x, y };
        assert_eq!(part_at(&parts, 1, p(130, 160), WINDOW), parts[0]);
        assert_eq!(part_at(&parts, 9, p(130, 160), WINDOW), parts[1]);
        assert_eq!(part_at(&parts, 9, p(300, 600), WINDOW), parts[0]);
        assert_eq!(part_at(&parts, 9, p(800, 600), WINDOW), WINDOW);
        assert_eq!(part_at(&parts, 0, p(130, 160), WINDOW), WINDOW);
    }
}
