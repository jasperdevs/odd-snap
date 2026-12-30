//! The bar next to an area: how far it is, and what can be done. For resizing, recording and scrolling. It works in the
//! coordinates of the area, whether that is a picture or the screen.

use crate::beside::round_window;
use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::image::Image;
use crate::labels;
use crate::readable::{Readable, Role};
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::text::{Fonts, Style};

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: &'static str,
    pub icon: &'static str,
    /// In the language of the user, as everything here.
    pub label: String,
    /// The key that does the same.
    pub shortcut: &'static str,
    /// The one that is meant to be used.
    pub primary: bool,
    /// Without it only the tip has the label.
    pub shows_label: bool,
}

pub struct Controls {
    pub area: Rect,
    pub look: Look,
    status: String,
    dot: Option<Color>,
    buttons: Vec<(Button, Rect)>,
    labels: bool,
    region: Rect,
    screen: Rect,
    hovered: Option<usize>,
    pressed: Option<usize>,
    /// By the keyboard.
    focused: Option<usize>,
    /// Where it was grabbed.
    drag: Option<Point>,
    was_dragged: bool,
}

const HEIGHT: i32 = 40;
const BUTTON: i32 = 32;
const ICON: i32 = 20;

fn status_style(look: &Look) -> Style {
    Style::bold(14.0 * look.scale)
}

