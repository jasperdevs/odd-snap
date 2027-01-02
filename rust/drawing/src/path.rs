//! Lines, curves and outlines as many short straight pieces, and how points of the mouse become smooth.

use oddsnap_core::geometry::Point;
pub use oddsnap_core::shape::P;

/// How far the straight pieces may be from the real curve, in pixels.
const EXACT: f32 = 0.03;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    pub points: Vec<P>,
    pub closed: bool,
}

impl Figure {
    pub fn open(points: Vec<P>) -> Self {
        Self { points, closed: false }
    }

    pub fn closed(points: Vec<P>) -> Self {
        Self { points, closed: true }
    }
}

pub fn point(p: Point) -> P {
    (p.x as f32, p.y as f32)
}

pub fn whole(p: P) -> Point {
    Point { x: p.0.round_ties_even() as i32, y: p.1.round_ties_even() as i32 }
}

pub fn distance(a: P, b: P) -> f32 {
    ((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)).sqrt()
}

pub fn length(points: &[P]) -> f32 {
    points.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

pub fn round_rect(area: (f32, f32, f32, f32), radius: f32) -> Figure {
    let (x, y, w, h) = area;
    let radius = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let steps = arc_steps(radius) / 4 + 1;
    let mut points = Vec::with_capacity((steps + 1) * 4);
    for (corner, middle) in [(x + radius, y + radius), (x + w - radius, y + radius), (x + w - radius, y + h - radius), (x + radius, y + h - radius)].into_iter().enumerate() {
        for i in 0..=steps {
            let angle = (corner as f32 + 2.0 + i as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            points.push((middle.0 + angle.cos() * radius, middle.1 + angle.sin() * radius));
        }
    }
    Figure::closed(points)
}

pub fn ellipse(area: (f32, f32, f32, f32)) -> Figure {
    let (rx, ry) = (area.2 / 2.0, area.3 / 2.0);
    let steps = arc_steps(rx.max(ry));
    Figure::closed(
        (0..steps)
            .map(|i| {
                let angle = i as f32 / steps as f32 * std::f32::consts::TAU;
                (area.0 + rx + angle.cos() * rx, area.1 + ry + angle.sin() * ry)
            })
            .collect(),
    )
}

fn arc_steps(radius: f32) -> usize {
    if radius < 0.1 {
        return 8;
    }
    let step = 2.0 * (1.0 - EXACT / radius).max(0.0).acos();
    ((std::f32::consts::TAU / step).ceil() as usize).clamp(8, 2000)
}

/// Adds everything after the first point.
pub fn bezier(from: P, a: P, b: P, to: P, into: &mut Vec<P>) {
    let bend = |p: P, q: P, r: P| (p.0 - 2.0 * q.0 + r.0).hypot(p.1 - 2.0 * q.1 + r.1);
    let steps = ((0.75 * bend(from, a, b).max(bend(a, b, to)) / EXACT).sqrt().ceil() as i32).clamp(1, 200);
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        into.push((k0 * from.0 + k1 * a.0 + k2 * b.0 + k3 * to.0, k0 * from.1 + k1 * a.1 + k2 * b.1 + k3 * to.1));
    }
    into.push(to);
}

/// A curve through all points, as GDI+ draws it.
pub fn curve(points: &[P], tension: f32) -> Vec<P> {
    let Some(&first) = points.first() else { return Vec::new() };
    let reach = tension / 3.0;
    // How far the curve goes on in the direction it has at a point.
    let towards = |i: usize| {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(points.len() - 1)]);
        ((b.0 - a.0) * reach, (b.1 - a.1) * reach)
    };
    let mut all = vec![first];
    for i in 1..points.len() {
        let (from, to, out, back) = (points[i - 1], points[i], towards(i - 1), towards(i));
        bezier(from, (from.0 + out.0, from.1 + out.1), (to.0 - back.0, to.1 - back.1), to, &mut all);
    }
    all
}

/// Leaves out points that hardly change the line.
pub fn simplify(points: &[Point], most: f32) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut kept = vec![false; points.len()];
    (kept[0], kept[points.len() - 1]) = (true, true);
    let mut parts = vec![(0, points.len() - 1)];
    while let Some((start, end)) = parts.pop() {
        let (a, b) = (point(points[start]), point(points[end]));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let size = dx * dx + dy * dy;
        let (mut farthest, mut index) = (0f32, start);
        for (i, p) in points.iter().enumerate().take(end).skip(start + 1) {
            let p = point(*p);
            let along = if size < 0.001 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / size).clamp(0.0, 1.0) };
            let away = distance(p, (a.0 + along * dx, a.1 + along * dy));
            if away > farthest {
                (farthest, index) = (away, i);
            }
        }
        if farthest > most {
            kept[index] = true;
            parts.push((start, index));
            parts.push((index, end));
        }
    }
    points.iter().zip(kept).filter(|(_, kept)| *kept).map(|(p, _)| *p).collect()
}

