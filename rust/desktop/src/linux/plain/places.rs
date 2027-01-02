//! Where things are on the monitors.

use oddsnap_core::geometry::Rect;

/// Which of the monitors a full screen window has to cover: the ones that reach furthest to the top, the bottom, the left
/// and the right, as `_NET_WM_FULLSCREEN_MONITORS` wants them. None when the window covers no monitor.
pub fn edges(monitors: &[Rect], area: Rect) -> Option<[u32; 4]> {
    let covered = || monitors.iter().enumerate().filter(move |(_, monitor)| area.intersect(**monitor) == **monitor && !monitor.is_empty());
    let furthest = |far: fn(&Rect) -> i32| covered().min_by_key(|(_, monitor)| far(monitor)).map(|(i, _)| i as u32);
    Some([furthest(|m| m.y)?, furthest(|m| -m.bottom())?, furthest(|m| m.x)?, furthest(|m| -m.right())?])
}

pub fn covered(monitors: &[Rect], area: Rect) -> usize {
    monitors.iter().filter(|monitor| area.intersect(**monitor) == **monitor).count()
}

/// Makes everything of a picture black that is on no monitor. `area` is where the picture is on the screen.
pub fn black_outside(pixels: &mut [u32], area: Rect, monitors: &[Rect]) {
    if monitors.iter().any(|monitor| area.intersect(*monitor) == area) {
        return;
    }
    for (row, y) in pixels.chunks_exact_mut(area.w.max(1) as usize).zip(area.y..) {
        let mut shown: Vec<(i32, i32)> = monitors.iter().filter(|m| y >= m.y && y < m.bottom()).map(|m| (m.x.max(area.x) - area.x, m.right().min(area.right()) - area.x)).collect();
        shown.retain(|(from, to)| from < to);
        shown.sort_unstable();
        let mut at = 0;
        for (from, to) in shown.into_iter().chain([(area.w, area.w)]) {
            if from > at {
                row[at as usize..from as usize].fill(0xFF00_0000);
            }
            at = at.max(to);
        }
    }
}

/// Puts a part of the screen into a picture of a larger part.
pub fn put(to: &mut [u32], area: Rect, from: &[u32], place: Rect) {
    let shown = area.intersect(place);
    for y in shown.y..shown.bottom() {
        let row = |at: Rect| ((y - at.y) * at.w + shown.x - at.x) as usize;
        let (start, source) = (row(area), row(place));
        to[start..start + shown.w as usize].copy_from_slice(&from[source..source + shown.w as usize]);
    }
}

/// The parts of a picture that are more than half solid, for a screen where nothing can be see-through. Rows that are the
/// same become one part.
pub fn solid_parts(pixels: &[u32], width: i32) -> Vec<Rect> {
    let mut done: Vec<Rect> = Vec::new();
    let mut last: Vec<Rect> = Vec::new();
    for (y, row) in pixels.chunks_exact(width.max(1) as usize).enumerate() {
        let mut now = Vec::new();
        let mut x = 0;
        for run in row.chunk_by(|a, b| a >> 31 == b >> 31) {
            let w = run.len() as i32;
            if run[0] >> 31 != 0 {
                now.push(Rect::new(x, y as i32, w, 1));
            }
            x += w;
        }
        if now.len() == last.len() && now.iter().zip(&last).all(|(now, last)| (now.x, now.w) == (last.x, last.w)) {
            last.iter_mut().for_each(|part| part.h += 1);
        } else {
            done.append(&mut last);
            last = now;
        }
    }
    done.append(&mut last);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: [Rect; 2] = [Rect::new(1920, 0, 2560, 1440), Rect::new(0, 200, 1920, 1080)];

    #[test]
    fn only_what_is_solid_is_a_part() {
        let (o, s) = (0x7F00_0000, 0x8000_0000);
        assert_eq!(solid_parts(&[o, s, o, s, s, s, s, s, s, s, o, s], 3), [Rect::new(1, 0, 1, 1), Rect::new(0, 1, 3, 2), Rect::new(0, 3, 1, 1), Rect::new(2, 3, 1, 1)]);
        assert!(solid_parts(&[o; 4], 2).is_empty());
    }

    #[test]
    fn the_capture_window_covers_the_outermost_monitors() {
        let all = Rect::edges(0, 0, 4480, 1440);
        assert_eq!(edges(&TWO, all), Some([0, 0, 1, 0]));
        assert_eq!(edges(&TWO, TWO[1]), Some([1, 1, 1, 1]));
        assert_eq!(edges(&TWO, Rect::new(0, 200, 500, 500)), None);
        assert_eq!([covered(&TWO, all), covered(&TWO, TWO[0]), covered(&TWO, Rect::new(5, 5, 5, 5))], [2, 1, 0]);
    }

    #[test]
    fn what_no_monitor_shows_is_black() {
        let area = Rect::new(1918, 198, 4, 4);
        let mut pixels = vec![7; 16];
        black_outside(&mut pixels, area, &TWO);
        let b = 0xFF00_0000;
        assert_eq!(pixels, [b, b, 7, 7, b, b, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7]);
        put(&mut pixels, area, &[1, 2, 3, 4], Rect::new(1917, 199, 2, 2));
        assert_eq!(pixels[4..9], [2, b, 7, 7, 4]);
    }
}
