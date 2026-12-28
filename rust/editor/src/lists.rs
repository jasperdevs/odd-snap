//! The popups with something to search in: all fonts, and all emojis. As in `RegionOverlayForm.Paint.Pickers.cs`.

use crate::ink::{body, faded, secondary, Ink, ScrollBar, Side};
use crate::line::Line;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_core::text::{Fonts, Style};
use std::collections::HashMap;

const EMOJIS: &str = include_str!("../data/emojis.tsv");
const ROWS_OF_FONTS: usize = 8;
pub const COLUMNS: usize = 8;
const ROWS_OF_EMOJIS: usize = 4;
/// How large an emoji is drawn.
const EMOJI: i32 = 24;

/// Every emoji with this in its name. Its names are in English.
pub fn emojis(search: &str) -> Vec<&'static str> {
    let search = search.to_lowercase();
    EMOJIS.lines().filter_map(|line| line.split_once('\t')).filter(|(_, names)| names.to_lowercase().contains(&search)).map(|(emoji, _)| emoji).collect()
}

/// Favorites first. A font is found when each word is somewhere in its name.
pub fn fonts(all: &[String], search: &str, is_favorite: impl Fn(&str) -> bool) -> Vec<String> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<String> = all.iter().filter(|name| words.iter().all(|word| name.to_lowercase().contains(word))).cloned().collect();
    found.sort_by_key(|name| !is_favorite(name));
    found
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Search,
    /// One of what is found, counted from the first of all.
    Item(usize),
    Star(usize),
    Scroll,
}

/// Where a list and its search box are. Fonts have rows, emojis also columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub area: Rect,
    scale: f32,
    has_emojis: bool,
}

impl Layout {
    pub fn size(look: &Look, has_emojis: bool) -> (i32, i32) {
        let (gap, row) = (look.px(8), look.px(32));
        if has_emojis {
            (COLUMNS as i32 * (row + gap) + gap + look.px(4), row + gap + ROWS_OF_EMOJIS as i32 * (row + gap) + gap)
        } else {
            (look.px(260), gap * 3 + row + ROWS_OF_FONTS as i32 * row)
        }
    }

    pub fn new(look: &Look, area: Rect, has_emojis: bool) -> Self {
        Self { area, scale: look.scale, has_emojis }
    }

    fn px(&self, size: i32) -> i32 {
        ((size as f32 * self.scale).round() as i32).max(1)
    }

    pub fn search(&self) -> Rect {
        let gap = self.px(8);
        Rect::new(self.area.x + gap, self.area.y + gap, self.area.w - gap * 2, self.px(32))
    }

    fn top(&self) -> i32 {
        self.search().bottom() + self.px(8)
    }

    fn rows(&self) -> usize {
        if self.has_emojis { ROWS_OF_EMOJIS } else { ROWS_OF_FONTS }
    }

    fn columns(&self) -> usize {
        if self.has_emojis { COLUMNS } else { 1 }
    }

    /// The last row that can be at the top.
    pub fn last_first(&self, count: usize) -> usize {
        count.div_ceil(self.columns()).saturating_sub(self.rows())
    }

    pub fn scroll_bar(&self, first: usize, count: usize) -> Option<ScrollBar> {
        let row = if self.has_emojis { self.px(32) + self.px(8) } else { self.px(32) };
        let all = count.div_ceil(self.columns());
        let bar = ScrollBar { x: self.area.right() - self.px(8), y: self.top() + 4, h: self.rows() as i32 * row - 8, first, seen: self.rows(), all };
        (all > self.rows()).then_some(bar)
    }

    /// Where the item at this place of those that are seen is.
    fn item(&self, place: usize) -> Rect {
        let (row, gap, i) = (self.px(32), self.px(8), place as i32);
        if self.has_emojis {
            let columns = COLUMNS as i32;
            return Rect::new(self.area.x + gap + i % columns * (row + gap), self.top() + i / columns * (row + gap), row, row);
        }
        Rect::new(self.area.x + gap, self.top() + i * row, self.area.w - gap * 2, row)
    }

    fn star(&self, row: Rect) -> Rect {
        let wide = self.px(32);
        Rect::new(self.area.right() - self.px(12) - wide, row.y, wide - self.px(8), row.h)
    }

    pub fn part_at(&self, p: Point, first: usize, count: usize) -> Option<Part> {
        if p.y < self.top() {
            return Some(Part::Search);
        }
        if let Some(bar) = self.scroll_bar(first, count).filter(|_| !self.has_emojis) {
            if Rect::new(bar.x - 4, bar.y, 12, bar.h).contains(p) {
                return Some(Part::Scroll);
            }
        }
        // The space after an emoji belongs to it.
        let reach = if self.has_emojis { self.px(8) } else { 0 };
        let hit = |place: &usize| {
            let area = self.item(*place);
            Rect::new(area.x, area.y, area.w + reach, area.h + reach).contains(p)
        };
        let place = (0..self.rows() * self.columns()).find(hit)?;
        let index = first * self.columns() + place;
        if index >= count {
            return None;
        }
        Some(if !self.has_emojis && self.star(self.item(place)).contains(p) { Part::Star(index) } else { Part::Item(index) })
    }

