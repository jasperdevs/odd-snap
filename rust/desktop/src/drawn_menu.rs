//! A menu that OddSnap draws itself, for systems that do not let it say where a menu goes. It only thinks and draws: the
//! windows for it, one for each level, are made elsewhere. Places are on the screen.

use crate::menu::{Corner, Entry, Row};
use oddsnap_core::canvas::{round_corners, Canvas};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::{render, IconCache};
use oddsnap_core::look::{Look, CONTROL_RADIUS, SURFACE_RADIUS};
use oddsnap_core::text::{Fonts, Style};

const NARROWEST: i32 = 160;
const ROW: i32 = 32;
const LINE: i32 = 9;
const PADDING: i32 = 4;
const ICON: i32 = 16;
/// The arrows of a row that opens more, on a field of 20 by 20 as the icons.
const TO_RIGHT: &str = "F1M8 5.3 8.7 4.6 14.1 10 8.7 15.4 8 14.7 12.7 10Z";
const TO_LEFT: &str = "F1M12 5.3 11.3 4.6 5.9 10 11.3 15.4 12 14.7 7.3 10Z";
/// So far the pointer may shake before letting go of the button that opened the menu chooses something.
const SHAKING: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Chosen(usize),
    /// Without choosing anything.
    Closed,
}

struct Level {
    rows: Vec<Row>,
    /// Where each row is in the menu before it is scrolled.
    tops: Vec<i32>,
    area: Rect,
    /// How high all rows are.
    height: i32,
    scrolled: i32,
    selected: Option<usize>,
    has_marks: bool,
    /// Which row of the level before it belongs to.
    of: usize,
    changed: bool,
}

pub struct DrawnMenu {
    levels: Vec<Level>,
    look: Look,
    right_to_left: bool,
    /// The part of the monitor where it can be.
    room: Rect,
    opened_at: Point,
    /// The pointer moved, or a button was pressed here, so letting go of one means something.
    is_used: bool,
}

fn style(look: &Look) -> Style {
    Style::plain(14.0 * look.scale)
}

/// None for a line between groups.
fn entry(row: &Row) -> Option<(&str, &str, Option<&'static str>, bool)> {
    match row {
        Row::Entry(Entry { text, shortcut, icon, is_chosen, .. }) => Some((text, shortcut, *icon, *is_chosen)),
        Row::Group(text, _) => Some((text, "", None, false)),
        Row::Line => None,
    }
}

fn can_be_chosen(row: &Row) -> bool {
    match row {
        Row::Entry(entry) => !entry.is_off,
        Row::Group(_, entries) => !entries.is_empty(),
        Row::Line => false,
    }
}

impl DrawnMenu {
    pub fn new(rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look, room: Rect, fonts: &mut dyn Fonts) -> Self {
        let mut menu = Self { levels: Vec::new(), look: *look, right_to_left, room, opened_at: at, is_used: false };
        let mut level = menu.level(rows.to_vec(), 0, fonts);
        let (w, h) = (level.area.w, level.area.h);
        let is_end = matches!(corner, Corner::TopEnd | Corner::BottomEnd | Corner::MiddleEnd);
        let (before, after) = (at.x - w, at.x);
        let fits = |x: i32| x >= room.x && x + w <= room.right();
        let (first, other) = if is_end == right_to_left { (after, before) } else { (before, after) };
        level.area.x = if fits(first) || !fits(other) { first } else { other };
        let (above, below) = (at.y - h, at.y);
        level.area.y = match corner {
            Corner::Top | Corner::TopEnd => if below + h > room.bottom() && above >= room.y { above } else { below },
            Corner::Bottom | Corner::BottomEnd => if above < room.y && below + h <= room.bottom() { below } else { above },
            Corner::MiddleStart | Corner::MiddleEnd => at.y - h / 2,
        };
        level.area = menu.inside(level.area);
        menu.levels.push(level);
        menu
    }

    fn inside(&self, area: Rect) -> Rect {
        let keep = |at: i32, size: i32, from: i32, to: i32| at.min(to - size).max(from);
        Rect { x: keep(area.x, area.w, self.room.x, self.room.right()), y: keep(area.y, area.h, self.room.y, self.room.bottom()), ..area }
    }

