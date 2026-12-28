//! Where things go. All sizes are in points, and the top left corner is 0.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// For languages that are written from right to left, in something this wide.
    pub fn turned(self, turn: bool, width: f64) -> Self {
        if turn { Self { x: width - self.x - self.w, ..self } } else { self }
    }
}

/// How high something is when it is this wide.
pub type Height<'a> = Box<dyn Fn(f64) -> f64 + 'a>;

/// A line of a group. What it has not is `None`.
#[derive(Default)]
pub struct Row<'a> {
    pub icon: Option<f64>,
    pub title: Option<Height<'a>>,
    pub description: Option<Height<'a>>,
    /// At the end of the line, next to each other.
    pub right: Vec<(f64, f64)>,
    /// Under the texts, as wide as the row.
    pub below: Vec<Height<'a>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Placed {
    pub icon: Area,
    pub title: Area,
    pub description: Area,
    pub right: Vec<Area>,
    pub below: Vec<Area>,
    pub height: f64,
}

/// The space at both ends of a row, also of the line between two.
pub const SIDE: f64 = 10.0;
const GAP: f64 = 8.0;
/// Texts that get less than this make the controls go below them.
const LEAST_TEXT: f64 = 140.0;
const LEAST_HEIGHT: f64 = 38.0;

pub fn row(row: &Row, width: f64, scale: f64, turn: bool) -> Placed {
    let (side, gap) = (SIDE * scale, GAP * scale);
    let start = side + row.icon.map_or(0.0, |icon| icon + 10.0 * scale);
    let end = width - side;
    let wide: f64 = row.right.iter().map(|(w, _)| w + gap).sum();
    let has_text = row.title.is_some() || row.description.is_some();
    let is_beside = !has_text || end - wide - start >= LEAST_TEXT * scale;
    let room = (if is_beside { end - wide } else { end } - start).max(1.0);

    let high = |text: &Option<Height>| text.as_ref().map_or(0.0, |height| height(room).ceil());
    let (title, description) = (high(&row.title), high(&row.description));
    let between = if title > 0.0 && description > 0.0 { 1.0 } else { 0.0 };
    let texts = title + between + description;
    let tallest = row.right.iter().map(|(_, h)| *h).fold(row.icon.unwrap_or(0.0), f64::max);
    let beside = if is_beside { tallest } else { row.icon.unwrap_or(0.0) };
    let padding = 8.0 * scale;
    let first = texts.max(beside).max(if row.below.is_empty() { LEAST_HEIGHT * scale - 2.0 * padding } else { 0.0 });

    let middle = padding + first / 2.0;
    let mut placed = Placed {
        icon: row.icon.map_or(Area::default(), |icon| Area::new(side, (middle - icon / 2.0).round(), icon, icon)),
        title: Area::new(start, (middle - texts / 2.0).round(), room, title),
        description: Area::new(start, (middle - texts / 2.0).round() + title + between, room, description),
        ..Placed::default()
    };
    let mut y = padding + first;
    if is_beside {
        let mut x = end - wide + gap;
        for (w, h) in &row.right {
            placed.right.push(Area::new(x, (middle - h / 2.0).round(), *w, *h));
            x += w + gap;
        }
    } else {
        y += gap;
        // From the end of the line again: in a very narrow window each gets its own.
        let mut x = end;
        let mut line = 0.0f64;
        for (w, h) in row.right.iter().rev() {
            if x < end && x - w < side {
                y += line + gap;
                (x, line) = (end, 0.0);
            }
            placed.right.insert(0, Area::new((x - w).max(side), y, w.min(end - side), *h));
            x -= w + gap;
            line = line.max(*h);
        }
        y += line;
    }
    for height in &row.below {
        y += if y > padding { gap } else { 0.0 };
        let high = height(end - side).ceil();
        placed.below.push(Area::new(side, y, end - side, high));
        y += high;
    }
    placed.height = y + padding;
    for area in [&mut placed.icon, &mut placed.title, &mut placed.description].into_iter().chain(&mut placed.right).chain(&mut placed.below) {
        *area = area.turned(turn, width);
    }
    placed
}