    fn draw_search(&self, ink: &mut Ink, search: &Line, hint: &str) {
        let (area, look, font) = (self.search(), ink.look, body(ink.look));
        ink.control(area, look.hover);
        // A line in the accent color that follows the round corners below.
        let (line, radius) = (self.px(2), CONTROL_RADIUS as f32 * self.scale);
        let from = area.bottom() - line;
        ink.to.fill_round_with(area, radius, |_, y| if y >= from { look.accent } else { faded(look.accent, 0) });

        let inside = Rect::edges(area.x + self.px(12), area.y, area.right() - self.px(8), area.bottom());
        let shown = search.shown();
        let carets = ink.fonts.carets(&shown, &font);
        // A long text moves to the left, so its end is seen.
        let caret = carets.get(search.caret()).copied().unwrap_or(0);
        let shift = (caret - inside.w).max(0);
        if shown.is_empty() {
            let hint = ink.shortened(hint, &font, inside.w);
            ink.text(&hint, &font, inside, Side::Left, look.muted);
        } else {
            for (left, right) in crate::line::parts(&ink.fonts.edges(&shown, &font), search.selection()) {
                let part = Rect::edges(inside.x + left - shift, area.y + self.px(7), inside.x + right - shift, area.bottom() - self.px(7));
                ink.to.fill(part.intersect(inside), faded(look.accent, 90));
            }
            let mask = ink.fonts.draw(&shown, &font);
            let at = Rect::new(inside.x, area.y + (area.h - mask.height) / 2, (mask.width - shift).min(inside.w).max(0), mask.height);
            ink.to.fill_mask(&cut(&mask.cover, mask.width, shift, at.w), at, look.text);
        }
        ink.to.fill(Rect::new(inside.x + caret - shift, area.y + self.px(8), self.px(1), area.h - self.px(8) * 2), look.text);
    }

    pub fn draw_fonts(&self, ink: &mut Ink, list: &FontList, search: &Line, hint: &str) {
        let look = ink.look;
        ink.surface(self.area);
        self.draw_search(ink, search, hint);
        for (place, name) in list.found.iter().skip(list.first).take(ROWS_OF_FONTS).enumerate() {
            let (row, is_hovered, is_favorite) = (self.item(place), list.hovered == Some(list.first + place), (list.is_favorite)(name));
            if *name == list.chosen || is_hovered {
                ink.control(Rect::new(row.x, row.y + 1, row.w, row.h - 2), look.hover);
            }
            if *name == list.chosen {
                let (wide, high) = (3.0 * self.scale, 16.0 * self.scale);
                ink.round((row.x as f32, row.y as f32 + (row.h as f32 - high) / 2.0, wide, high), wide / 2.0, look.accent);
            }
            // Each in itself.
            let font = Style { family: Some(name.clone()), ..body(look) };
            let area = Rect::new(row.x + self.px(12), row.y, row.w - self.px(12) - self.px(32), row.h);
            let label = ink.shortened(name, &font, area.w);
            ink.text(&label, &font, area, Side::Left, look.text);
            if is_favorite || is_hovered {
                ink.icon("star", is_favorite, self.px(16), self.star(row), if is_favorite { look.text } else { secondary(look) });
            }
        }
        if let Some(bar) = self.scroll_bar(list.first, list.found.len()) {
            ink.scroll_bar(bar);
        }
    }

    pub fn draw_emojis(&self, ink: &mut Ink, list: &EmojiList, search: &Line, hint: &str, pictures: &mut EmojiPictures) {
        let EmojiList { found, first, hovered } = *list;
        let look = ink.look;
        ink.surface(self.area);
        self.draw_search(ink, search, hint);
        for (place, emoji) in found.iter().skip(first * COLUMNS).take(ROWS_OF_EMOJIS * COLUMNS).enumerate() {
            let area = self.item(place);
            if hovered == Some(first * COLUMNS + place) {
                ink.control(area.grow(3), look.hover);
            }
            match pictures.get(ink.fonts, emoji, self.px(EMOJI)) {
                Some(picture) => draw_picture(ink, picture, area),
                None => ink.dot((area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0), area.w as f32 / 2.0 - 5.0, faded(look.text, 18)),
            }
        }
        if let Some(bar) = self.scroll_bar(first, found.len()) {
            ink.scroll_bar(bar);
        }
    }
}

/// The columns of a mask from `shift` on.
pub fn cut(cover: &[u8], width: i32, shift: i32, wide: i32) -> Vec<u8> {
    if wide <= 0 || width <= 0 {
        return Vec::new();
    }
    cover.chunks_exact(width as usize).flat_map(|row| row[shift as usize..(shift + wide) as usize].iter().copied()).collect()
}

/// In the middle of an area. See-through parts of the picture stay so.
fn draw_picture(ink: &mut Ink, picture: &Image, area: Rect) {
    let at = Rect::new(area.x + (area.w - picture.width) / 2, area.y + (area.h - picture.height) / 2, picture.width, picture.height);
    ink.to.fill_round_with(at, 0.0, |x, y| {
        let [b, g, r, a] = picture.pixels[((y - at.y) * picture.width + x - at.x) as usize].to_le_bytes();
        Color::argb(a, r, g, b)
    });
}