    /// With its size, and not at its place yet.
    fn level(&self, rows: Vec<Row>, of: usize, fonts: &mut dyn Fonts) -> Level {
        let (look, style) = (&self.look, style(&self.look));
        let has_marks = rows.iter().filter_map(entry).any(|(_, _, icon, is_chosen)| icon.is_some() || is_chosen);
        let row_height = look.px(ROW).max(fonts.measure("Ag", &style).1 + look.px(12));
        let (mut y, mut width, mut tops) = (look.px(PADDING), look.px(NARROWEST), Vec::new());
        for row in &rows {
            tops.push(y);
            let Some((text, shortcut, ..)) = entry(row) else {
                y += look.px(LINE);
                continue;
            };
            let right = match row {
                Row::Group(..) => look.px(ICON + 12),
                _ if shortcut.is_empty() => 0,
                _ => fonts.measure(shortcut, &style).0 + look.px(24),
            };
            width = width.max(self.text_start(has_marks) + fonts.measure(text, &style).0 + right + look.px(12));
            y += row_height;
        }
        let height = y + look.px(PADDING);
        let area = Rect::new(0, 0, width.min(self.room.w), height.min(self.room.h));
        Level { rows, tops, area, height, scrolled: 0, selected: None, has_marks, of, changed: true }
    }

    fn text_start(&self, has_marks: bool) -> i32 {
        self.look.px(if has_marks { 40 } else { 14 })
    }

    pub fn areas(&self) -> Vec<Rect> {
        self.levels.iter().map(|level| level.area).collect()
    }

    /// Whether this level has to be drawn again. Only says yes once.
    pub fn take_changed(&mut self, level: usize) -> bool {
        self.levels.get_mut(level).is_some_and(|level| std::mem::take(&mut level.changed))
    }

    /// In the level, scrolled.
    fn place(&self, level: &Level, row: usize) -> Rect {
        let end = level.tops.get(row + 1).copied().unwrap_or(level.height - self.look.px(PADDING));
        Rect::new(0, level.tops[row] - level.scrolled, level.area.w, end - level.tops[row])
    }

    fn at(&self, p: Point) -> Option<(usize, Option<usize>)> {
        let i = self.levels.iter().rposition(|level| level.area.contains(p))?;
        let level = &self.levels[i];
        let inside = Point { x: p.x - level.area.x, y: p.y - level.area.y };
        Some((i, (0..level.rows.len()).find(|row| self.place(level, *row).contains(inside) && can_be_chosen(&level.rows[*row]))))
    }

    fn select(&mut self, level: usize, row: Option<usize>) {
        let level = &mut self.levels[level];
        level.changed |= level.selected != row;
        level.selected = row;
    }

    pub fn moved(&mut self, p: Point) {
        self.is_used |= (p.x - self.opened_at.x).abs().max((p.y - self.opened_at.y).abs()) > SHAKING;
        match self.at(p) {
            Some((level, row)) => {
                self.select(level, row);
                // On the way into a group that is open, the row it belongs to stays lit.
                for i in (1..=level).rev() {
                    self.select(i - 1, Some(self.levels[i].of));
                }
            }
            None => self.left(),
        }
    }

    pub fn left(&mut self) {
        let last = self.levels.len() - 1;
        self.select(last, None);
    }

    /// The pointer or the keys are on a group that is not open, or not on the one that is. After `PATIENCE`, `follow`.
    pub fn waits(&self) -> bool {
        self.levels.iter().enumerate().any(|(i, level)| {
            let open = self.levels.get(i + 1).map(|next| next.of);
            let group = level.selected.filter(|row| matches!(level.rows[*row], Row::Group(..)));
            level.selected.is_some() && group != open
        })
    }

    /// Opens the group that the pointer is on, and closes another one.
    pub fn follow(&mut self, fonts: &mut dyn Fonts) {
        for i in 0..self.levels.len() {
            let Some(row) = self.levels[i].selected else { continue };
            if self.levels.get(i + 1).is_some_and(|next| next.of == row) {
                continue;
            }
            self.levels.truncate(i + 1);
            self.open(i, row, fonts);
            return;
        }
    }

