//! The capture screen: the frozen picture, what is chosen on it, and the bar.

use crate::bar::{Action, Bar};
use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::look::{Color, Look, DIM, FRAME_EDGE, FRAME_LINE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Cancelled,
    /// In pixels of the picture.
    Area(Rect),
    /// Starts something else, like a recording.
    Start(&'static str),
}

/// What has to be drawn again after something happened, and whether it is over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub redraw: Rect,
    pub outcome: Option<Outcome>,
}

pub struct CaptureScreen {
    size: Rect,
    look: Look,
    bar: Bar,
    tool: &'static str,
    color: Color,
    hovered: Option<usize>,
    pressed_button: Option<usize>,
    from: Option<Point>,
    chosen: Rect,
}

/// A smaller one is a click that slipped.
const SMALLEST: i32 = 3;

impl CaptureScreen {
    pub fn new(width: i32, height: i32, bar: Bar, look: Look) -> Self {
        Self {
            size: Rect::new(0, 0, width, height),
            look,
            bar,
            tool: "rect",
            color: Color::rgb(255, 0, 0),
            hovered: None,
            pressed_button: None,
            from: None,
            chosen: Rect::EMPTY,
        }
    }

    pub fn bar(&self) -> &Bar {
        &self.bar
    }

    pub fn tool(&self) -> &'static str {
        self.tool
    }

    /// Draws the part of the window that `clip` covers. `frozen` is the picture of the screen.
    pub fn draw(&self, frozen: &[u32], to: &mut [u32], icons: &mut IconCache, clip: Rect) {
        let mut canvas = Canvas::new(to, self.size.w, self.size.h, clip);
        canvas.copy(frozen);
        // With nothing chosen a click takes the whole screen, so none of it is dark.
        if is_shown(self.chosen) {
            for part in self.size.around(self.chosen) {
                canvas.fill(part, DIM);
            }
            let (outer, middle, inner) = self.frame(self.chosen);
            for part in outer.around(middle) {
                canvas.fill(part, FRAME_EDGE);
            }
            for part in middle.around(inner) {
                canvas.fill(part, FRAME_LINE);
            }
        }
        if !self.bar_is_hidden() {
            self.bar.draw(&mut canvas, icons, &self.look, self.tool, self.hovered, self.color);
        }
    }

    /// Whole pixels just outside of what is chosen, so nothing that is captured is covered.
    fn frame(&self, chosen: Rect) -> (Rect, Rect, Rect) {
        let line = self.look.px(2);
        let outer = chosen.grow(line + 1).intersect(self.size);
        (outer, outer.grow(-1), outer.grow(-1 - line))
    }

    fn bar_is_hidden(&self) -> bool {
        is_shown(self.chosen)
    }

    pub fn pointer_moved(&mut self, p: Point) -> Change {
        if let Some(from) = self.from {
            let p = Point { x: p.x.clamp(0, self.size.w), y: p.y.clamp(0, self.size.h) };
            return self.choose(Rect::between(from, p));
        }
        let hovered = self.bar.button_at(p);
        if hovered == self.hovered {
            return Change::default();
        }
        let redraw = [self.hovered, hovered].iter().flatten().fold(Rect::EMPTY, |all, i| all.union(self.bar.buttons[*i].1));
        self.hovered = hovered;
        Change { redraw, outcome: None }
    }

    pub fn pointer_pressed(&mut self, p: Point) -> Change {
        if self.bar.area.contains(p) {
            self.pressed_button = self.bar.button_at(p);
        } else {
            self.from = Some(p);
        }
        Change::default()
    }

    pub fn pointer_released(&mut self, p: Point) -> Change {
        if self.from.is_some() {
            self.pointer_moved(p);
            self.from = None;
            let area = if is_shown(self.chosen) { self.chosen } else { self.size };
            return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Area(area)) };
        }
        let Some(i) = self.pressed_button.take().filter(|i| self.bar.button_at(p) == Some(*i)) else {
            return Change::default();
        };
        match self.bar.buttons[i].0 {
            Action::Close => self.cancel(),
            Action::Tool(tool) if tool.kind == crate::tools::Kind::Action => {
                Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Start(tool.id)) }
            }
            Action::Tool(tool) => {
                self.tool = tool.id;
                Change { redraw: self.bar.area, outcome: None }
            }
            Action::More | Action::Color => Change::default(),
        }
    }

    pub fn cancel(&mut self) -> Change {
        Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Cancelled) }
    }

    fn choose(&mut self, chosen: Rect) -> Change {
        let before = std::mem::replace(&mut self.chosen, chosen);
        let redraw = match (is_shown(before), is_shown(chosen)) {
            (false, false) => Rect::EMPTY,
            // Between two selections only what one of them and its frame cover looks different.
            (true, true) => self.frame(before).0.union(self.frame(chosen).0),
            // The whole screen gets dark around it, or light again.
            _ => self.size,
        };
        Change { redraw, outcome: None }
    }
}

