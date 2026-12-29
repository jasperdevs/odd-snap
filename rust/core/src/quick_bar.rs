//! The quick toolbar: a small window with everything that starts a capture, for the keyboard and the mouse.

use crate::beside::round_window;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::image::Image;
use crate::look::{Color, Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::readable::Readable;
use crate::text::{Fonts, Style};
use crate::tools::{icon_of, Tool};

const WIDEST: i32 = 760;
const HEIGHT: i32 = 36;
const ICON: i32 = 20;
const PADDING: i32 = 12;
const LABEL_GAP: i32 = 8;
/// Around each button, and around all of them.
const MARGIN: i32 = 2;
const EDGE: i32 = 3;
const FROM_TOP: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Next,
    Back,
    Left,
    Right,
    Up,
    Down,
}

/// What was pressed, and whether it looks different now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use = "something would not be drawn again"]
pub struct Change {
    pub is_drawn: bool,
    pub chosen: Option<&'static str>,
}

struct Button {
    tool: Tool,
    label: String,
    area: Rect,
}

pub struct QuickBar {
    pub look: Look,
    /// On the screen.
    pub place: Rect,
    buttons: Vec<Button>,
    columns: usize,
    right_to_left: bool,
    hovered: Option<usize>,
    pressed: Option<usize>,
    focused: usize,
    /// Only once the keyboard is used.
    shows_focus: bool,
}