    fn open(&mut self, level: usize, row: usize, fonts: &mut dyn Fonts) -> bool {
        let Row::Group(_, entries) = &self.levels[level].rows[row] else { return false };
        let mut next = self.level(entries.iter().cloned().map(Row::Entry).collect(), row, fonts);
        let (from, place) = (self.levels[level].area, self.place(&self.levels[level], row));
        let over = self.look.px(PADDING);
        let (left, right) = (from.x - next.area.w + over, from.right() - over);
        let fits = |x: i32| x >= self.room.x && x + next.area.w <= self.room.right();
        let (first, other) = if self.right_to_left { (left, right) } else { (right, left) };
        next.area.x = if fits(first) || !fits(other) { first } else { other };
        next.area.y = from.y + place.y - over;
        next.area = self.inside(next.area);
        self.levels.push(next);
        true
    }

    /// A click elsewhere closes the menu.
    pub fn pressed(&mut self, p: Point) -> Option<End> {
        self.is_used = true;
        if self.at(p).is_none() { Some(End::Closed) } else { None }
    }

    /// Any button chooses, also the right one.
    pub fn released(&mut self, p: Point, fonts: &mut dyn Fonts) -> Option<End> {
        if !std::mem::replace(&mut self.is_used, true) {
            return None;
        }
        let (level, row) = self.at(p)?;
        self.choose(level, row?, fonts)
    }

    fn choose(&mut self, level: usize, row: usize, fonts: &mut dyn Fonts) -> Option<End> {
        if let Row::Entry(entry) = &self.levels[level].rows[row] {
            return Some(End::Chosen(entry.id));
        }
        if self.levels.get(level + 1).is_none_or(|next| next.of != row) {
            self.levels.truncate(level + 1);
            self.open(level, row, fonts);
        }
        None
    }

    /// Only a menu that is higher than the monitor moves.
    pub fn wheel(&mut self, steps: i32, p: Point) {
        let by = self.look.px(ROW) * steps;
        if let Some((level, _)) = self.at(p) {
            let level = &mut self.levels[level];
            let to = (level.scrolled - by).clamp(0, level.height - level.area.h);
            level.changed |= to != level.scrolled;
            level.scrolled = to;
            self.moved(p);
        }
    }

    /// `code` is as Windows numbers it.
    pub fn key(&mut self, code: u32, fonts: &mut dyn Fonts) -> Option<End> {
        const TAB: u32 = 0x09;
        const ENTER: u32 = 0x0D;
        const ALT: u32 = 0x12;
        const ESCAPE: u32 = 0x1B;
        const SPACE: u32 = 0x20;
        const END: u32 = 0x23;
        const HOME: u32 = 0x24;
        const LEFT: u32 = 0x25;
        const UP: u32 = 0x26;
        const RIGHT: u32 = 0x27;
        const DOWN: u32 = 0x28;
        self.is_used = true;
        let level = self.levels.len() - 1;
        let selected = self.levels[level].selected;
        let (inwards, outwards) = if self.right_to_left { (LEFT, RIGHT) } else { (RIGHT, LEFT) };
        match code {
            ESCAPE if level > 0 => drop(self.levels.pop()),
            ESCAPE | TAB | ALT => return Some(End::Closed),
            ENTER | SPACE => {
                let end = self.choose(level, selected?, fonts);
                self.enter(level);
                return end;
            }
            DOWN | HOME => self.step(level, if code == HOME { None } else { selected }, true),
            UP | END => self.step(level, if code == END { None } else { selected }, false),
            _ if code == inwards => {
                let row = selected?;
                if self.open(level, row, fonts) {
                    self.enter(level);
                }
            }
            _ if code == outwards && level > 0 => drop(self.levels.pop()),
            _ => {}
        }
        None
    }

    /// The keys go on in the group that was just opened.
    fn enter(&mut self, from: usize) {
        if self.levels.len() > from + 1 {
            self.step(from + 1, None, true);
        }
    }