fn label_style(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

impl Controls {
    /// Next to `region`, on the part of the world that is `screen`.
    pub fn new(look: Look, fonts: &mut dyn Fonts, status: String, dot: Option<Color>, buttons: Vec<Button>, region: Rect, screen: Rect) -> Self {
        let buttons = buttons.into_iter().map(|button| (button, Rect::EMPTY)).collect();
        let mut controls = Self {
            area: Rect::EMPTY, look, status, dot, buttons, labels: true, region, screen, hovered: None, pressed: None, focused: None, drag: None,
            was_dragged: false,
        };
        controls.arrange(fonts);
        controls
    }

    /// True when something changed.
    pub fn set_status(&mut self, fonts: &mut dyn Fonts, status: String) -> bool {
        if self.status == status {
            return false;
        }
        self.status = status;
        self.arrange_around_buttons(fonts);
        true
    }

    /// The next step of the same thing.
    pub fn set_buttons(&mut self, fonts: &mut dyn Fonts, dot: Option<Color>, buttons: Vec<Button>) {
        self.dot = dot;
        let are_the_same = buttons.iter().map(|button| button.id).eq(self.buttons.iter().map(|(button, _)| button.id));
        let first = self.buttons.first().map(|(_, place)| *place).filter(|_| are_the_same);
        self.buttons = buttons.into_iter().map(|button| (button, Rect::EMPTY)).collect();
        (self.hovered, self.pressed, self.focused) = (None, None, None);
        self.arrange(fonts);
        self.put_first_at(first);
    }

    fn arrange_around_buttons(&mut self, fonts: &mut dyn Fonts) {
        let first = self.buttons.first().map(|(_, place)| *place);
        self.arrange(fonts);
        self.put_first_at(first);
    }

    /// A longer text makes the bar wider, and that must not put another button under the pointer: who clicks Pause twice would
    /// end the recording. So the buttons stay, unless the bar then covers more of what is captured.
    fn put_first_at(&mut self, was: Option<Rect>) {
        let (Some(was), Some((_, now))) = (was, self.buttons.first()) else { return };
        let at = keep_inside(Rect::new(self.area.x + was.x - now.x, self.area.y, self.area.w, self.area.h), self.screen);
        let covers = |bar: Rect| {
            let shared = bar.intersect(self.region);
            i64::from(shared.w) * i64::from(shared.h)
        };
        if self.was_dragged || covers(at) <= covers(self.area) {
            self.go_to(at);
        }
    }

    /// One that was dragged away stays there.
    pub fn move_beside(&mut self, fonts: &mut dyn Fonts, region: Rect, screen: Rect) {
        self.region = region;
        if !self.was_dragged {
            self.screen = screen;
        }
        self.arrange(fonts);
    }

    fn arrange(&mut self, fonts: &mut dyn Fonts) {
        let mut w = self.arrange_buttons(fonts, true);
        if w > self.screen.w {
            w = self.arrange_buttons(fonts, false);
        }
        let h = self.look.px(HEIGHT);
        let at = if self.was_dragged {
            keep_inside(Rect::new(self.area.x + (self.area.w - w) / 2, self.area.y, w, h), self.screen)
        } else {
            place(self.region, self.screen, (w, h), self.look.px(16), self.look.px(12))
        };
        self.go_to(at);
    }

    fn go_to(&mut self, at: Rect) {
        let (x, y) = (at.x - self.area.x, at.y - self.area.y);
        self.area = at;
        for (_, place) in &mut self.buttons {
            *place = Rect::new(place.x + x, place.y + y, place.w, place.h);
        }
    }

    /// From where the bar is now. Gives how wide it has to be.
    fn arrange_buttons(&mut self, fonts: &mut dyn Fonts, labels: bool) -> i32 {
        let look = self.look;
        self.labels = labels;
        let (height, size) = (look.px(HEIGHT), look.px(BUTTON));
        let edge = (height - size) / 2;
        // In steps, so a clock does not change the size with every digit.
        let step = look.px(16);
        let status = (fonts.measure(&self.status, &status_style(&look)).0 + 6 + step - 1) / step * step;
        let mut x = self.status_x() + status + look.px(8);
        let last = self.buttons.len().saturating_sub(1);
        for (i, (button, place)) in self.buttons.iter_mut().enumerate() {
            let w = match labels && button.shows_label {
                true => look.px(8 + ICON + 8 + 12) + fonts.measure(&button.label, &label_style(&look)).0 + 6,
                false => size,
            };
            *place = Rect::new(x, self.area.y + edge, w, size);
            x += w + if i == last { edge } else { look.px(4) };
        }
        x - self.area.x
    }

    fn status_x(&self) -> i32 {
        self.area.x + self.look.px(16) + if self.dot.is_some() { self.look.px(16) } else { 0 }
    }

    /// `corner` is what is at the left top of the picture that is drawn on.
    pub fn draw(&self, to: &mut Canvas, icons: &mut IconCache, fonts: &mut dyn Fonts, corner: Point) {
        let look = &self.look;
        let here = |r: Rect| Rect::new(r.x - corner.x, r.y - corner.y, r.w, r.h);
        let area = here(self.area);
        let middle = |h: i32| area.y + (area.h - h) / 2;
        to.surface(area, look.px(SURFACE_RADIUS) as f32, look);
        if let Some(color) = self.dot {
            let size = look.px(8);
            to.fill_round(Rect::new(area.x + look.px(16), middle(size), size, size), size as f32 / 2.0, color);
        }
        let status = fonts.draw(&self.status, &status_style(look));
        to.fill_mask(&status.cover, Rect::new(self.status_x() - corner.x, middle(status.height), status.width, status.height), look.text);
        for (i, (button, place)) in self.buttons.iter().enumerate() {
            let place = here(*place);
            let (hovered, pressed) = (self.hovered == Some(i), self.pressed == Some(i));
            let radius = CONTROL_RADIUS as f32 * look.scale;
            let mut ink = look.text;
            if button.primary {
                let a = if pressed { 204 } else if hovered { 230 } else { 255 };
                to.fill_round(place, radius, Color { a, ..look.accent });
                ink = look.on_accent;
            } else if hovered || pressed {
                to.hover(place, radius, look);
            }
            if self.focused == Some(i) {
                to.focus(place, radius, look);
            }
            let (icon, labeled) = (look.px(ICON), self.labels && button.shows_label);
            let x = if labeled { place.x + look.px(8) } else { place.x + (place.w - icon) / 2 };
            to.fill_mask(icons.get(button.icon, button.primary, icon), Rect::new(x, middle(icon), icon, icon), ink);
            if labeled {
                let label = fonts.draw(&button.label, &label_style(look));
                to.fill_mask(&label.cover, Rect::new(x + icon + look.px(8), middle(label.height), label.width, label.height), ink);
            }
        }
    }

    /// As a window by itself.
    pub fn picture(&self, icons: &mut IconCache, fonts: &mut dyn Fonts) -> Image {
        let corner = Point { x: self.area.x, y: self.area.y };
        round_window((self.area.w, self.area.h), self.look.px(SURFACE_RADIUS), self.look.surface, |to| self.draw(to, icons, fonts, corner))
    }

    /// Never over the area that is captured, when there is room elsewhere.
    pub fn place_of_tip(&self, size: (i32, i32), button: Rect) -> Rect {
        let place = if self.area.y < self.region.y { labels::place_tip_above } else { labels::place_tip };
        place(&self.look, size, button, self.area, self.screen)
    }

    /// The tip of the button under the pointer as a window by itself, and its place.
    pub fn tip_picture(&self, fonts: &mut dyn Fonts) -> Option<(Rect, Image)> {
        let (text, button) = self.tip()?;
        let place = self.place_of_tip(labels::tip(&self.look, fonts, &text), button);
        let radius = self.look.px(CONTROL_RADIUS);
        let here = Rect::new(0, 0, place.w, place.h);
        Some((place, round_window((place.w, place.h), radius, self.look.surface, |to| labels::draw_tip(to, &self.look, fonts, &text, here))))
    }

    fn button_at(&self, p: Point) -> Option<usize> {
        self.buttons.iter().position(|(_, place)| place.contains(p))
    }

    /// For the pointer: over a button, or where the bar can be dragged.
    pub fn is_over_button(&self) -> bool {
        self.hovered.is_some()
    }

    /// The keyboard goes to the next button, or to the one before.
    pub fn step(&mut self, forwards: bool) {
        let count = self.buttons.len();
        self.focused = match self.focused {
            _ if count == 0 => None,
            None => Some(if forwards { 0 } else { count - 1 }),
            Some(i) => Some((i + if forwards { 1 } else { count - 1 }) % count),
        };
    }

    /// The button that the keyboard is on.
    pub fn focused(&self) -> Option<&'static str> {
        self.focused.map(|i| self.buttons[i].0.id)
    }

    /// By its number in `readable`.
    pub fn id_of(&self, number: usize) -> Option<&'static str> {
        self.buttons.get(number).map(|(button, _)| button.id)
    }

    /// True when it was on a button.
    pub fn lose_keyboard(&mut self) -> bool {
        self.focused.take().is_some()
    }

    /// `corner` is as in `draw`.
    pub fn readable(&self, corner: Point) -> Vec<Readable> {
        let one = |(i, (button, place)): (usize, &(Button, Rect))| Readable {
            name: button.label.clone(),
            shortcut: button.shortcut.to_owned(),
            place: Rect::new(place.x - corner.x, place.y - corner.y, place.w, place.h),
            has_focus: self.focused == Some(i),
            ..Readable::default()
        };
        // After the buttons, which are chosen by their number.
        let end = self.buttons.first().map_or(self.area.right(), |(_, place)| place.x);
        let words = Rect::new(self.status_x() - corner.x, self.area.y - corner.y, end - self.status_x(), self.area.h);
        let status = (!self.status.is_empty()).then(|| Readable::new(Role::Text, &self.status, "", words));
        self.buttons.iter().enumerate().map(one).chain(status).collect()
    }

    /// Where the user put it, if they did.
    pub fn put(&self) -> Option<Rect> {
        self.was_dragged.then_some(self.area)
    }

    /// Goes where the user put the one before it.
    pub fn stay_at(&mut self, place: Rect, screen: Rect) {
        self.was_dragged = true;
        self.screen = screen;
        self.go_to(keep_inside(Rect::new(place.x + (place.w - self.area.w) / 2, place.y, self.area.w, self.area.h), screen));
    }

    pub fn is_dragged(&self) -> bool {
        self.drag.is_some()
    }

    /// The text for a tip, and the button it belongs to.
    pub fn tip(&self) -> Option<(String, Rect)> {
        let (button, place) = &self.buttons[self.hovered?];
        Some((if button.shortcut.is_empty() { button.label.clone() } else { format!("{} ({})", button.label, button.shortcut) }, *place))
    }

    /// `screen` is the one with the pointer. True when something changed.
    pub fn pointer_moved(&mut self, p: Point, screen: Rect) -> bool {
        if let Some(from) = self.drag {
            self.was_dragged = true;
            self.screen = screen;
            self.go_to(keep_inside(Rect::new(p.x - from.x, p.y - from.y, self.area.w, self.area.h), screen));
            return true;
        }
        let hovered = self.button_at(p);
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    /// True when it was on this bar.
    pub fn pointer_pressed(&mut self, p: Point) -> bool {
        self.pressed = self.button_at(p);
        self.focused = None;
        if self.pressed.is_none() && self.area.contains(p) {
            self.drag = Some(Point { x: p.x - self.area.x, y: p.y - self.area.y });
        }
        self.area.contains(p)
    }

    pub fn let_go(&mut self) {
        (self.drag, self.pressed) = (None, None);
    }

    /// The button that was clicked.
    pub fn pointer_released(&mut self, p: Point) -> Option<&'static str> {
        self.drag = None;
        let pressed = self.pressed.take()?;
        (self.button_at(p) == Some(pressed)).then(|| self.buttons[pressed].0.id)
    }
}

