//! Where the cards of the History page go. All places are known at once, so only the cards that can be seen are made,
//! however many captures there are.

use crate::tabs::Tab;
use std::collections::HashMap;
use std::ops::Range;

/// A heading with the day, and the space around it.
pub const HEADING: f64 = 36.0;
/// The line above every heading but the first.
const LINE: f64 = 16.0;
const GAP: f64 = 6.0;
const ROW_GAP: f64 = 4.0;
const NARROWEST: f64 = 148.0;
const USUAL: f64 = 168.0;
const WIDEST: f64 = 220.0;

/// What a card needs, when it is not the usual height: by the number of its item.
pub type Heights = HashMap<usize, f64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The day of this item, which is the first of it.
    Day(usize),
    Card(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub place: Place,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// From the top to the bottom, and from the start of the line to its end.
    pub places: Vec<Placed>,
    pub height: f64,
    pub columns: usize,
    /// The height of the picture on a card, 0 when the cards have none.
    pub picture: f64,
}

/// About how many lines a text needs, rather too many than too few. A long one shows four until it is opened.
pub fn text_lines(text: &str, width: f64, is_long: bool) -> usize {
    let room = (width - 24.0).max(50.0);
    let wide = |line: &str| line.chars().map(|c| if c < '\u{1100}' { 7.0 } else { 13.0 }).sum::<f64>();
    let lines: usize = text.split('\n').take(8).map(|line| (wide(line) / room).ceil().max(1.0) as usize).sum();
    lines.min(if is_long { 4 } else { 8 })
}

/// How many cards fit next to each other, and how wide they are.
fn columns(width: f64) -> (usize, f64) {
    let least = NARROWEST + GAP;
    if width < least {
        return (1, (width - GAP).max(1.0));
    }
    let most = (width / least).floor().max(1.0);
    let columns = (width / (USUAL + GAP)).round().clamp(1.0, most);
    (columns as usize, ((width / columns).floor() - GAP).clamp(NARROWEST, WIDEST))
}

/// `lines` is how many there are below the title of a card with a picture, or how many a text has. `day` gives the day
/// of an item, when there are headings.
pub fn arrange(tab: Tab, width: f64, count: usize, heights: &Heights, lines: &dyn Fn(usize) -> usize, day: Option<&dyn Fn(usize) -> i64>) -> Layout {
    let has_files = tab.has_files();
    let (columns, card) = if has_files { columns(width) } else { (1, width.max(1.0)) };
    let picture = if has_files { (card * 100.0 / USUAL).round().clamp(88.0, 132.0) } else { 0.0 };
    let gap = if has_files { GAP } else { ROW_GAP };
    let usual = |i: usize| match tab {
        Tab::Text => 56.0 + 18.0 * lines(i) as f64,
        Tab::Colors => 60.0,
        Tab::Codes => 80.0,
        _ => picture + 40.0 + 16.0 * lines(i) as f64,
    };
    let mut places = Vec::with_capacity(count + count / 4);
    let (mut y, mut i, mut last) = (0.0, 0, None);
    while i < count {
        let today = day.map(|day| day(i));
        if today.is_some() && today != last {
            y += if last.is_some() { LINE } else { 0.0 };
            places.push(Placed { place: Place::Day(i), x: 0.0, y, w: width, h: HEADING });
            y += HEADING;
            last = today;
        }
        let end = (i..count.min(i + columns)).take_while(|n| day.is_none_or(|day| Some(day(*n)) == today)).last().map_or(i, |n| n) + 1;
        let height = (i..end).map(|n| heights.get(&n).copied().unwrap_or_else(|| usual(n))).fold(0.0, f64::max);
        for n in i..end {
            places.push(Placed { place: Place::Card(n), x: (n - i) as f64 * (card + GAP), y, w: card, h: height });
        }
        y += height + gap;
        i = end;
    }
    Layout { places, height: y, columns, picture }
}

impl Layout {
    /// The places that are at least partly between these two.
    pub fn between(&self, top: f64, bottom: f64) -> Range<usize> {
        let from = self.places.partition_point(|p| p.y + p.h <= top);
        let to = self.places.partition_point(|p| p.y < bottom);
        from..to.max(from)
    }

    /// The cards to have pictures of: those in the view first, then what comes next when someone scrolls down, then up.
    pub fn pictures_first(&self, top: f64, bottom: f64) -> Vec<usize> {
        let (view, seen) = (bottom - top, self.between(top, bottom));
        let (before, after) = (self.between(top - view, top).start, self.between(bottom, bottom + view).end);
        let order = seen.clone().chain(seen.end..after.max(seen.end)).chain((before..seen.start).rev());
        order.filter_map(|n| if let Place::Card(i) = self.places[n].place { Some(i) } else { None }).collect()
    }

