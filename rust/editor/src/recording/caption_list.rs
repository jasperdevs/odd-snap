//! All captions below each other, each with its time and a box to correct it. An hour of speech has over a thousand, so
//! only those that are seen are measured. The others have a height that is guessed, and what is on the screen stays there
//! when a guess was wrong.

use super::timeline_bar::format_time;
use crate::board::{Cursor, Mouse, MouseButton, What};
use crate::form::Skin;
use crate::ink::{body, faded, secondary, Icons, Ink, Side};
use crate::keys;
use crate::line::{self, closest, joins, parts, reads_left_at, Did, Line, Row};
use crate::menu::Menu;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::key_names::Style as System;
use oddsnap_core::look::CONTROL_RADIUS;
use oddsnap_core::readable::{Readable, Role};
use oddsnap_core::text::{Fonts, Style};
use oddsnap_drawing::Modifiers;
use oddsnap_recording::captions::Caption;
use std::collections::HashMap;
use std::ops::Range;

/// Letters in one caption.
const MOST: usize = 300;
const GAP: i32 = 8;
const TIME: i32 = 20;
const LINE: i32 = 19;
/// Above the first and below the last line of a box together.
const ROOM: i32 = 13;
const INSIDE: i32 = 11;
const WHEEL: i32 = 48;
/// The bar is beside the boxes.
const BAR: i32 = 12;

/// What the window has to do then.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    Nothing,
    /// The user went to this caption.
    Entered(usize),
    Edited,
    Copy(String),
    CutOut(String),
    Paste,
    /// Show it. What is chosen goes to `menu_chosen`. The user may have gone to that caption first.
    Menu { menu: Menu, entered: Option<usize> },
    /// The keyboard goes on to what comes after the list, or before it.
    Leave { back: bool },
}

#[derive(Default)]
pub struct CaptionList {
    captions: Vec<Caption>,
    /// Without the bar beside it.
    area: Rect,
    heights: Vec<i32>,
    /// The first row that is seen, and how much of it is above.
    top: usize,
    above: i32,
    current: Option<usize>,
    /// Those that the user was in. They keep their caret and what can be undone.
    typed: HashMap<usize, Line>,
    lines: HashMap<usize, (String, Vec<Range<usize>>)>,
    is_selecting: bool,
    /// Where the bar was taken: the height of the pointer, and how far the list was scrolled.
    bar_held: Option<(i32, i32)>,
}