fn keep_inside(bar: Rect, area: Rect) -> Rect {
    let keep = |v: i32, from: i32, to: i32| v.clamp(from, to.max(from));
    Rect::new(keep(bar.x, area.x, area.right() - bar.w), keep(bar.y, area.y, area.bottom() - bar.h), bar.w, bar.h)
}

/// The first place that does not cover the region: above, below, right, left, then the edges of the screen. When it
/// fills the screen, the one that covers least.
pub fn place(region: Rect, area: Rect, (w, h): (i32, i32), gap: i32, edge: i32) -> Rect {
    let (w, h) = (w.min((area.w - edge * 2).max(1)), h.min((area.h - edge * 2).max(1)));
    let (left, top) = (area.x + edge, area.y + edge);
    let (right, bottom) = (left.max(area.right() - edge - w), top.max(area.bottom() - edge - h));
    let (x, y) = (region.x + (region.w - w) / 2, region.y + (region.h - h) / 2);
    let middle = area.x + (area.w - w) / 2;
    let places = [
        (x, region.y - h - gap), (x, region.bottom() + gap), (region.right() + gap, y), (region.x - w - gap, y), (middle, top),
        (middle, bottom), (left, top), (right, top), (left, bottom), (right, bottom),
    ];
    let places = places.map(|(x, y)| Rect::new(x.clamp(left, right), y.clamp(top, bottom), w, h));
    let covered = |place: &Rect| {
        let shared = place.intersect(region);
        i64::from(shared.w) * i64::from(shared.h)
    };
    // The first of the best.
    *places.iter().min_by_key(|place| covered(place)).expect("there are ten")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Boxes;

    const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);

    fn button(id: &'static str, shows_label: bool) -> Button {
        Button { id, icon: "close", label: id.into(), shortcut: "Esc", primary: false, shows_label }
    }

    fn controls(region: Rect) -> Controls {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        Controls::new(look, &mut Boxes, "320 × 200".into(), None, vec![button("take", true), button("stop", false)], region, SCREEN)
    }

    #[test]
    fn it_goes_where_it_covers_nothing() {
        let place = |region| place(region, SCREEN, (300, 40), 16, 12);
        assert_eq!(place(Rect::new(500, 300, 400, 300)), Rect::new(550, 244, 300, 40));
        assert_eq!(place(Rect::new(500, 10, 400, 300)), Rect::new(550, 326, 300, 40));
        assert_eq!(place(Rect::new(500, 0, 400, 1080)), Rect::new(916, 520, 300, 40));
        assert_eq!(place(Rect::new(1000, 0, 920, 1080)), Rect::new(684, 520, 300, 40));
        assert_eq!(place(SCREEN), Rect::new(810, 12, 300, 40));
    }

    #[test]
    fn a_tip_is_not_over_what_is_recorded() {
        for region in [Rect::new(500, 300, 400, 300), Rect::new(500, 10, 400, 300), Rect::new(500, 60, 400, 900)] {
            let c = controls(region);
            let tip = c.place_of_tip((80, 24), c.buttons[1].1);
            assert!(tip.intersect(c.area).is_empty() && SCREEN.intersect(tip) == tip, "{region:?}: {tip:?}");
            // Only a bar right at the top has no room above it.
            assert!(tip.intersect(region).is_empty() || c.area.y < 30, "{region:?}: {tip:?}");
        }
    }

    #[test]
    fn a_click_needs_the_same_button_twice() {
        let mut c = controls(Rect::new(500, 300, 400, 300));
        let middle = |c: &Controls, i: usize| {
            let r = c.buttons[i].1;
            assert!(c.area.contains(Point { x: r.x, y: r.y }) && r.right() <= c.area.right());
            Point { x: r.x + r.w / 2, y: r.y + r.h / 2 }
        };
        let (take, stop) = (middle(&c, 0), middle(&c, 1));
        assert!(c.pointer_moved(take, SCREEN) && !c.pointer_moved(take, SCREEN));
        assert_eq!(c.tip().unwrap().0, "take (Esc)");
        assert!(c.pointer_pressed(take));
        assert_eq!(c.pointer_released(stop), None);
        c.pointer_pressed(stop);
        assert_eq!(c.pointer_released(stop), Some("stop"));
        assert!(!c.pointer_pressed(Point { x: 600, y: 500 }));
    }

    #[test]
    fn the_keyboard_goes_from_button_to_button() {
        let mut c = controls(Rect::new(500, 300, 400, 300));
        assert_eq!(c.focused(), None);
        c.step(true);
        assert_eq!(c.focused(), Some("take"));
        c.step(false);
        assert_eq!(c.focused(), Some("stop"));
        c.step(true);
        let buttons = c.readable(Point { x: c.area.x, y: c.area.y });
        assert_eq!((buttons[0].name.as_str(), buttons[0].shortcut.as_str(), buttons[0].has_focus, buttons[1].has_focus), ("take", "Esc", true, false));
        assert!(buttons.iter().all(|button| Rect::new(0, 0, c.area.w, c.area.h).contains(button.middle())));
        let words: Vec<_> = buttons.iter().filter(|part| part.role == Role::Text).map(|part| part.name.as_str()).collect();
        assert_eq!(words, [c.status.as_str()]);
        c.pointer_pressed(Point { x: 0, y: 0 });
        assert!(!c.lose_keyboard());
        c.step(false);
        assert_eq!(c.focused(), Some("stop"));
    }

    #[test]
    fn a_longer_text_moves_no_button() {
        let recording = |region: Rect, status: &str| {
            let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
            Controls::new(look, &mut Boxes, status.into(), None, vec![button("stop", false), button("pause", false)], region, SCREEN)
        };
        let mut c = recording(Rect::new(500, 300, 400, 300), "0:05");
        let (bar, places) = (c.area, [c.buttons[0].1, c.buttons[1].1]);
        for status in ["Paused, and this is long", "0:06", "1:00:00"] {
            c.set_buttons(&mut Boxes, None, vec![button("stop", false), button("pause", false)]);
            c.set_status(&mut Boxes, status.into());
            assert_eq!([c.buttons[0].1, c.buttons[1].1], places, "{status}");
            assert!(c.area.right() == bar.right() && SCREEN.intersect(c.area) == c.area);
        }
        // To the right of what is recorded there is only room on the other side.
        let region = Rect::new(500, 0, 400, 1080);
        let mut c = recording(region, "0:05");
        assert!(c.set_status(&mut Boxes, "Paused, and this is long".into()) && c.area.intersect(region).is_empty());
        // Another step has other buttons, so it goes to its own place.
        c.set_buttons(&mut Boxes, None, vec![button("take", false)]);
        assert_eq!(c.area.x, region.right() + 16);
    }

    #[test]
    fn one_that_was_dragged_stays_there() {
        let mut c = controls(Rect::new(500, 300, 400, 300));
        let before = c.area;
        let first = c.buttons[0].1;
        c.pointer_pressed(Point { x: before.x + 2, y: before.y + 2 });
        assert!(c.pointer_moved(Point { x: before.x + 52, y: before.y + 32 }, SCREEN));
        c.pointer_released(Point { x: 0, y: 0 });
        assert_eq!((c.area.x, c.area.y), (before.x + 50, before.y + 30));
        assert_eq!((c.buttons[0].1.x, c.buttons[0].1.y), (first.x + 50, first.y + 30));
        c.move_beside(&mut Boxes, Rect::new(0, 500, 90, 90), SCREEN);
        assert_eq!((c.area.x, c.area.y), (before.x + 50, before.y + 30));
        c.pointer_pressed(Point { x: c.area.x + 2, y: c.area.y + 2 });
        c.pointer_moved(Point { x: 5000, y: -50 }, SCREEN);
        assert_eq!((c.area.right(), c.area.y), (1920, 0));
    }
}