    /// To the next row that can be chosen, around at the end.
    fn step(&mut self, level: usize, from: Option<usize>, forwards: bool) {
        let rows = &self.levels[level].rows;
        let count = rows.len();
        let start = from.unwrap_or(if forwards { count.wrapping_sub(1) } else { 0 });
        let next = (1..=count).map(|step| if forwards { (start + step) % count } else { (start + count * 2 - step) % count }).find(|row| can_be_chosen(&rows[*row]));
        let Some(row) = next else { return };
        let place = self.place(&self.levels[level], row);
        let padding = self.look.px(PADDING);
        let shown = &mut self.levels[level];
        shown.scrolled += (place.bottom() + padding - shown.area.h).max(0) - (padding - place.y).max(0);
        self.select(level, Some(row));
    }

    /// As many pixels as the level is large, multiplied where they are see-through. `round`: the corners are.
    pub fn draw(&self, level: usize, round: bool, fonts: &mut dyn Fonts, icons: &mut IconCache) -> Vec<u32> {
        let (level, look) = (&self.levels[level], &self.look);
        let (w, h) = (level.area.w, level.area.h);
        let all = Rect::new(0, 0, w, h);
        let mut pixels = vec![0xFF00_0000; (w * h) as usize];
        let mut to = Canvas::new(&mut pixels, w, h, all);
        to.fill(all, look.surface);
        for (i, row) in level.rows.iter().enumerate() {
            let place = self.place(level, i);
            if !place.intersect(all).is_empty() {
                self.draw_row(&mut to, level, row, place, level.selected == Some(i), fonts, icons);
            }
        }
        let radius = if round { look.px(SURFACE_RADIUS) as f32 } else { 0.0 };
        to.edge(all, radius, look);
        if round {
            round_corners(&mut pixels, w, radius);
        }
        pixels
    }