pub struct FontList<'a> {
    pub found: &'a [String],
    pub first: usize,
    pub hovered: Option<usize>,
    pub chosen: &'a str,
    pub is_favorite: &'a dyn Fn(&str) -> bool,
}

pub struct EmojiList<'a> {
    pub found: &'a [&'static str],
    /// The first row that is seen.
    pub first: usize,
    pub hovered: Option<usize>,
}

/// Drawn once, because that takes long.
#[derive(Default)]
pub struct EmojiPictures(HashMap<(&'static str, i32), Option<Image>>);

impl EmojiPictures {
    fn get(&mut self, fonts: &mut dyn Fonts, emoji: &'static str, size: i32) -> Option<&Image> {
        self.0.entry((emoji, size)).or_insert_with(|| fonts.emoji(emoji, size)).as_ref()
    }
}

/// Under a button of a bar, in its middle.
pub fn below(look: &Look, anchor: Rect, (w, h): (i32, i32), area: Rect) -> Rect {
    let margin = look.px(8);
    let keep = |v: i32, from: i32, to: i32| v.clamp(from + margin, (from + margin).max(to - margin));
    Rect::new(keep(anchor.x + anchor.w / 2 - w / 2, area.x, area.right() - w), keep(anchor.bottom() + look.px(8), area.y, area.bottom() - h), w, h)
}

/// Under a button of the bar for text, or above the bar when there is no room.
pub fn beside_text(look: &Look, button: Rect, bar: Rect, (w, h): (i32, i32), window: Rect) -> Rect {
    let (gap, margin) = (look.px(8), look.px(8));
    let x = button.x.clamp(window.x + margin, (window.x + margin).max(window.right() - w - margin));
    let y = bar.bottom() + gap;
    let y = if y + h > window.bottom() - margin { (window.y + margin).max(bar.y - h - gap) } else { y };
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look::new(true, Color::rgb(76, 194, 255), 1.0)
    }

    #[test]
    fn emojis_are_found_by_every_name() {
        assert_eq!(emojis("").len(), 226);
        assert_eq!(emojis("GRINNING"), ["😀"]);
        assert!(emojis("happy").len() > 3);
        assert!(emojis("nothing like this").is_empty());
    }

    #[test]
    fn favorite_fonts_are_first() {
        let all: Vec<String> = ["Arial", "Segoe UI", "Segoe UI Emoji", "Verdana"].map(String::from).into();
        let found = |search: &str| fonts(&all, search, |name| name == "Verdana" || name == "Segoe UI Emoji");
        assert_eq!(found(""), ["Segoe UI Emoji", "Verdana", "Arial", "Segoe UI"]);
        assert_eq!(found("ui  SEG"), ["Segoe UI Emoji", "Segoe UI"]);
        assert_eq!(found("ui x"), [""; 0]);
    }

    #[test]
    fn rows_scroll_and_have_a_star() {
        let (w, h) = Layout::size(&look(), false);
        let layout = Layout::new(&look(), Rect::new(0, 0, w, h), false);
        assert_eq!((w, h), (260, 312));
        assert_eq!((layout.last_first(3), layout.last_first(20)), (0, 12));
        let second = Point { x: 60, y: layout.top() + 40 };
        assert_eq!(layout.part_at(second, 5, 20), Some(Part::Item(6)));
        assert_eq!(layout.part_at(Point { x: 222, ..second }, 5, 20), Some(Part::Star(6)));
        assert_eq!(layout.part_at(Point { x: 254, ..second }, 5, 20), Some(Part::Scroll));
        assert_eq!(layout.part_at(second, 0, 1), None);
        assert_eq!(layout.part_at(Point { x: 60, y: 20 }, 0, 1), Some(Part::Search));
        let bar = layout.scroll_bar(0, 20).unwrap();
        assert_eq!((bar.row_at(0), bar.row_at(9999)), (0, 12));
        assert!(layout.scroll_bar(0, 8).is_none());
    }

    #[test]
    fn emojis_are_in_a_grid() {
        let (w, h) = Layout::size(&look(), true);
        let layout = Layout::new(&look(), Rect::new(10, 10, w, h), true);
        assert_eq!((w, h), (332, 208));
        let at = |column: i32, row: i32| Point { x: 18 + column * 40 + 5, y: layout.top() + row * 40 + 5 };
        assert_eq!(layout.part_at(at(3, 1), 2, 226), Some(Part::Item(27)));
        assert_eq!(layout.last_first(226), 25);
    }

    #[test]
    fn popups_stay_in_their_area() {
        let area = Rect::new(0, 0, 800, 600);
        assert_eq!(below(&look(), Rect::new(780, 16, 36, 44), (200, 100), area), Rect::new(592, 68, 200, 100));
        assert_eq!(beside_text(&look(), Rect::new(300, 540, 32, 32), Rect::new(200, 532, 300, 48), (200, 100), area), Rect::new(300, 424, 200, 100));
    }
}