fn is_shown(chosen: Rect) -> bool {
    chosen.w >= SMALLEST && chosen.h >= SMALLEST
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::PINNED;

    const W: i32 = 1000;
    const H: i32 = 400;

    fn screen() -> CaptureScreen {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        CaptureScreen::new(W, H, Bar::new(&PINNED, Rect::new(0, 0, W, H), &look), look)
    }

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn dragging_takes_that_area_and_a_click_the_whole_screen() {
        let mut s = screen();
        s.pointer_pressed(p(300, 300));
        s.pointer_moved(p(250, 390));
        assert_eq!(s.pointer_released(p(200, 350)).outcome, Some(Outcome::Area(Rect::new(200, 300, 100, 50))));

        let mut s = screen();
        s.pointer_pressed(p(300, 300));
        assert_eq!(s.pointer_released(p(301, 300)).outcome, Some(Outcome::Area(Rect::new(0, 0, W, H))));
    }

    #[test]
    fn drawing_only_what_changed_gives_the_same_picture_as_drawing_all() {
        let frozen: Vec<u32> = (0..W * H).map(|i| 0xFF00_0000 | (i as u32).wrapping_mul(2654435761) >> 8).collect();
        let (mut s, mut icons) = (screen(), IconCache::default());
        let all = Rect::new(0, 0, W, H);
        let mut shown = vec![0; frozen.len()];
        s.draw(&frozen, &mut shown, &mut icons, all);
        let button = s.bar().buttons[3].1;
        let moves = [p(button.x + 3, button.y + 3), p(5, 200), p(500, 200), p(501, 201), p(700, 390), p(650, 10), p(499, 199), p(501, 200), p(90, 350)];
        for (i, at) in moves.into_iter().enumerate() {
            if i == 3 {
                s.pointer_pressed(p(500, 200));
            }
            let change = s.pointer_moved(at);
            if !change.redraw.is_empty() {
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
            }
            let mut expected = vec![0; frozen.len()];
            s.draw(&frozen, &mut expected, &mut icons, all);
            assert!(shown == expected, "different after move {i}");
        }
    }

    #[test]
    fn buttons_work_only_when_released_on_them() {
        let mut s = screen();
        let at = |s: &CaptureScreen, id: &str| {
            let b = s.bar().buttons.iter().find(|(a, _)| matches!(a, Action::Tool(t) if t.id == id)).unwrap().1;
            p(b.x + 1, b.y + 1)
        };
        let (free, record) = (at(&s, "free"), at(&s, "_record"));
        s.pointer_pressed(free);
        assert_eq!(s.pointer_released(record), Change::default());
        s.pointer_pressed(free);
        s.pointer_released(free);
        assert_eq!(s.tool(), "free");
        s.pointer_pressed(record);
        assert_eq!(s.pointer_released(record).outcome, Some(Outcome::Start("_record")));
        let close = s.bar().buttons.last().unwrap().1;
        s.pointer_pressed(p(close.x, close.y));
        assert_eq!(s.pointer_released(p(close.x, close.y)).outcome, Some(Outcome::Cancelled));
    }
}
