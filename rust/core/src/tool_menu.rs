//! The menu behind "more" on the capture bar. It is drawn on the capture screen itself, so it works the same on every
//! system. The capture screen gives it the mouse and the keyboard.

use crate::bar::{Action, Bar, Side};
use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::look::{Look, CONTROL_RADIUS, SURFACE_RADIUS};
use crate::readable::Readable;
use crate::text::{Fonts, Style};
use crate::tools::{icon_of, Tool};

const LEAST_WIDTH: i32 = 240;
const ROW: i32 = 32;
const PADDING: i32 = 4;
const ICON: i32 = 20;
const ICON_FROM: i32 = 12;
const TEXT_FROM: i32 = 44;
/// All that is in a row beside its texts.
const AROUND_TEXTS: i32 = 124;
/// From the edges of the screen, at every scale.
const EDGE: i32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub tool: Tool,
    /// In the language of the user.
    pub name: String,
    /// Its shortcut, or nothing.
    pub key: String,
}

pub struct ToolMenu {
    pub area: Rect,
    look: Look,
    items: Vec<Item>,
    chosen: &'static str,
    right_to_left: bool,
    row: i32,
    /// On a low screen not all of them fit.
    first: usize,
    shown: usize,
    hovered: Option<usize>,
}

fn style(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

impl ToolMenu {
    /// Beside "more" of the bar, on the part of the screen that is `work`.
    pub fn new(items: Vec<Item>, chosen: &'static str, bar: &Bar, work: Rect, look: Look, right_to_left: bool, fonts: &mut dyn Fonts) -> Self {
        let mut wide = |text: &str| fonts.measure(text, &style(&look));
        let sizes: Vec<_> = items.iter().map(|item| (wide(&item.name), wide(&item.key).0)).collect();
        let row = sizes.iter().map(|((_, h), _)| h + look.px(12)).max().unwrap_or(0).max(look.px(ROW));
        let w = sizes.iter().map(|((name, _), key)| name + key + look.px(AROUND_TEXTS)).max().unwrap_or(0).max(look.px(LEAST_WIDTH));
        let (room, padding) = (work.grow(-EDGE), look.px(PADDING) * 2);
        let shown = (((room.h - padding) / row).max(1) as usize).min(items.len());
        let (w, h) = (w.min(room.w.max(look.px(160))), row * shown as i32 + padding);
        let button = bar.buttons.iter().find(|(action, _)| *action == Action::More).map_or(bar.area, |(_, place)| *place);
        let (anchor, gap) = (bar.side.across(button, bar.area), look.px(8));
        let mut area = bar.side.place(anchor, (w, h), gap, EDGE, work);
        if matches!(bar.side, Side::Top | Side::Bottom) {
            // Its end is below the end of the button.
            area.x = (anchor.right() - w).clamp(room.x, room.x.max(room.right() - w));
        }
        Self { area, look, items, chosen, right_to_left, row, first: 0, shown, hovered: None }
    }

    fn place_of(&self, i: usize) -> Rect {
        let y = self.area.y + self.look.px(PADDING) + self.row * (i as i32 - self.first as i32);
        Rect::new(self.area.x, y, self.area.w, self.row)
    }

    fn on_screen(&self) -> std::ops::Range<usize> {
        self.first..self.first + self.shown
    }

    pub fn tool_at(&self, p: Point) -> Option<Tool> {
        self.at(p).map(|i| self.items[i].tool)
    }

    fn at(&self, p: Point) -> Option<usize> {
        self.on_screen().find(|i| self.place_of(*i).contains(p))
    }

    /// The one under the pointer, or where the keyboard is.
    pub fn hovered(&self) -> Option<Tool> {
        self.hovered.map(|i| self.items[i].tool)
    }

    /// True when it looks different now.
    pub fn moved(&mut self, p: Point) -> bool {
        let hovered = self.at(p);
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    /// With the keyboard, round at the ends.
    pub fn step(&mut self, down: bool) {
        let count = self.items.len();
        let next = match self.hovered {
            None => if down { 0 } else { count - 1 },
            Some(i) => (i + if down { 1 } else { count - 1 }) % count,
        };
        self.hovered = Some(next);
        self.first = self.first.clamp((next + 1).saturating_sub(self.shown), next);
    }

    /// To the last or the first one.
    pub fn go_to_end(&mut self, last: bool) {
        self.hovered = None;
        self.step(!last);
    }

    /// True when it looks different now.
    pub fn wheel(&mut self, up: bool, p: Point) -> bool {
        let last = self.items.len() - self.shown;
        let first = if up { self.first.saturating_sub(1) } else { (self.first + 1).min(last) };
        let has_moved = std::mem::replace(&mut self.first, first) != first;
        if has_moved {
            self.moved(p);
        }
        has_moved
    }

    pub fn draw(&self, to: &mut Canvas, icons: &mut IconCache, fonts: &mut dyn Fonts) {
        let look = &self.look;
        to.surface(self.area, look.px(SURFACE_RADIUS) as f32, look);
        let radius = CONTROL_RADIUS as f32 * look.scale;
        for i in self.on_screen() {
            let (item, place) = (&self.items[i], self.place_of(i));
            let turned = |x: i32, w: i32| if self.right_to_left { place.right() - x - w } else { place.x + x };
            let middle = |h: i32| place.y + (place.h - h) / 2;
            let back = Rect::edges(place.x + look.px(4), place.y + look.px(2), place.right() - look.px(4), place.bottom() - look.px(2));
            let is_chosen = item.tool.id == self.chosen;
            if is_chosen {
                if !look.has_contrast {
                    to.fill_round(back, radius, look.ink(21, 15));
                }
                let (w, h) = (look.px(3), look.px(16));
                to.fill_round(Rect::new(turned(look.px(4), w), middle(h), w, h), w as f32 / 2.0, look.accent);
            }
            if self.hovered == Some(i) {
                to.hover(back, radius, look);
            }
            let size = look.px(ICON);
            let icon = Rect::new(turned(look.px(ICON_FROM), size), middle(size), size, size);
            to.fill_mask(icons.get(icon_of(item.tool.id), is_chosen, size), icon, look.text);
            let name = fonts.draw(&item.name, &style(look));
            to.fill_mask(&name.cover, Rect::new(turned(look.px(TEXT_FROM), name.width), middle(name.height), name.width, name.height), look.text);
            if !item.key.is_empty() {
                let key = fonts.draw(&item.key, &style(look));
                let from = place.w - look.px(ICON_FROM) - key.width;
                to.fill_mask(&key.cover, Rect::new(turned(from, key.width), middle(key.height), key.width, key.height), look.quiet());
            }
        }
        if self.shown < self.items.len() {
            let track = self.area.grow(-look.px(PADDING));
            let part = |rows: usize| track.h * rows as i32 / self.items.len() as i32;
            let w = look.px(3);
            let x = if self.right_to_left { self.area.x } else { self.area.right() - w };
            to.fill_round(Rect::new(x, track.y + part(self.first), w, part(self.shown)), w as f32 / 2.0, look.muted);
        }
    }

    pub fn readable(&self) -> Vec<Readable> {
        let one = |i: usize| Readable {
            name: self.items[i].name.clone(),
            shortcut: self.items[i].key.clone(),
            place: self.place_of(i),
            is_on: self.items[i].tool.id == self.chosen,
            has_focus: self.hovered == Some(i),
            ..Readable::default()
        };
        self.on_screen().map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Color;
    use crate::text::Boxes;
    use crate::tools::ALL;

    const SCREEN: Rect = Rect::new(0, 0, 1920, 1040);

    fn menu(side: Side, work: Rect, right_to_left: bool) -> (Bar, ToolMenu) {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let bar = Bar::new(&ALL, &["rect", "free"], work, side, &look);
        let items = bar.rest.iter().map(|tool| Item { tool: *tool, name: tool.label.to_owned(), key: "Ctrl+1".into() }).collect();
        let menu = ToolMenu::new(items, "arrow", &bar, work, look, right_to_left, &mut Boxes);
        (bar, menu)
    }

    #[test]
    fn it_opens_beside_the_bar_and_on_the_screen() {
        for side in [Side::Top, Side::Bottom, Side::Left, Side::Right] {
            let (bar, menu) = menu(side, SCREEN, false);
            assert!(menu.area.intersect(bar.area).is_empty() && menu.area.intersect(SCREEN) == menu.area, "{side:?}");
            assert_eq!(menu.shown, menu.items.len());
        }
        let (bar, menu) = menu(Side::Top, SCREEN, false);
        assert_eq!((menu.area.right(), menu.area.y), (bar.buttons[bar.buttons.len() - 3].1.right(), bar.area.bottom() + 8));
    }

    #[test]
    fn the_keyboard_and_the_wheel_reach_what_does_not_fit() {
        let low = Rect::new(0, 0, 1000, 240);
        let (_, mut menu) = menu(Side::Top, low, false);
        let count = menu.items.len();
        assert!(menu.shown < count && menu.area.intersect(low) == menu.area);
        menu.step(false);
        assert_eq!((menu.hovered(), menu.on_screen().end), (Some(menu.items[count - 1].tool), count));
        menu.step(true);
        assert_eq!((menu.hovered(), menu.first), (Some(menu.items[0].tool), 0));
        let p = Point { x: menu.area.x + 20, y: menu.area.y + 20 };
        assert!(!menu.wheel(true, p) && menu.wheel(false, p));
        assert_eq!(menu.hovered(), Some(menu.items[1].tool));
        assert_eq!(menu.tool_at(p), menu.hovered());
        assert_eq!(menu.tool_at(Point { x: menu.area.x - 1, y: p.y }), None);
        assert_eq!(menu.readable().len(), menu.shown);
    }

    #[test]
    fn right_to_left_is_the_other_way_around() {
        let draw = |right_to_left| {
            let (_, menu) = menu(Side::Top, SCREEN, right_to_left);
            let mut pixels = vec![0xFF00_0000; (1920 * 1040) as usize];
            menu.draw(&mut Canvas::new(&mut pixels, 1920, 1040, SCREEN), &mut IconCache::default(), &mut Boxes);
            // The line in the accent color beside the chosen one.
            let i = menu.items.iter().position(|item| item.tool.id == "arrow").unwrap();
            let y = menu.place_of(i).y + 16;
            [menu.area.x + 5, menu.area.right() - 6].map(|x| pixels[(y * 1920 + x) as usize] == 0xFF4C_C2FF)
        };
        assert_eq!((draw(false), draw(true)), ([true, false], [false, true]));
    }
}