    #[expect(clippy::too_many_arguments, reason = "all of it is one row")]
    fn draw_row(&self, to: &mut Canvas, level: &Level, row: &Row, place: Rect, is_selected: bool, fonts: &mut dyn Fonts, icons: &mut IconCache) {
        let look = &self.look;
        // The same place from the other side, in a language that begins there.
        let turned = |x: i32, w: i32| if self.right_to_left { place.right() - x - w } else { place.x + x };
        let middle = |h: i32| place.y + (place.h - h) / 2;
        let Some((text, shortcut, icon, is_chosen)) = entry(row) else {
            to.fill(Rect::new(place.x, middle(look.px(1)), place.w, look.px(1)), look.ink(20, 20));
            return;
        };
        let back = Rect::new(place.x + look.px(4), place.y + look.px(1), place.w - look.px(8), place.h - look.px(2));
        let radius = look.px(CONTROL_RADIUS) as f32;
        if is_selected || is_chosen {
            to.hover(back, radius, look);
        }
        let mut ink = look.text;
        if !can_be_chosen(row) {
            ink = look.muted;
        }
        if is_chosen {
            let (w, h) = (look.px(3), look.px(16));
            to.fill_round(Rect::new(turned(look.px(4), w), middle(h), w, h), w as f32 / 2.0, look.accent);
        }
        let size = look.px(ICON);
        if let Some(icon) = icon.or(is_chosen.then_some("check")) {
            to.fill_mask(icons.get(icon, false, size), Rect::new(turned(look.px(14), size), middle(size), size, size), ink);
        }
        let mut write = |text: &str, x: Option<i32>, color| {
            let mask = fonts.draw(text, &style(look));
            let x = x.unwrap_or(place.w - look.px(14) - mask.width);
            to.fill_mask(&mask.cover, Rect::new(turned(x, mask.width), middle(mask.height), mask.width, mask.height), color);
        };
        write(text, Some(self.text_start(level.has_marks)), ink);
        if !shortcut.is_empty() {
            write(shortcut, None, look.muted);
        }
        if matches!(row, Row::Group(..)) {
            let arrow = if self.right_to_left { TO_LEFT } else { TO_RIGHT };
            to.fill_mask(&render(arrow, size as usize), Rect::new(turned(place.w - look.px(10) - size, size), middle(size), size, size), look.muted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::look::Color;
    use oddsnap_core::text::Boxes;

    const ROOM: Rect = Rect::new(0, 0, 1000, 800);

    fn rows() -> Vec<Row> {
        let entry = |id, text: &str| Entry { id, text: text.into(), ..Entry::default() };
        vec![
            Row::Entry(entry(1, "Capture")),
            Row::Line,
            Row::Entry(Entry { is_off: true, ..entry(2, "Off") }),
            Row::Group("More".into(), vec![entry(3, "First"), entry(4, "Second")]),
            Row::Entry(Entry { is_chosen: true, shortcut: "Ctrl+Q".into(), ..entry(5, "Quit") }),
        ]
    }

    fn menu(at: Point, corner: Corner, right_to_left: bool) -> DrawnMenu {
        DrawnMenu::new(&rows(), at, corner, right_to_left, &Look::new(true, Color::rgb(0, 120, 215), 1.0), ROOM, &mut Boxes)
    }

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    /// The middle of a row on the screen.
    fn middle(menu: &DrawnMenu, level: usize, row: usize) -> Point {
        let (area, place) = (menu.levels[level].area, menu.place(&menu.levels[level], row));
        p(area.x + area.w / 2, area.y + place.y + place.h / 2)
    }

    #[test]
    fn it_opens_where_there_is_room() {
        let size = menu(p(100, 100), Corner::Top, false).areas()[0];
        assert_eq!((size.x, size.y, size.h), (100, 100, 4 + 32 + 9 + 32 * 3 + 4));
        let (w, h) = (size.w, size.h);
        for (at, corner, right_to_left, wanted) in [
            (p(990, 790), Corner::Top, false, (990 - w, 790 - h)),
            (p(500, 300), Corner::Bottom, false, (500, 300 - h)),
            (p(500, 50), Corner::Bottom, false, (500, 50)),
            (p(500, 300), Corner::TopEnd, false, (500 - w, 300)),
            (p(500, 300), Corner::Top, true, (500 - w, 300)),
            (p(500, 300), Corner::BottomEnd, true, (500, 300 - h)),
            (p(10, 300), Corner::Top, true, (10, 300)),
            (p(500, 10), Corner::MiddleStart, false, (500, 0)),
        ] {
            let area = menu(at, corner, right_to_left).areas()[0];
            assert_eq!((area.x, area.y), wanted, "{at:?} {corner:?} {right_to_left}");
        }
    }

    #[test]
    fn letting_go_chooses_but_not_the_click_that_opened_it() {
        let mut menu = menu(p(100, 100), Corner::Top, false);
        assert_eq!(menu.released(p(102, 110), &mut Boxes), None);
        let first = middle(&menu, 0, 0);
        menu.moved(first);
        assert_eq!(menu.levels[0].selected, Some(0));
        assert_eq!(menu.pressed(first), None);
        assert_eq!(menu.released(first, &mut Boxes), Some(End::Chosen(1)));
        // A line, and one that is off.
        for row in [1, 2] {
            menu.moved(middle(&menu, 0, row));
            assert_eq!(menu.levels[0].selected, None);
            assert_eq!(menu.released(middle(&menu, 0, row), &mut Boxes), None);
        }
        assert_eq!(menu.pressed(p(5, 5)), Some(End::Closed));
    }

    #[test]
    fn a_group_opens_beside_it() {
        for (right_to_left, at) in [(false, p(100, 100)), (true, p(900, 100)), (false, p(780, 100))] {
            let mut menu = menu(at, Corner::Top, right_to_left);
            menu.moved(middle(&menu, 0, 3));
            assert!(menu.waits());
            menu.follow(&mut Boxes);
            assert!(!menu.waits());
            let areas = menu.areas();
            let opens_left = areas[1].x < areas[0].x;
            assert_eq!(opens_left, at.x != 100, "{areas:?}");
            assert!(areas[1].intersect(ROOM) == areas[1]);
            menu.moved(middle(&menu, 1, 1));
            assert!(!menu.waits());
            assert_eq!(menu.levels[0].selected, Some(3));
            assert_eq!(menu.released(middle(&menu, 1, 1), &mut Boxes), Some(End::Chosen(4)));
            // Back on another row the group closes after a while.
            menu.moved(middle(&menu, 0, 0));
            assert!(menu.waits());
            menu.follow(&mut Boxes);
            assert_eq!(menu.areas().len(), 1);
        }
    }

    #[test]
    fn keys_go_around_and_skip_what_is_off() {
        let mut menu = menu(p(100, 100), Corner::Top, false);
        let press = |menu: &mut DrawnMenu, code| (menu.key(code, &mut Boxes), menu.levels.len(), menu.levels.last().unwrap().selected);
        for (code, wanted) in [
            (0x28, (1, Some(0))), (0x28, (1, Some(3))), (0x28, (1, Some(4))), (0x28, (1, Some(0))), (0x26, (1, Some(4))), (0x24, (1, Some(0))),
            (0x23, (1, Some(4))), (0x26, (1, Some(3))), (0x27, (2, Some(0))), (0x28, (2, Some(1))), (0x25, (1, Some(3))), (0x0D, (2, Some(0))), (0x1B, (1, Some(3))),
        ] {
            let (end, levels, selected) = press(&mut menu, code);
            assert_eq!((end, (levels, selected)), (None, wanted), "{code:X}");
        }
        press(&mut menu, 0x27);
        assert_eq!(menu.key(0x20, &mut Boxes), Some(End::Chosen(3)));
        press(&mut menu, 0x25);
        assert_eq!(menu.key(0x1B, &mut Boxes), Some(End::Closed));
        let mut turned = self::menu(p(900, 100), Corner::Top, true);
        turned.key(0x26, &mut Boxes);
        turned.key(0x26, &mut Boxes);
        turned.key(0x25, &mut Boxes);
        assert_eq!(turned.areas().len(), 2);
    }

    #[test]
    fn a_menu_that_is_too_high_scrolls() {
        let rows: Vec<Row> = (1..60).map(|id| Row::Entry(Entry { id, text: format!("{id}"), ..Entry::default() })).collect();
        let mut menu = DrawnMenu::new(&rows, p(10, 10), Corner::Top, false, &Look::new(true, Color::rgb(0, 0, 0), 1.0), ROOM, &mut Boxes);
        assert_eq!(menu.areas()[0].h, 800);
        menu.key(0x26, &mut Boxes);
        assert_eq!((menu.levels[0].selected, menu.levels[0].scrolled), (Some(58), menu.levels[0].height - 800));
        menu.key(0x28, &mut Boxes);
        assert_eq!((menu.levels[0].selected, menu.levels[0].scrolled), (Some(0), 0));
        menu.wheel(-2, p(50, 20));
        assert_eq!((menu.levels[0].selected, menu.levels[0].scrolled), (Some(2), 64));
        menu.wheel(9, p(50, 20));
        assert_eq!(menu.levels[0].scrolled, 0);
    }

    #[test]
    fn it_is_drawn_the_same_from_the_other_side() {
        assert!(oddsnap_core::icons::outline("check", false).is_some());
        let mut icons = IconCache::default();
        let mut draw = |right_to_left| {
            let mut menu = menu(p(500, 100), Corner::Top, right_to_left);
            assert!(menu.take_changed(0) && !menu.take_changed(0));
            let plain = menu.draw(0, false, &mut Boxes, &mut icons);
            menu.moved(middle(&menu, 0, 0));
            assert!(menu.take_changed(0));
            let lit = menu.draw(0, true, &mut Boxes, &mut icons);
            assert_eq!(lit.len(), plain.len());
            let w = menu.areas()[0].w as usize;
            let changed = (20 * w..21 * w).filter(|i| lit[*i] != plain[*i]).count();
            assert!(changed > w / 3, "{changed} of {w}");
            (plain, lit, w)
        };
        let (plain, lit, w) = draw(false);
        let (turned, ..) = draw(true);
        assert_eq!((plain[0] >> 24, lit[0]), (255, 0));
        // The text is a box here, so only the arrow of the group and the icons are not the same when mirrored.
        let row = |pixels: &[u32], y: usize, turn: bool| {
            let mut row = pixels[y * w..][..w].to_vec();
            if turn {
                row.reverse();
            }
            row
        };
        assert_eq!(row(&plain, 20, false), row(&turned, 20, true));
        assert_ne!(row(&plain, 20, false), row(&plain, 20, true));
    }
}
