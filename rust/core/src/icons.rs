//! Fluent icons from their outlines, smoothed like WPF does it: eight by eight points in every pixel.

use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &str = include_str!("../data/icons.tsv");
const GRID: f32 = 20.0;
const POINTS: usize = 8;

pub fn outline(id: &str, filled: bool) -> Option<&'static str> {
    DATA.lines().find_map(|line| {
        let mut parts = line.split('\t');
        (parts.next()? == id).then_some(())?;
        let regular = parts.next()?;
        if filled { parts.next() } else { Some(regular) }
    })
}

/// How much of each pixel an icon of the system covers, from its name, whether it is filled, and its size. None when the
/// system has nothing like it.
pub type SystemIcon = fn(&str, bool, i32) -> Option<Vec<u8>>;

static SYSTEM: OnceLock<SystemIcon> = OnceLock::new();

/// From now on icons are those of the system where it has them. A Mac wants that.
pub fn use_system(icon: SystemIcon) {
    SYSTEM.get_or_init(|| icon);
}

#[derive(Default)]
pub struct IconCache(HashMap<(String, bool, i32), Vec<u8>>);

impl IconCache {
    /// How much of each pixel the icon covers, row by row.
    pub fn get(&mut self, id: &str, filled: bool, size: i32) -> &[u8] {
        self.0
            .entry((id.to_owned(), filled, size))
            .or_insert_with(|| {
                let of_system = SYSTEM.get().and_then(|icon| icon(id, filled, size.max(1)));
                of_system.unwrap_or_else(|| render(outline(id, filled).unwrap_or(""), size.max(1) as usize))
            })
    }
}

/// The arrows of a menu row that opens more, for `render`.
pub const TO_RIGHT: &str = "F1M8 5.3 8.7 4.6 14.1 10 8.7 15.4 8 14.7 12.7 10Z";
pub const TO_LEFT: &str = "F1M12 5.3 11.3 4.6 5.9 10 11.3 15.4 12 14.7 7.3 10Z";

pub fn render(path: &str, size: usize) -> Vec<u8> {
    render_on(path, GRID, size)
}

/// For an outline on a square of another size.
pub fn render_on(path: &str, grid: f32, size: usize) -> Vec<u8> {
    let (even_odd, path) = match path.strip_prefix("F1") {
        Some(rest) => (false, rest),
        None => (true, path.strip_prefix("F0").unwrap_or(path)),
    };
    let detail = size * POINTS;
    let figures = flatten(path, detail as f32 / grid);
    let mut inside = vec![0u16; size * size];
    let mut spans = Vec::new();
    for line in 0..detail {
        crate::shape::spans(&figures, line as f32 + 0.5, even_odd, &mut spans);
        for (from, to) in &spans {
            for x in (*from).clamp(0, detail as i32)..(*to).clamp(0, detail as i32) {
                inside[line / POINTS * size + x as usize / POINTS] += 1;
            }
        }
    }
    let whole = (POINTS * POINTS) as u16;
    inside.into_iter().map(|n| ((u32::from(n) * 255 + u32::from(whole) / 2) / u32::from(whole)) as u8).collect()
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        while self.text.get(self.at).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.at += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.text.get(self.at)?;
        c.is_ascii_alphabetic().then(|| {
            self.at += 1;
            c
        })
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.at;
        let (mut dot, mut exponent) = (false, false);
        while let Some(&c) = self.text.get(self.at) {
            match c {
                b'0'..=b'9' => {}
                b'-' | b'+' if self.at == start || matches!(self.text[self.at - 1], b'e' | b'E') => {}
                b'.' if !dot && !exponent => dot = true,
                b'e' | b'E' if self.at > start && !exponent => exponent = true,
                _ => break,
            }
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// In an arc, "01.5" can be the two flags 0 and 1 and then the number .5.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.text.get(self.at)?;
        self.at += 1;
        Some(c == b'1')
    }
}

use crate::shape::P;