/// Points of a stroke that are made simpler together.
const PART: usize = 64;

/// A stroke that gets longer stays as it is, except for its last part. Together, any new point can change all of it.
fn simplify_in_parts(points: &[Point], most: f32) -> Vec<Point> {
    let mut all: Vec<Point> = Vec::new();
    for start in (0..points.len().max(2) - 1).step_by(PART) {
        // Each starts with the last point of the one before.
        all.pop();
        all.extend(simplify(&points[start..points.len().min(start + PART + 1)], most));
    }
    all
}

/// Each point moves a little towards the ones beside it.
pub fn smooth(points: &[Point], least: f32) -> Vec<P> {
    let mut apart: Vec<P> = Vec::with_capacity(points.len());
    for p in points.iter().map(|p| point(*p)) {
        if apart.last().is_none_or(|last| (p.0 - last.0) * (p.0 - last.0) + (p.1 - last.1) * (p.1 - last.1) >= least * least) {
            apart.push(p);
        }
    }
    if apart.len() < 4 {
        return apart;
    }
    let mut all = vec![apart[0]];
    all.extend(apart.windows(3).map(|p| ((p[0].0 + p[1].0 * 2.0 + p[2].0) / 4.0, (p[0].1 + p[1].1 * 2.0 + p[2].1) / 4.0)));
    all.push(apart[apart.len() - 1]);
    all
}

/// The middle of a pen stroke.
pub fn freehand(points: &[Point], exact: bool) -> Vec<P> {
    if exact {
        return points.iter().map(|p| point(*p)).collect();
    }
    let smoothed = smooth(&simplify_in_parts(points, 2.0), 0.8);
    match smoothed.len() {
        0 | 1 => Vec::new(),
        2 | 3 => smoothed,
        _ => curve(&smoothed, 0.35),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_goes_where_gdi_plus_draws_it() {
        // The third piece of the path that GDI+ makes of these points starts at 90,90 and has 75,120 and 15,165 beside it.
        let all = curve(&[(0.0, 0.0), (90.0, 0.0), (90.0, 90.0), (0.0, 180.0)], 0.5);
        let mut last = vec![(90.0, 90.0)];
        bezier((90.0, 90.0), (75.0, 120.0), (15.0, 165.0), (0.0, 180.0), &mut last);
        assert_eq!(all[all.len() - last.len()..], last);
    }

    #[test]
    fn simple_lines_keep_only_their_ends_and_corners() {
        let line: Vec<Point> = (0..50).map(|x| Point { x, y: x / 20 }).chain((0..50).map(|y| Point { x: 50, y })).collect();
        assert_eq!(simplify(&line, 2.5), [line[0], line[50], line[99]]);
    }

    #[test]
    fn a_longer_stroke_keeps_what_was_drawn_before() {
        let at = |i: i32| Point { x: 400 + ((i as f32 / 40.0).cos() * 300.0) as i32, y: 300 + ((i as f32 / 23.0).sin() * 200.0) as i32 };
        let points: Vec<Point> = (0..1000).map(at).collect();
        assert_eq!([0, 1, 2].map(|n| simplify_in_parts(&points[..n], 2.0)), [0, 1, 2].map(|n| points[..n].to_vec()));
        for n in [PART, PART + 1, PART + 2, 500, 999] {
            let (shorter, longer) = (simplify_in_parts(&points[..n], 2.0), simplify_in_parts(&points, 2.0));
            let same = shorter.iter().zip(&longer).take_while(|(a, b)| a == b).count();
            let ends = points.iter().position(|p| *p == shorter[same - 1]).unwrap();
            assert!(ends + PART + 1 >= n, "{ends} of {n}");
            // No point is far from the line.
            let is_near = |p: &Point| longer.windows(2).any(|pair| {
                let (p, a, b) = (point(*p), point(pair[0]), point(pair[1]));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let along = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0.0, 1.0);
                distance(p, (a.0 + along * dx, a.1 + along * dy)) <= 2.0
            });
            assert!(points.iter().all(is_near));
        }
    }
}
