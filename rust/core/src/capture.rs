//! The capture screen: the frozen picture, what is chosen on it, and the bar.

use crate::bar::{Action, Bar};
use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::shape;
use crate::look::{Color, Look, DIM, FRAME_EDGE, FRAME_LINE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Cancelled,
    /// In pixels of the picture.
    Area(Rect),
    /// Drawn by hand: a closed line in pixels of the picture.
    Shape(Vec<Point>),
    /// Starts something else, like a recording.
    Start(&'static str),
}

/// What has to be drawn again after something happened, and whether it is over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub redraw: Rect,
    pub outcome: Option<Outcome>,
}

/// A window below the capture screen, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub area: Rect,
    /// Not for menus and the like. They only cover what is below them.
    pub can_be_taken: bool,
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
    /// It moved far enough from there to be no click.
    dragged: bool,
    chosen: Rect,
    /// From the top one down.
    windows: Vec<Window>,
    /// The window that a click takes.
    outlined: Rect,
    /// What is drawn with the freeform tool.
    drawn: Vec<Point>,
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
            dragged: false,
            chosen: Rect::EMPTY,
            windows: Vec::new(),
            outlined: Rect::EMPTY,
            drawn: Vec::new(),
        }
    }

    pub fn set_windows(&mut self, windows: Vec<Window>) {
        self.windows = windows;
        for window in &mut self.windows {
            window.area = window.area.intersect(self.size);
        }
    }

    /// What stays light: what is dragged, or else the window that a click takes.
    fn lit(&self) -> Rect {
        if self.dragged { self.chosen } else { self.outlined }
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
        let lit = self.lit();
        if is_shown(lit) {
            for part in self.size.around(lit) {
                canvas.fill(part, DIM);
            }
            let (outer, middle, inner) = self.frame(lit);
            for part in outer.around(middle) {
                canvas.fill(part, FRAME_EDGE);
            }
            for part in middle.around(inner) {
                canvas.fill(part, FRAME_LINE);
            }
        }
        if encloses(&self.drawn) {
            canvas.fill_outside(&self.drawn, DIM);
        }
        if self.drawn.len() > 1 {
            let (line, closed) = (self.look.px(2) as f32, encloses(&self.drawn));
            canvas.line(&self.drawn, closed, line + 2.0, FRAME_EDGE);
            canvas.line(&self.drawn, closed, line, FRAME_LINE);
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
        self.from.is_some()
    }

    pub fn pointer_moved(&mut self, p: Point) -> Change {
        if let Some(from) = self.from {
            let p = Point { x: p.x.clamp(0, self.size.w), y: p.y.clamp(0, self.size.h) };
            return if self.tool == "free" { self.draw_on(p) } else { self.choose(Rect::between(from, p)) };
        }
        let hovered = self.bar.button_at(p);
        let outline = self.outline_at(p);
        if hovered == self.hovered {
            return outline;
        }
        let redraw = [self.hovered, hovered].iter().flatten().fold(Rect::EMPTY, |all, i| all.union(self.bar.buttons[*i].1));
        self.hovered = hovered;
        Change { redraw: redraw.union(outline.redraw), outcome: None }
    }

    fn outline_at(&mut self, p: Point) -> Change {
        // It stays on the way to a button, so the screen does not get light and dark again.
        if self.tool == "free" || self.bar.area.contains(p) {
            return Change::default();
        }
        let window = self.windows.iter().find(|w| w.area.contains(p)).filter(|w| w.can_be_taken).map_or(Rect::EMPTY, |w| w.area);
        let before = self.lit();
        self.outlined = window;
        self.changed_from(before)
    }

    pub fn pointer_pressed(&mut self, p: Point) -> Change {
        if self.bar.area.contains(p) {
            self.pressed_button = self.bar.button_at(p);
        } else {
            // Only what was outlined can be taken, never something that nobody saw.
            let before = self.lit();
            if !self.outlined.contains(p) {
                self.outlined = Rect::EMPTY;
            }
            self.from = Some(p);
            self.dragged = false;
            self.chosen = Rect::EMPTY;
            if self.tool == "free" {
                self.drawn = vec![p];
            }
            // Without the bar, which would be in the way.
            let redraw = self.changed_from(before).redraw.union(self.bar.area);
            return Change { redraw, outcome: None };
        }
        Change::default()
    }

    pub fn pointer_released(&mut self, p: Point) -> Change {
        if self.from.is_some() {
            self.pointer_moved(p);
            self.from = None;
            if shape::bounds(&self.drawn).is_some_and(is_shown) {
                let shape = std::mem::take(&mut self.drawn);
                return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Shape(shape)) };
            }
            let area = match self.dragged {
                true => self.chosen,
                false if self.outlined.contains(p) => self.outlined,
                false => self.size,
            };
            if is_shown(area) && self.drawn.len() < 2 {
                return Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Area(area)) };
            }
            // Too small to be meant.
            self.dragged = false;
            self.outlined = Rect::EMPTY;
            self.drawn.clear();
            return Change { redraw: self.size, outcome: None };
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
                let before = self.lit();
                self.outlined = Rect::EMPTY;
                Change { redraw: self.changed_from(before).redraw.union(self.bar.area), outcome: None }
            }
            Action::More | Action::Color => Change::default(),
        }
    }

    pub fn cancel(&mut self) -> Change {
        Change { redraw: Rect::EMPTY, outcome: Some(Outcome::Cancelled) }
    }

    fn draw_on(&mut self, p: Point) -> Change {
        let last = self.drawn[self.drawn.len() - 1];
        if (p.x - last.x).pow(2) + (p.y - last.y).pow(2) < 9 {
            return Change::default();
        }
        let enclosed = encloses(&self.drawn);
        self.drawn.push(p);
        let redraw = match shape::bounds(&self.drawn) {
            // From here on it is dark around it.
            _ if encloses(&self.drawn) != enclosed => self.size,
            Some(bounds) => bounds.grow(self.look.px(2) + 4).intersect(self.size),
            None => Rect::EMPTY,
        };
        Change { redraw, outcome: None }
    }

    fn choose(&mut self, chosen: Rect) -> Change {
        let before = self.lit();
        self.chosen = chosen;
        self.dragged |= chosen.w > SMALLEST || chosen.h > SMALLEST;
        self.changed_from(before)
    }

    fn changed_from(&self, before: Rect) -> Change {
        let now = self.lit();
        let redraw = match (is_shown(before), is_shown(now)) {
            _ if before == now => Rect::EMPTY,
            (false, false) => Rect::EMPTY,
            // Between two selections only what one of them and its frame cover looks different.
            (true, true) => self.frame(before).0.union(self.frame(now).0),
            // The whole screen gets dark around it, or light again.
            _ => self.size,
        };
        Change { redraw, outcome: None }
    }
}