fn flatten(path: &str, scale: f32) -> Vec<Vec<P>> {
    let mut r = Reader { text: path.as_bytes(), at: 0 };
    let mut figures: Vec<Vec<P>> = Vec::new();
    let (mut now, mut start, mut control): (P, P, P) = Default::default();
    let mut command = b' ';
    // Fine enough that no corner is seen.
    let steps = 12;
    loop {
        if let Some(c) = r.command() {
            command = c;
            if matches!(c, b'Z' | b'z') {
                now = start;
                continue;
            }
        }
        r.skip();
        if r.at >= r.text.len() {
            break;
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { now } else { (0.0, 0.0) };
        let point = |r: &mut Reader| Some((base.0 + r.number()?, base.1 + r.number()?));
        let before = now;
        let done = (|| {
            match command.to_ascii_uppercase() {
                b'M' => {
                    now = point(&mut r)?;
                    start = now;
                    figures.push(vec![now]);
                    command = if relative { b'l' } else { b'L' };
                }
                b'L' => now = point(&mut r)?,
                b'H' => now.0 = base.0 + r.number()?,
                b'V' => now.1 = base.1 + r.number()?,
                b'C' | b'S' => {
                    let a = if command.eq_ignore_ascii_case(&b'C') {
                        point(&mut r)?
                    } else {
                        (2.0 * now.0 - control.0, 2.0 * now.1 - control.1)
                    };
                    let (b, end) = (point(&mut r)?, point(&mut r)?);
                    cubic(figures.last_mut()?, before, a, b, end, steps);
                    (control, now) = (b, end);
                    return Some(());
                }
                b'Q' => {
                    let (c, end) = (point(&mut r)?, point(&mut r)?);
                    let third = |p: P| (p.0 + (c.0 - p.0) * 2.0 / 3.0, p.1 + (c.1 - p.1) * 2.0 / 3.0);
                    cubic(figures.last_mut()?, before, third(before), third(end), end, steps);
                    now = end;
                }
                b'A' => {
                    let (rx, ry, turn) = (r.number()?, r.number()?, r.number()?);
                    let (large, sweep) = (r.flag()?, r.flag()?);
                    let end = point(&mut r)?;
                    arc(figures.last_mut()?, before, (rx, ry), turn.to_radians(), large, sweep, end, steps * 2);
                    now = end;
                }
                _ => return None,
            }
            control = now;
            let figure = figures.last_mut()?;
            if figure.last() != Some(&now) {
                figure.push(now);
            }
            Some(())
        })();
        if done.is_none() {
            break; // not an outline that can be read any further
        }
    }
    for p in figures.iter_mut().flatten() {
        *p = (p.0 * scale, p.1 * scale);
    }
    figures
}

fn cubic(to: &mut Vec<P>, from: P, a: P, b: P, end: P, steps: i32) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let mix = |f: f32, a: f32, b: f32, e: f32| u * u * u * f + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * e;
        to.push((mix(from.0, a.0, b.0, end.0), mix(from.1, a.1, b.1, end.1)));
    }
}

#[allow(clippy::too_many_arguments)]
fn arc(to: &mut Vec<P>, from: P, (rx, ry): P, turn: f32, large: bool, sweep: bool, end: P, steps: i32) {
    if rx == 0.0 || ry == 0.0 || from == end {
        to.push(end);
        return;
    }
    // From the end points to the center, as in the SVG standard.
    let (sin, cos) = turn.sin_cos();
    let (dx, dy) = ((from.0 - end.0) / 2.0, (from.1 - end.1) / 2.0);
    let (x, y) = (cos * dx + sin * dy, cos * dy - sin * dx);
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    let too_small = (x / rx).powi(2) + (y / ry).powi(2);
    if too_small > 1.0 {
        rx *= too_small.sqrt();
        ry *= too_small.sqrt();
    }
    let below = (rx * y).powi(2) + (ry * x).powi(2);
    let mut factor = (((rx * ry).powi(2) - below).max(0.0) / below).sqrt();
    if large == sweep {
        factor = -factor;
    }
    let (cx, cy) = (factor * rx * y / ry, -factor * ry * x / rx);
    let first = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut angle = ((-y - cy) / ry).atan2((-x - cx) / rx) - first;
    if sweep && angle < 0.0 {
        angle += std::f32::consts::TAU;
    } else if !sweep && angle > 0.0 {
        angle -= std::f32::consts::TAU;
    }
    let middle = ((from.0 + end.0) / 2.0, (from.1 + end.1) / 2.0);
    for i in 1..steps {
        let (s, c) = (first + angle * i as f32 / steps as f32).sin_cos();
        let (x, y) = (cx + rx * c, cy + ry * s);
        to.push((cos * x - sin * y + middle.0, sin * x + cos * y + middle.1));
    }
    to.push(end);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_can_be_read_and_is_not_empty() {
        for line in DATA.lines() {
            let mut parts = line.split('\t');
            let id = parts.next().unwrap();
            for path in parts.filter(|p| !p.is_empty()) {
                let covered: u32 = render(path, 20).iter().map(|v| u32::from(*v)).sum();
                assert!(covered > 255 * 8 && covered < 255 * 380, "{id}: {covered}");
            }
        }
    }

    #[test]
    fn shapes_cover_the_right_pixels() {
        let square = render("M5 5h10v10H5Z", 20);
        assert_eq!(square.iter().filter(|v| **v == 255).count(), 100);
        assert_eq!(square[5 * 20 + 5], 255);
        assert_eq!(square[4 * 20 + 5], 0);

        // A circle from two arcs.
        let circle: f32 = render("M2 10a8 8 0 1 1 16 0 8 8 0 1 1-16 0Z", 40).iter().map(|v| f32::from(*v) / 255.0).sum();
        assert!((circle / 4.0 - 64.0 * std::f32::consts::PI).abs() < 1.0, "{circle}");
        // The hole counts only without F1.
        let count = |p| render(p, 20).iter().filter(|v| **v == 255).count();
        assert_eq!(count("M0 0h10v10H0ZM2 2h4v4H2Z"), 84);
        assert_eq!(count("F1M0 0h10v10H0ZM2 2h4v4H2Z"), 100);
    }
}
