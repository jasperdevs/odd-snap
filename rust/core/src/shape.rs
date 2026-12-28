//! What is inside of an outline, and how a line covers the pixels.

use crate::geometry::{Point, Rect};

pub type P = (f32, f32);

pub fn figure(points: &[Point]) -> Vec<P> {
    points.iter().map(|p| (p.x as f32, p.y as f32)).collect()
}

/// From the first to the last point in both directions, as wide as the distance between them.
pub fn bounds(points: &[Point]) -> Option<Rect> {
    Some(Rect::edges(
        points.iter().map(|p| p.x).min()?,
        points.iter().map(|p| p.y).min()?,
        points.iter().map(|p| p.x).max()?,
        points.iter().map(|p| p.y).max()?,
    ))
}

/// The pixels of one row whose middle is inside: from the first of each pair, up to but without the second.
pub fn spans(figures: &[Vec<P>], y: f32, even_odd: bool, into: &mut Vec<(i32, i32)>) {
    into.clear();
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for figure in figures {
        for (i, &a) in figure.iter().enumerate() {
            let b = figure[(i + 1) % figure.len()];
            if (a.1 <= y) != (b.1 <= y) {
                crossings.push((a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1), if a.1 < b.1 { 1 } else { -1 }));
            }
        }
    }
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut winding = 0;
    for pair in crossings.windows(2) {
        winding += if even_odd { 1 } else { pair[0].1 };
        let inside = if even_odd { winding % 2 != 0 } else { winding != 0 };
        let (from, to) = ((pair[0].0 - 0.5).ceil() as i32, (pair[1].0 - 0.5).ceil() as i32);
        if inside && from < to {
            into.push((from, to));
        }
    }
}

/// How much of each pixel in `area` a line covers, row by row.
pub fn line_mask(points: &[Point], closed: bool, width: f32, area: Rect) -> Vec<u8> {
    let mut mask = vec![0u8; area.w as usize * area.h as usize];
    let points = figure(points);
    let reach = width / 2.0 + 0.5;
    let count = if closed { points.len() } else { points.len().saturating_sub(1) };
    for i in 0..count {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let rows = (a.1.min(b.1) - reach).floor() as i32..=(a.1.max(b.1) + reach).ceil() as i32;
        for y in (*rows.start()).max(area.y)..=(*rows.end()).min(area.bottom() - 1) {
            let py = y as f32 + 0.5;
            let (mut left, mut right) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
            if dy.abs() > 0.01 {
                // Only close to where the line is in this row, or a long one would take too long.
                let (middle, beside) = (a.0 + (py - a.1) * dx / dy, reach * length / dy.abs());
                (left, right) = (left.max(middle - beside), right.min(middle + beside));
            }
            for x in (left.floor() as i32 - 1).max(area.x)..=(right.ceil() as i32 + 1).min(area.right() - 1) {
                let (px, py) = (x as f32 + 0.5 - a.0, py - a.1);
                let along = if length > 0.0 { ((px * dx + py * dy) / (length * length)).clamp(0.0, 1.0) } else { 0.0 };
                let distance = (px - along * dx).hypot(py - along * dy);
                let cover = ((reach - distance).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let at = &mut mask[((y - area.y) * area.w + x - area.x) as usize];
                *at = (*at).max(cover);
            }
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_its_width_everywhere() {
        let area = Rect::new(0, 0, 100, 100);
        let covered = |a: Point, b: Point| -> f32 {
            line_mask(&[a, b], false, 4.0, area).iter().map(|v| f32::from(*v) / 255.0).sum()
        };
        let round_ends = std::f32::consts::PI * 4.0;
        for (a, b) in [((10, 50), (90, 50)), ((50, 10), (50, 90)), ((10, 20), (90, 80)), ((10, 48), (90, 52))] {
            let length = ((b.0 - a.0) as f32).hypot((b.1 - a.1) as f32);
            let sum = covered(Point { x: a.0, y: a.1 }, Point { x: b.0, y: b.1 });
            assert!((sum - length * 4.0 - round_ends).abs() < 4.0, "{a:?} {b:?} {sum}");
        }
    }
}