fn style(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

/// As few rows as there have to be, with the last one as full as it can be. `fitting` is how many fit side by side.
fn columns(buttons: usize, fitting: usize) -> usize {
    buttons.div_ceil(buttons.div_ceil(fitting.max(1)).max(1))
}

impl QuickBar {
    /// `tools` come with their names in the language of the user. `screen` is the monitor without its taskbar.
    pub fn new(tools: Vec<(Tool, String)>, look: Look, screen: Rect, right_to_left: bool, fonts: &mut dyn Fonts) -> Self {
        let margin = look.px(MARGIN);
        let text = tools.iter().map(|(_, label)| fonts.measure(label, &style(&look)).0).max().unwrap_or(0);
        // Of one width, so the icons are below each other.
        let (w, h) = (look.px(PADDING) * 2 + look.px(ICON) + look.px(LABEL_GAP) + text + margin * 2, look.px(HEIGHT) + margin * 2);
        let room = (screen.w - look.px(80)).clamp(look.px(180), look.px(WIDEST));
        let columns = columns(tools.len(), (room / w) as usize).max(1);
        let (edge, rows) = (look.px(EDGE), tools.len().div_ceil(columns) as i32);
        let size = (w * columns as i32 + edge * 2, h * rows + edge * 2);
        let area = |i: usize| {
            let column = if right_to_left { columns - 1 - i % columns } else { i % columns };
            Rect::new(edge + w * column as i32, edge + h * (i / columns) as i32, w, h).grow(-margin)
        };
        let buttons = tools.into_iter().enumerate().map(|(i, (tool, label))| Button { tool, label, area: area(i) }).collect();
        let place = Rect::new(screen.x + ((screen.w - size.0) / 2).max(0), screen.y + look.px(FROM_TOP), size.0, size.1);
        Self { look, place, buttons, columns, right_to_left, hovered: None, pressed: None, focused: 0, shows_focus: false }
    }

    /// Where each button is, for its tip.
    pub fn buttons(&self) -> impl Iterator<Item = (Tool, &str, Rect)> {
        self.buttons.iter().map(|button| (button.tool, button.label.as_str(), button.area))
    }

    /// What a screen reader is told. One for each button.
    pub fn readable(&self) -> Vec<Readable> {
        let one = |(i, button): (usize, &Button)| Readable {
            name: button.label.clone(),
            place: button.area,
            has_focus: self.focused == i,
            ..Readable::default()
        };
        self.buttons.iter().enumerate().map(one).collect()
    }

    fn at(&self, p: Point) -> Option<usize> {
        self.buttons.iter().position(|button| button.area.contains(p))
    }

    /// None when the pointer left.
    pub fn moved(&mut self, p: Option<Point>) -> Change {
        let hovered = p.and_then(|p| self.at(p));
        Change { is_drawn: std::mem::replace(&mut self.hovered, hovered) != hovered, chosen: None }
    }

    pub fn is_over_button(&self) -> bool {
        self.hovered.is_some()
    }

    pub fn press(&mut self, p: Point) -> Change {
        self.pressed = self.at(p);
        if let Some(i) = self.pressed {
            (self.focused, self.shows_focus) = (i, false);
        }
        Change { is_drawn: true, chosen: None }
    }

    pub fn release(&mut self, p: Point) -> Change {
        let pressed = self.pressed.take();
        Change { is_drawn: true, chosen: pressed.filter(|_| pressed == self.at(p)).map(|i| self.buttons[i].tool.id) }
    }

    /// Goes round at the ends.
    pub fn go(&mut self, to: Move) -> Change {
        let (count, columns) = (self.buttons.len(), self.columns);
        if count == 0 {
            return Change::default();
        }
        let forward = match to {
            Move::Next => true,
            Move::Back => false,
            Move::Right => !self.right_to_left,
            Move::Left => self.right_to_left,
            Move::Up | Move::Down => {
                let rows = count.div_ceil(columns);
                let (column, mut row) = (self.focused % columns, self.focused / columns);
                // The last row can be shorter.
                loop {
                    row = (row + if to == Move::Down { 1 } else { rows - 1 }) % rows;
                    if row * columns + column < count {
                        break;
                    }
                }
                (self.focused, self.shows_focus) = (row * columns + column, true);
                return Change { is_drawn: true, chosen: None };
            }
        };
        self.focused = (self.focused + if forward { 1 } else { count - 1 }) % count;
        self.shows_focus = true;
        Change { is_drawn: true, chosen: None }
    }

    /// Enter or the space bar.
    pub fn choose(&self) -> Change {
        self.choose_at(self.focused)
    }

    /// By its number in `readable`.
    pub fn choose_at(&self, number: usize) -> Change {
        Change { is_drawn: false, chosen: self.buttons.get(number).map(|button| button.tool.id) }
    }

    pub fn picture(&self, icons: &mut IconCache, fonts: &mut dyn Fonts) -> Image {
        let look = &self.look;
        let radius = CONTROL_RADIUS as f32 * look.scale;
        round_window((self.place.w, self.place.h), look.px(SURFACE_RADIUS), look.surface, |to| {
            to.edge(Rect::new(0, 0, self.place.w, self.place.h), look.px(SURFACE_RADIUS) as f32, look);
            for (i, button) in self.buttons.iter().enumerate() {
                let area = button.area;
                if self.shows_focus && self.focused == i {
                    to.fill_round(area.grow(look.px(1)), radius, look.text);
                    to.fill_round(area.grow(-look.px(1)), radius, look.surface);
                }
                if self.hovered == Some(i) || self.pressed == Some(i) {
                    to.hover(area, radius, look);
                }
                let turned = |x: i32, w: i32| if self.right_to_left { area.x + area.right() - x - w } else { x };
                let icon = look.px(ICON);
                let x = area.x + look.px(PADDING);
                let at = Rect::new(turned(x, icon), area.y + (area.h - icon) / 2, icon, icon);
                to.fill_mask(icons.get(icon_of(button.tool.id), false, icon), at, look.text);
                let text = fonts.draw(&button.label, &style(look));
                let at = Rect::new(turned(x + icon + look.px(LABEL_GAP), text.width), area.y + (area.h - text.height) / 2, text.width, text.height);
                let ink = Color { a: if self.pressed == Some(i) { 200 } else { 255 }, ..look.text };
                to.fill_mask(&text.cover, at, ink);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Boxes;
    use crate::tools::{Kind, ALL};

    fn bar(right_to_left: bool, width: i32) -> QuickBar {
        let tools = ALL.iter().filter(|tool| tool.kind != Kind::Drawing).map(|tool| (*tool, tool.label.to_owned())).collect();
        QuickBar::new(tools, Look::new(true, Color::rgb(76, 194, 255), 1.0), Rect::new(100, 50, width, 800), right_to_left, &mut Boxes)
    }

    #[test]
    fn rows_are_even() {
        // As in the C# app.
        assert_eq!([(11, 4), (11, 5), (8, 5), (3, 9), (1, 0), (12, 4)].map(|(count, fitting)| columns(count, fitting)), [4, 4, 4, 3, 1, 4]);
        for width in [150, 600, 1920] {
            let bar = bar(false, width);
            let all = Rect::new(0, 0, bar.place.w, bar.place.h);
            assert!(bar.buttons.iter().all(|button| button.area.intersect(all) == button.area));
            assert!(bar.place.w <= WIDEST + 6 && bar.place.y == 62);
        }
        let middle = |bar: &QuickBar| bar.place.x + bar.place.w / 2;
        assert!((middle(&bar(false, 1920)) - 1060).abs() <= 1);
    }

    #[test]
    fn the_keyboard_goes_round() {
        let mut bar = bar(false, 1920);
        let (count, columns) = (bar.buttons.len(), bar.columns);
        assert!(bar.go(Move::Left).is_drawn);
        assert_eq!(bar.focused, count - 1);
        bar.go(Move::Next);
        assert_eq!(bar.choose().chosen, Some("rect"));
        bar.go(Move::Down);
        assert_eq!(bar.focused, columns);
        for _ in 0..count.div_ceil(columns) - 1 {
            bar.go(Move::Down);
        }
        assert_eq!(bar.focused, 0);
        // From the end of a full row over the short one.
        bar.focused = columns - 1;
        bar.go(Move::Up);
        assert_eq!(bar.focused % columns, columns - 1);
        assert!(bar.focused < count);
    }

    #[test]
    fn a_press_counts_when_it_ends_on_the_same_button() {
        let mut bar = bar(true, 1920);
        let at = |bar: &QuickBar, i: usize| Point { x: bar.buttons[i].area.x + 4, y: bar.buttons[i].area.y + 4 };
        assert!(at(&bar, 0).x > at(&bar, 1).x, "the first one is on the right");
        let (first, second) = (at(&bar, 0), at(&bar, 1));
        bar.press(first);
        assert_eq!(bar.release(second).chosen, None);
        bar.press(second);
        assert_eq!(bar.release(second).chosen, Some(bar.buttons[1].tool.id));
        assert!(bar.moved(Some(first)).is_drawn && !bar.moved(Some(first)).is_drawn);
        let before = bar.picture(&mut IconCache::default(), &mut Boxes);
        bar.moved(None);
        assert!(before != bar.picture(&mut IconCache::default(), &mut Boxes));
    }
}