    /// The card that the arrow keys go to.
    pub fn next(&self, from: usize, across: i32, down: i32) -> Option<usize> {
        let find = |i: usize| self.places.iter().find(|p| p.place == Place::Card(i));
        let count = self.places.iter().rev().find_map(|p| if let Place::Card(i) = p.place { Some(i + 1) } else { None })?;
        if down == 0 {
            return from.checked_add_signed(across as isize).filter(|to| *to < count);
        }
        let here = find(from)?;
        let cards = self.places.iter().filter(|p| matches!(p.place, Place::Card(_)));
        // The nearest row, and in it the card that is closest. A day can end with a short row.
        let row = if down > 0 { cards.clone().map(|p| p.y).find(|y| *y > here.y) } else { cards.clone().map(|p| p.y).rfind(|y| *y < here.y) }?;
        let near = cards.filter(|p| p.y == row).min_by(|a, b| (a.x - here.x).abs().total_cmp(&(b.x - here.x).abs()))?;
        if let Place::Card(i) = near.place { Some(i) } else { None }
    }

    pub fn of_card(&self, i: usize) -> Option<&Placed> {
        self.places.iter().find(|p| p.place == Place::Card(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pictures(width: f64, count: usize) -> Layout {
        arrange(Tab::Images, width, count, &Heights::new(), &|_| 1, Some(&|i| -(i as i64) / 5))
    }

    #[test]
    fn cards_fill_the_width() {
        for width in 100..2000 {
            let (columns, card) = columns(f64::from(width));
            assert!((card + GAP) * columns as f64 <= f64::from(width), "{width}");
            assert!(width < 154 || (NARROWEST..=WIDEST).contains(&card), "{width}: {card}");
        }
        assert_eq!(columns(540.0), (3, 174.0));
    }

    #[test]
    fn every_card_has_a_place_of_its_own() {
        let layout = pictures(540.0, 12);
        assert_eq!(layout.places.len(), 12 + 3);
        for (n, a) in layout.places.iter().enumerate() {
            assert!(a.y + a.h <= layout.height);
            for b in &layout.places[n + 1..] {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y, "{a:?} {b:?}");
            }
        }
        assert_eq!(layout.places[6].place, Place::Day(5));
    }

    #[test]
    fn only_what_is_seen_is_made() {
        let layout = pictures(540.0, 50_000);
        for top in [0.0, 5_000.0, layout.height - 600.0] {
            let seen = layout.between(top, top + 600.0);
            assert!((9..40).contains(&seen.len()), "{seen:?}");
            for (n, p) in layout.places.iter().enumerate().skip(seen.start.saturating_sub(50)).take(100) {
                assert_eq!(seen.contains(&n), p.y + p.h > top && p.y < top + 600.0);
            }
        }
        assert!(layout.between(layout.height + 10.0, layout.height + 20.0).is_empty());
        let order = layout.pictures_first(5_000.0, 5_600.0);
        let (first, last) = (order[0], *order.last().unwrap());
        assert!(first > last && order.len() < 90);
    }

    #[test]
    fn a_text_that_was_opened_moves_those_below() {
        let usual = arrange(Tab::Text, 500.0, 3, &Heights::new(), &|_| 2, None);
        let opened = arrange(Tab::Text, 500.0, 3, &Heights::from([(1, 400.0)]), &|_| 2, None);
        assert_eq!((usual.places[2].y, opened.places[2].y, opened.columns), (192.0, 500.0, 1));
    }

    #[test]
    fn texts_are_as_high_as_they_need() {
        assert_eq!([text_lines("", 500.0, false), text_lines("a\nb", 500.0, false), text_lines(&"a".repeat(200), 500.0, false)], [1, 2, 3]);
        assert_eq!(text_lines(&"a".repeat(5000), 500.0, true), 4);
        assert!(text_lines(&"\u{65e5}".repeat(60), 500.0, false) > text_lines(&"a".repeat(60), 500.0, false));
    }

    #[test]
    fn arrows_go_to_the_nearest_card() {
        let layout = pictures(540.0, 12); // rows: 0 1 2, 3 4, 5 6 7, 8 9, 10 11
        assert_eq!(layout.next(2, 0, 1), Some(4));
        assert_eq!(layout.next(4, 0, 1), Some(6));
        assert_eq!(layout.next(6, 0, -1), Some(4));
        assert_eq!((layout.next(0, -1, 0), layout.next(0, 0, -1), layout.next(11, 1, 0), layout.next(11, 0, 1)), (None, None, None, None));
        assert_eq!(layout.next(4, 1, 0), Some(5));
    }
}