/// As many of the same size next to each other as fit, and how high all of them are.
pub fn grid(count: usize, width: f64, least: f64, height: f64, gap: f64, turn: bool) -> (Vec<Area>, f64) {
    let columns = (((width + gap) / (least + gap)).floor() as usize).max(1);
    let wide = (width - gap * (columns - 1) as f64) / columns as f64;
    let at = |n: usize| Area::new((n % columns) as f64 * (wide + gap), (n / columns) as f64 * (height + gap), wide, height).turned(turn, width);
    let rows = count.div_ceil(columns);
    ((0..count).map(at).collect(), rows as f64 * height + rows.saturating_sub(1) as f64 * gap)
}

/// What is under each other. The one that grows takes what is left of `room`, or gives what is missing.
pub fn column(heights: &[f64], gaps: &[f64], grows: Option<usize>, room: f64) -> (Vec<(f64, f64)>, f64) {
    let all: f64 = heights.iter().chain(gaps).sum();
    let mut y = 0.0;
    let places = heights.iter().enumerate().map(|(n, height)| {
        let height = if grows == Some(n) { (height + room - all).max(40.0) } else { *height };
        let at = (y, height);
        y += height + gaps.get(n).copied().unwrap_or(0.0);
        at
    });
    (places.collect(), y)
}

/// Less than the scale of the user when a window would be higher than its screen, but never less than normal. `height` is
/// that of a window with the normal scale.
pub fn scale_that_fits(wanted: f64, height: f64, free: f64) -> f64 {
    const AROUND: f64 = 56.0;
    if wanted > 1.0 { ((free - AROUND) / height.max(1.0)).clamp(1.0, wanted) } else { wanted }
}

/// The window with another size for everything in it: around the same middle, and not outside of the screen.
pub fn grown(now: Area, by: f64, least: (f64, f64), free: Area) -> Area {
    let side = |start: f64, size: f64, least: f64, from: f64, room: f64| {
        let new = (size * by).round().max(least).min(room);
        ((start + (size - new) / 2.0).round().clamp(from, from + room - new), new)
    };
    let ((x, w), (y, h)) = (side(now.x, now.w, least.0, free.x, free.w), side(now.y, now.h, least.1, free.y, free.h));
    Area { x, y, w, h }
}