/// Languages without spaces can break between these.
fn breaks_anywhere(letter: char) -> bool {
    matches!(u32::from(letter), 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// Breaks a text where it does not fit. Spaces at the end of a line stay there.
fn wrapped(text: &str, width: i32, wide: &mut dyn FnMut(&str) -> i32) -> Vec<Range<usize>> {
    let letters: Vec<char> = text.chars().collect();
    let (mut lines, mut start) = (Vec::new(), 0);
    loop {
        let fits = |end: usize, wide: &mut dyn FnMut(&str) -> i32| wide(letters[start..end].iter().collect::<String>().trim_end()) <= width;
        if fits(letters.len(), wide) {
            lines.push(start..letters.len());
            return lines;
        }
        // The most that fits, but at least one letter.
        let (mut good, mut bad) = (start + 1, letters.len());
        while bad - good > 1 {
            let half = (good + bad) / 2;
            if fits(half, wide) { good = half } else { bad = half }
        }
        let can_break = |at: &usize| {
            let (before, after) = (letters[at - 1], letters[*at]);
            before.is_whitespace() && !after.is_whitespace() || (breaks_anywhere(before) || breaks_anywhere(after)) && !after.is_whitespace() && !joins(after)
        };
        while good < letters.len() && letters[good].is_whitespace() {
            good += 1;
        }
        if good == letters.len() {
            lines.push(start..good);
            return lines;
        }
        let end = (start + 1..=good).rev().find(can_break);
        let end = end.or_else(|| (start + 1..=good).rev().find(|at| !joins(letters[*at]))).unwrap_or(good);
        lines.push(start..end);
        start = end;
    }
}

fn slice(text: &str, part: &Range<usize>) -> String {
    text.chars().skip(part.start).take(part.len()).collect()
}

/// The line that the caret is in. Where a line breaks it is at the start of the next one.
fn line_of(lines: &[Range<usize>], caret: usize) -> usize {
    lines.iter().position(|line| caret < line.end).unwrap_or(lines.len() - 1)
}

/// The last place for the caret that is still in this line.
fn end_of(lines: &[Range<usize>], line: usize) -> usize {
    if line + 1 == lines.len() { lines[line].end } else { lines[line].end - 1 }
}

impl CaptionList {
    pub fn captions(&self) -> &[Caption] {
        &self.captions
    }

    pub fn show(&mut self, captions: Vec<Caption>, skin: &Skin) {
        *self = Self { captions, area: self.area, ..Self::default() };
        self.guess(skin);
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// The boxes, without the bar beside them.
    pub fn place(&mut self, area: Rect, skin: &Skin) {
        if self.area.w != area.w {
            self.lines.clear();
            self.area = area;
            self.guess(skin);
        }
        self.area = area;
        self.settle(skin);
    }

    /// Everything has another size.
    pub fn look_changed(&mut self, skin: &Skin) {
        self.lines.clear();
        self.above = 0;
        self.guess(skin);
    }

    /// With the bar.
    pub fn whole(&self, skin: &Skin) -> Rect {
        let bar = skin.px(BAR);
        Rect { x: if skin.right_to_left { self.area.x - bar } else { self.area.x }, w: self.area.w + bar, ..self.area }
    }

    // How high everything is

    fn guess(&mut self, skin: &Skin) {
        let letters = ((self.area.w - skin.px(INSIDE) * 2) / skin.px(7)).max(1) as usize;
        self.heights = self.captions.iter().map(|caption| row_height(skin, caption.text.chars().count().div_ceil(letters).max(1))).collect();
    }

    fn shown(&self, index: usize) -> String {
        self.typed.get(&index).map_or_else(|| self.captions[index].text.clone(), Line::shown)
    }

    fn lines(&mut self, index: usize, skin: &Skin) -> &[Range<usize>] {
        let text = self.shown(index);
        if self.lines.get(&index).is_none_or(|(known, _)| *known != text) {
            if self.lines.len() > 200 {
                self.lines.clear();
            }
            let (style, width) = (body(&skin.look), self.area.w - skin.px(INSIDE) * 2 - 1);
            let lines = skin.with_fonts(|fonts| wrapped(&text, width, &mut |text| fonts.measure(text, &style).0));
            self.heights[index] = row_height(skin, lines.len());
            self.lines.insert(index, (text, lines));
        }
        &self.lines[&index].1
    }

    fn height(&mut self, index: usize, skin: &Skin) -> i32 {
        self.lines(index, skin);
        self.heights[index]
    }

    /// Where the list ends stays at the lower edge, and where it starts at the upper one.
    fn settle(&mut self, skin: &Skin) {
        if self.captions.is_empty() {
            return;
        }
        self.top = self.top.min(self.captions.len() - 1);
        while self.above < 0 && self.top > 0 {
            self.top -= 1;
            self.above += self.height(self.top, skin);
        }
        self.above = self.above.max(0);
        while self.top + 1 < self.captions.len() && self.above >= self.height(self.top, skin) {
            self.above -= self.heights[self.top];
            self.top += 1;
        }
        let (mut first, mut high) = (self.captions.len(), 0);
        while first > 0 && high < self.area.h {
            first -= 1;
            high += self.height(first, skin);
        }
        let most = (high - self.area.h).max(0);
        if (self.top, self.above) > (first, most) {
            (self.top, self.above) = (first, most);
        }
    }

    fn scroll(&mut self, by: i32, skin: &Skin) {
        self.above += by;
        self.settle(skin);
    }

    fn offset(&self) -> i32 {
        self.heights[..self.top].iter().sum::<i32>() + self.above
    }

    fn scroll_to(&mut self, offset: i32, skin: &Skin) {
        (self.top, self.above) = (0, offset.max(0));
        while self.top + 1 < self.captions.len() && self.above >= self.heights[self.top] {
            self.above -= self.heights[self.top];
            self.top += 1;
        }
        self.settle(skin);
    }

    /// The thumb, and how far the list can be scrolled.
    fn bar(&self, skin: &Skin) -> Option<(Rect, i32)> {
        let (all, view) = (self.heights.iter().sum::<i32>(), self.area.h);
        if all <= view || view < 1 {
            return None;
        }
        let long = ((i64::from(view) * i64::from(view) / i64::from(all)) as i32).max(skin.px(24)).min(view);
        let y = self.area.y + (i64::from(self.offset().min(all - view)) * i64::from(view - long) / i64::from(all - view)) as i32;
        let (wide, edge) = (skin.px(4), skin.px(4));
        let x = if skin.right_to_left { self.area.x - edge - wide } else { self.area.right() + edge };
        Some((Rect::new(x, y, wide, long), all - view))
    }

    /// Where the rows are that are seen.
    fn rows(&mut self, skin: &Skin) -> Vec<(usize, i32)> {
        let (mut rows, mut y, mut index) = (Vec::new(), self.area.y - self.above, self.top);
        while index < self.captions.len() && y < self.area.bottom() {
            rows.push((index, y));
            y += self.height(index, skin);
            index += 1;
        }
        rows
    }

    fn box_of(&self, index: usize, y: i32, skin: &Skin) -> Rect {
        let above = skin.px(GAP) + skin.px(TIME);
        Rect::new(self.area.x, y + above, self.area.w, self.heights[index] - above)
    }

    /// The boxes that were drawn last.
    pub fn readable(&self, skin: &Skin) -> Vec<Readable> {
        let (mut boxes, mut y) = (Vec::new(), self.area.y - self.above);
        for index in self.top..self.captions.len() {
            if y >= self.area.bottom() {
                break;
            }
            let place = self.box_of(index, y, skin).intersect(self.area);
            let name = format!("{} {}", skin.word("Captions"), index + 1);
            boxes.push(Readable { value: self.shown(index), has_focus: self.current == Some(index), ..Readable::new(Role::Field, &name, "", place) });
            y += self.heights[index];
        }
        boxes
    }

    fn bring_into_view(&mut self, index: usize, skin: &Skin) {
        let high = self.height(index, skin);
        let y = match self.rows(skin).into_iter().find(|row| row.0 == index) {
            Some((_, y)) => y,
            None if index < self.top => i32::MIN,
            None => i32::MAX,
        };
        if y < self.area.y {
            (self.top, self.above) = (index, 0);
        } else if y > self.area.bottom() - high {
            (self.top, self.above) = (index, high - self.area.h);
        }
        self.settle(skin);
    }

    // Going into a box and out of it

    fn typed(&mut self, index: usize) -> &mut Line {
        let text = &self.captions[index].text;
        self.typed.entry(index).or_insert_with(|| {
            let mut line = Line::limited(text, MOST);
            line.place(0, false);
            line
        })
    }

    pub fn leave(&mut self) {
        if let Some(index) = self.current.take() {
            self.typed(index).finish_composing();
            self.keep(index);
        }
        self.is_selecting = false;
    }

    fn enter(&mut self, index: usize, skin: &Skin) -> Then {
        if self.current == Some(index) {
            return Then::Nothing;
        }
        self.leave();
        self.typed(index).start_step();
        self.current = Some(index);
        self.bring_into_view(index, skin);
        Then::Entered(index)
    }

    /// From what is before the list or after it.
    pub fn enter_from(&mut self, end: bool, skin: &Skin) -> Then {
        match self.captions.len() {
            0 => Then::Nothing,
            count => self.enter(if end { count - 1 } else { 0 }, skin),
        }
    }

    fn step(&mut self, back: bool, skin: &Skin) -> Then {
        let next = self.current.and_then(|index| if back { index.checked_sub(1) } else { Some(index + 1) });
        match next.filter(|index| *index < self.captions.len()) {
            Some(index) => self.enter(index, skin),
            None => {
                self.leave();
                Then::Leave { back }
            }
        }
    }

    /// Takes over what was typed. True when it is another text.
    fn keep(&mut self, index: usize) -> bool {
        let text = self.typed[&index].text();
        let is_other = self.captions[index].text != text;
        if is_other {
            self.captions[index].text = text;
        }
        is_other
    }

    // Letters

    fn after(&mut self, index: usize, did: Did, skin: &Skin) -> Option<Then> {
        if did == Did::Nothing {
            return None;
        }
        let is_other = self.keep(index);
        self.bring_into_view(index, skin);
        Some(match did {
            Did::Copied(text) => Then::Copy(text),
            Did::Cut(text) => Then::CutOut(text),
            Did::Paste => Then::Paste,
            _ if is_other => Then::Edited,
            _ => Then::Nothing,
        })
    }

    pub fn text(&mut self, text: &str, skin: &Skin) -> Then {
        let Some(index) = self.current else { return Then::Nothing };
        self.typed(index).insert(text);
        self.after(index, Did::Changed, skin).unwrap_or(Then::Nothing)
    }

    pub fn compose(&mut self, text: &str, caret: usize, skin: &Skin) {
        let Some(index) = self.current else { return };
        self.typed(index).compose(text, caret);
        self.bring_into_view(index, skin);
    }

    pub fn key(&mut self, code: u32, held: Modifiers, skin: &Skin) -> Option<Then> {
        let index = self.current?;
        let plain = !held.ctrl && !held.alt;
        let is_mac = keys::here() == System::Mac;
        match code {
            keys::TAB if plain => return Some(self.step(held.shift, skin)),
            keys::ENTER if !held.alt => return Some(self.step(false, skin)),
            keys::UP | keys::DOWN if plain || is_mac && !held.ctrl => {
                self.move_in_lines(index, code == keys::UP, held.shift, skin);
                return Some(Then::Nothing);
            }
            _ if keys::opens_menu(code, held) => {
                let at = self.caret_area(skin)?;
                return Some(self.menu(index, Point { x: at.x, y: at.bottom() }, None, skin));
            }
            _ => {}
        }
        let row = self.row(index, skin);
        let did = self.typed(index).key(code, held, row);
        self.after(index, did, skin)
    }

    fn menu(&mut self, index: usize, at: Point, entered: Option<usize>, skin: &Skin) -> Then {
        Then::Menu { menu: self.typed(index).menu(at, &*skin.words), entered }
    }

    pub fn menu_chosen(&mut self, id: &str, skin: &Skin) -> Then {
        let Some(index) = self.current else { return Then::Nothing };
        let did = self.typed(index).menu_chosen(id).unwrap_or(Did::Nothing);
        self.after(index, did, skin).unwrap_or(Then::Nothing)
    }

    /// The one that the caret is in.
    fn row(&mut self, index: usize, skin: &Skin) -> Row {
        let (text, lines) = (self.shown(index), self.lines(index, skin).to_vec());
        let caret = self.typed(index).caret();
        let line = line_of(&lines, caret);
        let reads_left = reads_left_at(&edges(&text, &lines[line], skin), caret - lines[line].start, skin.right_to_left);
        Row { start: lines[line].start, end: end_of(&lines, line), reads_left }
    }

    fn move_in_lines(&mut self, index: usize, up: bool, extends: bool, skin: &Skin) {
        let (text, lines) = (self.shown(index), self.lines(index, skin).to_vec());
        let caret = self.typed(index).caret();
        let line = line_of(&lines, caret);
        let next = if up { line.checked_sub(1) } else { Some(line + 1).filter(|line| *line < lines.len()) };
        let to = match (next, keys::here()) {
            (Some(next), _) => {
                let from = self.start_of(&text, &lines[line], skin) + carets(&text, &lines[line], skin)[caret - lines[line].start];
                self.place_in(&text, &lines, next, from, skin)
            }
            // Beyond the first and the last line there is only the start and the end, but not in Windows.
            (None, System::Windows) => return,
            (None, System::Linux) if lines.len() == 1 => return,
            _ if up => 0,
            _ => text.chars().count(),
        };
        self.typed(index).place(to, extends);
    }

    /// How far a line starts from the left of the inside.
    fn start_of(&self, text: &str, line: &Range<usize>, skin: &Skin) -> i32 {
        if !skin.right_to_left {
            return 0;
        }
        let (inside, line) = (self.area.w - skin.px(INSIDE) * 2, slice(text, line));
        // The space at its end can be on the left or on the right, and does not count.
        let letters = line.trim_end().chars().count();
        let edges = skin.with_fonts(|fonts| fonts.edges(&line, &body(&skin.look)));
        let right = edges.iter().take(letters).map(|(a, b)| *a.max(b)).max().unwrap_or(0);
        (inside - right - 1).max(0)
    }

    /// The place between letters of a line that is closest to a place of the inside.
    fn place_in(&self, text: &str, lines: &[Range<usize>], line: usize, x: i32, skin: &Skin) -> usize {
        let x = x - self.start_of(text, &lines[line], skin);
        (lines[line].start + closest(&edges(text, &lines[line], skin), x)).min(end_of(lines, line))
    }

    pub fn caret_area(&self, skin: &Skin) -> Option<Rect> {
        let index = self.current?;
        let caret = self.typed.get(&index)?.caret();
        let (text, lines) = self.lines.get(&index)?;
        let line = line_of(lines, caret);
        let y = self.area.y - self.above + self.heights.get(self.top..index)?.iter().sum::<i32>();
        let at = self.box_of(index, y, skin);
        let x = at.x + skin.px(INSIDE) + self.start_of(text, &lines[line], skin) + carets(text, &lines[line], skin)[caret - lines[line].start];
        Some(Rect::new(x, at.y + skin.px(ROOM) / 2 + skin.px(LINE) * line as i32, skin.px(1), skin.px(LINE)))
    }

    // The mouse

    fn letter_at(&mut self, index: usize, at: Rect, p: Point, skin: &Skin) -> usize {
        let (text, lines) = (self.shown(index), self.lines(index, skin).to_vec());
        let line = ((p.y - at.y - skin.px(ROOM) / 2) / skin.px(LINE)).clamp(0, lines.len() as i32 - 1) as usize;
        self.place_in(&text, &lines, line, p.x - at.x - skin.px(INSIDE), skin)
    }

    fn box_at(&mut self, p: Point, skin: &Skin) -> Option<(usize, Rect)> {
        if !self.area.contains(p) {
            return None;
        }
        self.rows(skin).into_iter().map(|(index, y)| (index, self.box_of(index, y, skin))).find(|(_, area)| area.contains(p))
    }

    pub fn is_held(&self) -> bool {
        self.is_selecting || self.bar_held.is_some()
    }

    pub fn cursor(&self, p: Point, skin: &Skin) -> Cursor {
        let rows = (self.top..self.captions.len()).scan(self.area.y - self.above, |y, index| {
            let area = self.box_of(index, *y, skin);
            *y = area.bottom();
            (area.y <= p.y).then_some(area)
        });
        let is_over_box = self.area.contains(p) && rows.last().is_some_and(|area| area.contains(p));
        if self.is_selecting || self.bar_held.is_none() && is_over_box { Cursor::Text } else { Cursor::Arrow }
    }

    pub fn mouse(&mut self, mouse: Mouse, skin: &Skin) -> Then {
        let p = mouse.at;
        match mouse.what {
            What::Wheel(away) => self.scroll(if away { -skin.px(WHEEL) } else { skin.px(WHEEL) }, skin),
            What::Press(MouseButton::Left, clicks) => return self.press(p, clicks, mouse.held, skin),
            What::Press(MouseButton::Right, _) => return self.press_right(p, skin),
            What::Move => self.moved(p, skin),
            What::Release(MouseButton::Left) => (self.is_selecting, self.bar_held) = (false, None),
            _ => {}
        }
        Then::Nothing
    }

    fn press(&mut self, p: Point, clicks: u32, held: Modifiers, skin: &Skin) -> Then {
        if let Some((thumb, most)) = self.bar(skin).filter(|_| !self.area.contains(p)) {
            // Beside the thumb it jumps there first.
            if !(thumb.y..thumb.bottom()).contains(&p.y) {
                let part = f64::from(p.y - self.area.y - thumb.h / 2) / f64::from((self.area.h - thumb.h).max(1));
                self.scroll_to((part * f64::from(most)).round() as i32, skin);
            }
            self.bar_held = Some((p.y, self.offset()));
            return Then::Nothing;
        }
        let Some((index, area)) = self.box_at(p, skin) else { return Then::Nothing };
        let to = self.letter_at(index, area, p, skin);
        let then = self.enter(index, skin);
        let typed = self.typed(index);
        match clicks {
            1 => typed.place(to, held.shift),
            2 => typed.select_word(to),
            _ => typed.select_all(),
        }
        self.is_selecting = clicks == 1;
        then
    }

    fn press_right(&mut self, p: Point, skin: &Skin) -> Then {
        let Some((index, area)) = self.box_at(p, skin) else { return Then::Nothing };
        let to = self.letter_at(index, area, p, skin);
        let entered = (self.enter(index, skin) == Then::Entered(index)).then_some(index);
        self.typed(index).point_at(to);
        self.keep(index);
        self.is_selecting = false;
        self.menu(index, p, entered, skin)
    }

    fn moved(&mut self, p: Point, skin: &Skin) {
        if let (Some((from, at)), Some((thumb, most))) = (self.bar_held, self.bar(skin)) {
            let travel = f64::from((self.area.h - thumb.h).max(1));
            self.scroll_to(at + (f64::from(p.y - from) * f64::from(most) / travel).round() as i32, skin);
        } else if let Some(index) = self.current.filter(|_| self.is_selecting) {
            let row = self.rows(skin).into_iter().find(|row| row.0 == index);
            if let Some((_, y)) = row {
                let to = self.letter_at(index, self.box_of(index, y, skin), p, skin);
                self.typed(index).place(to, true);
            }
        }
    }

    // Drawing

    /// `to` only draws inside of the list.
    pub fn draw(&mut self, to: &mut Canvas, icons: &mut Icons, skin: &Skin, is_enabled: bool) {
        if self.captions.is_empty() {
            return;
        }
        // Everything is measured first, because the letters can only be borrowed once.
        let all: Vec<Drawn> = self.rows(skin).into_iter().map(|(index, y)| self.drawn(index, y, skin)).collect();
        let mut fonts = skin.fonts.borrow_mut();
        let mut ink = Ink { to, look: &skin.look, fonts: &mut *fonts, icons };
        for row in all {
            row.draw(&mut ink, skin, is_enabled);
        }
        if let Some((thumb, _)) = self.bar(skin) {
            ink.to.fill_round(thumb, thumb.w as f32 / 2.0, faded(ink.look.text, 139));
        }
    }

    fn drawn(&mut self, index: usize, y: i32, skin: &Skin) -> Drawn {
        let (text, lines) = (self.shown(index), self.lines(index, skin).to_vec());
        let area = self.box_of(index, y, skin);
        let time = Rect::new(area.x + skin.px(2), y + skin.px(GAP), area.w - skin.px(2) * 2, skin.px(16));
        let starts = lines.iter().map(|line| self.start_of(&text, line, skin)).collect();
        let marks = self.current.filter(|current| *current == index).map(|_| &self.typed[&index]).map(|line| Marks { caret: line.caret(), selection: line.selection(), composed: line.composed() });
        Drawn { area, time, when: format_time(self.captions[index].from), lines: lines.iter().map(|line| slice(&text, line)).collect(), places: lines, starts, marks }
    }
}

struct Marks {
    caret: usize,
    selection: Range<usize>,
    composed: Range<usize>,
}

struct Drawn {
    area: Rect,
    time: Rect,
    when: String,
    lines: Vec<String>,
    places: Vec<Range<usize>>,
    starts: Vec<i32>,
    /// In the box that has the keyboard.
    marks: Option<Marks>,
}

impl Drawn {
    fn draw(self, ink: &mut Ink, skin: &Skin, is_enabled: bool) {
        let look = &skin.look;
        let side = if skin.right_to_left { Side::Right } else { Side::Left };
        ink.text(&self.when, &Style::plain(12.0 * look.scale), self.time, side, secondary(look));
        let (area, radius) = (self.area, CONTROL_RADIUS as f32 * look.scale);
        ink.control(area, look.ink(15, 13));
        ink.to.edge(area, radius, look);
        let current = self.marks.filter(|_| is_enabled);
        if current.is_some() {
            let below = area.bottom() - look.px(2);
            ink.to.fill_round_with(area, radius, |_, y| if y >= below { look.accent } else { faded(look.accent, 0) });
        }
        let (style, high) = (body(look), look.px(LINE));
        let color = if is_enabled { look.text } else { look.muted };
        for (i, text) in self.lines.iter().enumerate() {
            let at = Rect::new(area.x + look.px(INSIDE) + self.starts[i], area.y + look.px(ROOM) / 2 + high * i as i32, 0, high);
            let place = &self.places[i];
            if let Some(marks) = &current {
                let edges = ink.fonts.edges(text, &style);
                let inside = |range: &Range<usize>| range.start.max(place.start).min(place.end) - place.start..range.end.max(place.start).min(place.end) - place.start;
                for (left, right) in parts(&edges, inside(&marks.selection)) {
                    ink.to.fill(Rect::edges(at.x + left, at.y, at.x + right, at.bottom()), faded(look.accent, 90));
                }
                for (left, right) in parts(&edges, inside(&marks.composed)) {
                    ink.to.fill(Rect::edges(at.x + left, at.bottom() - look.px(1), at.x + right, at.bottom()), look.text);
                }
            }
            ink.text(text, &style, at, Side::Left, color);
            if let Some(marks) = current.as_ref().filter(|marks| line_of(&self.places, marks.caret) == i) {
                let x = line::carets(&ink.fonts.edges(text, &style)).get(marks.caret - place.start).copied().unwrap_or(0);
                ink.to.fill(Rect::new(at.x + x, at.y, look.px(1), high), look.text);
            }
        }
    }
}

fn row_height(skin: &Skin, lines: usize) -> i32 {
    skin.px(GAP) + skin.px(TIME) + skin.px(LINE) * lines as i32 + skin.px(ROOM)
}

fn edges(text: &str, line: &Range<usize>, skin: &Skin) -> Vec<(i32, i32)> {
    let mut all = skin.with_fonts(|fonts: &mut dyn Fonts| fonts.edges(&slice(text, line), &body(&skin.look)));
    all.resize(line.len(), all.last().map_or((0, 0), |last| (last.1, last.1)));
    all
}

fn carets(text: &str, line: &Range<usize>, skin: &Skin) -> Vec<i32> {
    line::carets(&edges(text, line, skin))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broken(text: &str, width: i32) -> Vec<String> {
        let lines = wrapped(text, width, &mut |text| text.chars().count() as i32);
        assert_eq!(lines.iter().map(|line| slice(text, line)).collect::<String>(), text);
        lines.iter().map(|line| slice(text, line)).collect()
    }

    #[test]
    fn long_texts_are_broken_between_words() {
        assert_eq!(broken("one two three", 7), ["one two ", "three"]);
        assert_eq!(broken("one two three", 13), ["one two three"]);
        assert_eq!(broken("abcdefgh ij", 3), ["abc", "def", "gh ", "ij"]);
        assert_eq!(broken("a   ", 1), ["a   "]);
        assert_eq!(broken("", 5), [""]);
        assert_eq!(broken("これは長い字幕です", 4), ["これは長", "い字幕で", "す"]);
        // A mark stays with its letter.
        assert_eq!(broken("abe\u{301}d", 3), ["ab", "e\u{301}d"]);
    }

    #[test]
    fn the_caret_is_in_one_line() {
        let lines = [0..4, 4..9];
        assert_eq!([0, 3, 4, 9].map(|caret| line_of(&lines, caret)), [0, 0, 1, 1]);
        assert_eq!((end_of(&lines, 0), end_of(&lines, 1)), (3, 9));
    }
}