fn is_shown(chosen: Rect) -> bool {
    chosen.w >= SMALLEST && chosen.h >= SMALLEST
}

/// Whether a line drawn by hand goes around something.
fn encloses(drawn: &[Point]) -> bool {
    drawn.len() >= 4 && shape::bounds(drawn).is_some_and(|b| b.w >= 14 && b.h >= 14)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::PINNED;

    const W: i32 = 1000;
    const H: i32 = 400;

    fn screen() -> CaptureScreen {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        CaptureScreen::new(W, H, Bar::new(&crate::tools::ALL, &PINNED, Rect::new(0, 0, W, H), &look), look)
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
    fn a_click_takes_the_window_that_is_outlined() {
        let window = |x, w, can_be_taken| Window { area: Rect::new(x, 200, w, 150), can_be_taken };
        let all = vec![window(100, 50, false), window(50, 300, true), window(-200, 700, true)];
        let click = |at: Point, to: Point| {
            let mut s = screen();
            s.set_windows(all.clone());
            s.pointer_moved(at);
            s.pointer_pressed(at);
            s.pointer_released(to).outcome
        };
        let area = |x, y, w, h| Some(Outcome::Area(Rect::new(x, y, w, h)));
        assert_eq!(click(p(60, 210), p(61, 211)), area(50, 200, 300, 150));
        assert_eq!(click(p(400, 210), p(400, 210)), area(0, 200, 500, 150)); // only what is on the screen
        assert_eq!(click(p(120, 210), p(120, 210)), area(0, 0, W, H)); // a menu covers the window
        assert_eq!(click(p(60, 210), p(90, 260)), area(60, 210, 30, 50));
        assert_eq!(click(p(60, 210), p(90, 211)), None); // a line, not an area
        // One that was not shown before the click is not taken.
        let mut s = screen();
        s.set_windows(all.clone());
        s.pointer_pressed(p(60, 210));
        assert_eq!(s.pointer_released(p(60, 210)).outcome, area(0, 0, W, H));
    }

    #[test]
    fn drawing_only_what_changed_gives_the_same_picture_as_drawing_all() {
        let frozen: Vec<u32> = (0..W * H).map(|i| 0xFF00_0000 | (i as u32).wrapping_mul(2654435761) >> 8).collect();
        let (mut s, mut icons) = (screen(), IconCache::default());
        s.set_windows(vec![Window { area: Rect::new(450, 150, 120, 200), can_be_taken: true }]);
        let all = Rect::new(0, 0, W, H);
        let mut shown = vec![0; frozen.len()];
        s.draw(&frozen, &mut shown, &mut icons, all);
        let button = s.bar().buttons[3].1;
        let moves = [p(button.x + 3, button.y + 3), p(5, 200), p(500, 200), p(501, 201), p(700, 390), p(650, 10), p(499, 199), p(501, 200), p(90, 350)];
        for (i, at) in moves.into_iter().enumerate() {
            if i == 3 {
                let change = s.pointer_pressed(p(500, 200));
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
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

    #[test]
    fn freeform_draws_the_same_in_parts_and_gives_its_shape() {
        let frozen = vec![0xFF80_8080; (W * H) as usize];
        let (mut s, mut icons) = (screen(), IconCache::default());
        s.tool = "free";
        let all = Rect::new(0, 0, W, H);
        let mut shown = vec![0; frozen.len()];
        s.draw(&frozen, &mut shown, &mut icons, all);
        let change = s.pointer_pressed(p(100, 100));
        s.draw(&frozen, &mut shown, &mut icons, change.redraw);
        let corners = [p(101, 100), p(300, 110), p(310, 300), p(150, 250), p(90, 320), p(-20, 200)];
        for at in corners {
            let change = s.pointer_moved(at);
            if !change.redraw.is_empty() {
                s.draw(&frozen, &mut shown, &mut icons, change.redraw);
            }
            let mut expected = vec![0; frozen.len()];
            s.draw(&frozen, &mut expected, &mut icons, all);
            assert!(shown == expected, "different at {at:?}");
        }
        let at = |x: i32, y: i32| shown[(y * W + x) as usize];
        assert_eq!((at(200, 200), at(600, 200)), (0xFF80_8080, 0xFF49_4949));
        let Some(Outcome::Shape(shape)) = s.pointer_released(p(0, 200)).outcome else { panic!("no shape") };
        assert_eq!(shape.len(), 6); // without the first small step, and inside of the screen
        assert_eq!(shape[5], p(0, 200));
    }
}