/// How large the settings are at first on a screen with this much room.
pub fn first_size(free: (f64, f64), scale: f64) -> (f64, f64) {
    const WIDTH: f64 = 820.0;
    let height = (free.1 * 0.75).clamp(480.0, 634.0);
    ((WIDTH * scale).min(free.0 - 24.0), (height * scale).min(free.1 - 24.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fit_on_the_screen() {
        assert_eq!(scale_that_fits(1.4, 400.0, 1040.0), 1.4);
        assert_eq!(scale_that_fits(1.4, 600.0, 776.0), 1.2);
        assert_eq!(scale_that_fits(1.4, 600.0, 500.0), 1.0);
        assert_eq!(scale_that_fits(0.8, 2000.0, 700.0), 0.8);
        assert_eq!(first_size((1920.0, 1040.0), 1.0), (820.0, 634.0));
        assert_eq!(first_size((1280.0, 680.0), 1.0), (820.0, 510.0));
        assert_eq!(first_size((1024.0, 600.0), 1.4), (1000.0, 576.0));
    }

    #[test]
    fn a_window_grows_around_its_middle() {
        let free = Area::new(0.0, 50.0, 1000.0, 700.0);
        assert_eq!(grown(Area::new(200.0, 200.0, 400.0, 300.0), 1.5, (0.0, 0.0), free), Area::new(100.0, 125.0, 600.0, 450.0));
        assert_eq!(grown(Area::new(600.0, 50.0, 400.0, 300.0), 1.5, (0.0, 0.0), free), Area::new(400.0, 50.0, 600.0, 450.0));
        assert_eq!(grown(Area::new(100.0, 100.0, 800.0, 600.0), 2.0, (0.0, 0.0), free), free);
        assert_eq!(grown(Area::new(300.0, 300.0, 400.0, 200.0), 0.5, (300.0, 150.0), free), Area::new(350.0, 325.0, 300.0, 150.0));
    }

    fn text(letters: f64) -> Option<Height<'static>> {
        Some(Box::new(move |width| (letters * 7.0 / width).ceil() * 16.0))
    }

    #[test]
    fn a_row_has_its_control_at_the_end() {
        let one = Row { icon: Some(20.0), title: text(10.0), right: vec![(26.0, 16.0)], ..Row::default() };
        let placed = row(&one, 400.0, 1.0, false);
        assert_eq!((placed.icon, placed.right[0]), (Area::new(10.0, 9.0, 20.0, 20.0), Area::new(364.0, 11.0, 26.0, 16.0)));
        assert_eq!((placed.title.x, placed.title.h, placed.height), (40.0, 16.0, 38.0));
        let turned = row(&one, 400.0, 1.0, true);
        assert_eq!((turned.icon.x, turned.right[0].x), (370.0, 10.0));
    }

    #[test]
    fn long_texts_make_a_row_higher() {
        let one = Row { title: text(10.0), description: text(100.0), right: vec![(100.0, 24.0)], ..Row::default() };
        let placed = row(&one, 400.0, 1.0, false);
        assert!(placed.description.h > 16.0 && placed.height > placed.description.y + placed.description.h);
        assert!(placed.title.x + placed.title.w <= placed.right[0].x);
    }

    #[test]
    fn controls_go_below_when_there_is_no_room() {
        let one = Row { title: text(10.0), right: vec![(150.0, 24.0), (100.0, 24.0)], ..Row::default() };
        let placed = row(&one, 280.0, 1.0, false);
        assert!(placed.right.iter().all(|area| area.y >= placed.title.y + placed.title.h));
        assert_eq!((placed.right[0].x, placed.right[1].x), (12.0, 170.0));
        let narrow = row(&one, 200.0, 1.0, false);
        assert!(narrow.right[0].y > narrow.right[1].y && narrow.height > placed.height);
    }

    #[test]
    fn what_is_below_is_as_wide_as_the_row() {
        let one = Row { title: text(5.0), below: vec![Box::new(|_| 22.0), Box::new(|width| width / 10.0)], ..Row::default() };
        let placed = row(&one, 420.0, 1.0, false);
        assert_eq!(placed.below, [Area::new(10.0, 32.0, 400.0, 22.0), Area::new(10.0, 62.0, 400.0, 40.0)]);
        assert_eq!(placed.height, 110.0);
        let alone = row(&Row { below: vec![Box::new(|_| 50.0)], ..Row::default() }, 420.0, 1.0, false);
        assert_eq!((alone.below[0].y, alone.height), (8.0, 66.0));
    }

    #[test]
    fn a_grid_fills_its_lines() {
        let (areas, height) = grid(5, 320.0, 100.0, 24.0, 10.0, false);
        assert_eq!((areas[1], areas[3], height), (Area::new(110.0, 0.0, 100.0, 24.0), Area::new(0.0, 34.0, 100.0, 24.0), 58.0));
        assert_eq!(grid(1, 320.0, 100.0, 24.0, 10.0, true).0[0].x, 220.0);
        assert_eq!(grid(0, 320.0, 100.0, 24.0, 10.0, false).1, 0.0);
        assert_eq!(grid(2, 50.0, 100.0, 24.0, 10.0, false).0[1], Area::new(0.0, 34.0, 50.0, 24.0));
    }

    #[test]
    fn one_part_takes_what_is_left() {
        assert_eq!(column(&[10.0, 20.0, 30.0], &[5.0, 5.0], None, 500.0), (vec![(0.0, 10.0), (15.0, 20.0), (40.0, 30.0)], 70.0));
        assert_eq!(column(&[10.0, 20.0, 30.0], &[5.0, 5.0], Some(1), 100.0), (vec![(0.0, 10.0), (15.0, 50.0), (70.0, 30.0)], 100.0));
        assert_eq!(column(&[10.0, 60.0], &[], Some(1), 20.0).0[1].1, 40.0);
    }
}
