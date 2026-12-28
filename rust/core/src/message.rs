//! A card with text where the previews are: what was copied, what went wrong, or what to do next.

use crate::canvas::Canvas;
use crate::geometry::{Point, Rect};
use crate::icons::IconCache;
use crate::image::Image;
use crate::look::{Color, Look, CONTROL_RADIUS};
use crate::readable::{Readable, Role};
use crate::read_text::direction;
use crate::text::{Fonts, Style};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    Warning,
    Error,
}

/// Already in the language of the user.
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub color: Option<Color>,
    pub picture: Option<Image>,
    /// What the button says.
    pub action: Option<String>,
}

pub struct Card {
    pub picture: Image,
    pub close: Option<Rect>,
    pub action: Option<Rect>,
    /// What it says, in the language of the user.
    pub action_name: String,
    /// What is on it besides these two. Its names are English.
    pub named: Vec<Readable>,
}

/// A message that has nothing but text can take the place of another one like it.
impl Message {
    pub fn is_only_text(&self) -> bool {
        self.color.is_none() && self.picture.is_none()
    }
}

fn named_texts(title: (&str, Rect), body: (&str, Rect)) -> impl Iterator<Item = Readable> {
    let all = [("Toast title", title), ("Toast message", body)];
    all.map(|(name, (text, place))| Readable::new(Role::Text, name, text.trim(), place)).into_iter().filter(|text| !text.help.is_empty())
}

const LINE: i32 = 20;
const FONT: f32 = 14.0;

/// Breaks text into lines that are not wider than this. What does not fit in the last one ends with "…".
pub fn wrap(fonts: &mut dyn Fonts, text: &str, style: &Style, width: i32, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in text.replace('\r', "").split('\n') {
        let mut rest = part;
        loop {
            if lines.len() == most {
                let last = lines.pop().unwrap_or_default();
                lines.push(shorten(fonts, &last, style, width));
                return lines;
            }
            let fits = fitting(fonts, rest, style, width);
            if fits == rest.len() {
                lines.push(rest.to_owned());
                break;
            }
            // After the last space that fits, or in the middle of a word that is longer than a line.
            let end = if rest[fits..].starts_with(' ') { fits } else { rest[..fits].rfind(' ').filter(|e| *e > 0).unwrap_or(fits) };
            lines.push(rest[..end].trim_end().to_owned());
            rest = rest[end..].trim_start();
        }
    }
    lines
}

/// How many bytes from the start are not wider than this. At least one character.
fn fitting(fonts: &mut dyn Fonts, text: &str, style: &Style, width: i32) -> usize {
    // Nobody reads more than this in one line, and a huge text would take long to measure.
    let text = &text[..text.char_indices().nth(400).map_or(text.len(), |(at, _)| at)];
    if fonts.measure(text, style).0 <= width {
        return text.len();
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, c)| at + c.len_utf8()).collect();
    let fit = ends.partition_point(|end| fonts.measure(&text[..*end], style).0 <= width);
    ends[fit.max(1) - 1]
}

fn shorten(fonts: &mut dyn Fonts, line: &str, style: &Style, width: i32) -> String {
    let room = (width - fonts.measure("…", style).0).max(1);
    let end = fitting(fonts, line, style, room);
    format!("{}…", line[..end].trim_end())
}

const MOST_OF_TITLE: usize = 140;
const MOST_OF_BODY: usize = 900;

/// Says when something is missing.
fn limited(text: &str, most: usize) -> Cow<'_, str> {
    let text = text.trim();
    let end = if most == MOST_OF_TITLE { "..." } else { "\n... Details shortened." };
    text.char_indices().nth(most).map_or(text.into(), |(at, _)| format!("{}{end}", text[..at].trim_end()).into())
}

/// A title and what is under it, broken into lines.
pub struct Text {
    whole: (String, String),
    title: Vec<String>,
    body: Vec<String>,
    pub width: i32,
    pub height: i32,
    pub is_right_to_left: bool,
}

pub fn text(title: &str, body: &str, look: &Look, fonts: &mut dyn Fonts, most: i32) -> Text {
    let is_right_to_left = direction(title).or_else(|| direction(body)) == Some(true);
    let whole = [title, body];
    let mut lines = |text: &str, letters, style, most_lines| if text.is_empty() { vec![] } else { wrap(fonts, &limited(text, letters), style, most, most_lines) };
    let (bold, plain) = (Style::bold(FONT * look.scale), Style::plain(FONT * look.scale));
    let (title, body) = (lines(title, MOST_OF_TITLE, &bold, 2), lines(body, MOST_OF_BODY, &plain, 5));
    let all = title.iter().map(|l| (l, &bold)).chain(body.iter().map(|l| (l, &plain)));
    let width = all.map(|(line, style)| fonts.measure(line, style).0).max().unwrap_or(0);
    let gap = if title.is_empty() || body.is_empty() { 0 } else { look.px(2) };
    let height = (title.len() + body.len()) as i32 * look.px(LINE) + gap;
    Text { whole: whole.map(str::to_owned).into(), title, body, width, height, is_right_to_left }
}

impl Text {
    pub fn named(&self, at: Point, look: &Look) -> Vec<Readable> {
        let title = Rect::new(at.x, at.y, self.width, self.title.len() as i32 * look.px(LINE));
        let h = self.body.len() as i32 * look.px(LINE);
        named_texts((&self.whole.0, title), (&self.whole.1, Rect::new(at.x, at.y + self.height - h, self.width, h))).collect()
    }

    pub fn draw(&self, picture: &mut Image, at: Point, look: &Look, fonts: &mut dyn Fonts) {
        let (w, h) = (picture.width, picture.height);
        let mut to = Canvas::new(&mut picture.pixels, w, h, Rect::new(0, 0, w, h));
        let (bold, plain) = (Style::bold(FONT * look.scale), Style::plain(FONT * look.scale));
        let mut y = at.y;
        let lines = self.title.iter().map(|l| (l, &bold, look.text)).chain(self.body.iter().map(|l| (l, &plain, look.quiet())));
        for (i, (line, style, color)) in lines.enumerate() {
            if i > 0 && i == self.title.len() {
                y += look.px(2);
            }
            let text = fonts.draw(line, style);
            let x = if self.is_right_to_left { at.x + self.width - text.width } else { at.x };
            to.fill_mask(&text.cover, Rect::new(x, y + (look.px(LINE) - text.height) / 2, text.width, text.height), color);
            y += look.px(LINE);
        }
    }
}

pub fn draw(message: &Message, look: &Look, fonts: &mut dyn Fonts, icons: &mut IconCache, can_close: bool) -> Card {
    let px = |size: i32| look.px(size);
    let (bold, plain) = (Style::bold(FONT * look.scale), Style::plain(FONT * look.scale));

    let icon = if message.kind == Kind::Plain { 0 } else { 16 };
    let swatch = if message.color.is_some() { 28 } else { 0 };
    let inline = message.picture.as_ref().map_or((0, 0, 0), |p| {
        let aspect = f64::from(p.width) / f64::from(p.height.max(1));
        if aspect >= 1.8 { ((f64::from(p.width) / 3.0).clamp(72.0, 112.0) as i32, 40, 8) } else { (44, 44, 4) }
    });
    let before = [icon, swatch, inline.0].iter().filter(|w| **w > 0).map(|w| w + 12).sum::<i32>();
    let close = if can_close { 36 } else { 0 };
    let most = 360 - 16 - 12 - before - close;

    let title = if message.title.is_empty() { vec![] } else { wrap(fonts, &limited(&message.title, MOST_OF_TITLE), &bold, px(most), 2) };
    let body = if message.body.is_empty() { vec![] } else { wrap(fonts, &limited(&message.body, MOST_OF_BODY), &plain, px(most.min(292)), 5) };
    let action = message.action.as_ref().map(|text| (text, fonts.measure(text, &plain)));

    let lines = title.iter().map(|l| (l, &bold)).chain(body.iter().map(|l| (l, &plain)));
    let widest = lines.map(|(line, style)| fonts.measure(line, style).0).max().unwrap_or(0);
    let action_w = action.as_ref().map_or(0, |(_, size)| size.0 + px(24));
    let text_w = widest.max(action_w).max(px(196 - 16 - 12 - before - close));
    let gap = if title.is_empty() || body.is_empty() { 0 } else { 2 };
    let text_h = (title.len() + body.len()) as i32 * px(LINE) + if gap > 0 { px(gap) } else { 0 } + if action.is_some() { px(40) } else { 0 };
    let inner = text_h.max(px(28)).max(if inline.1 > 0 { px(inline.1) } else { 0 });

    let padded = |v: i32| if v > 0 { px(v) } else { 0 };
    let (w, h) = (px(16) + padded(before) + text_w + padded(close) + px(12), inner + px(12) * 2);
    let mut pixels = vec![0xFF00_0000 | u32::from(look.surface.r) << 16 | u32::from(look.surface.g) << 8 | u32::from(look.surface.b); (w * h) as usize];
    let mut to = Canvas::new(&mut pixels, w, h, Rect::new(0, 0, w, h));

    let is_right_to_left = direction(&message.title).or_else(|| direction(&message.body)) == Some(true);
    // Everything but the pictures and signs themselves is the other way around then.
    let turned = |r: Rect| if is_right_to_left { Rect::new(w - r.right(), r.y, r.w, r.h) } else { r };
    let radius = CONTROL_RADIUS as f32 * look.scale;
    let mut named = Vec::new();
    let mut x = px(16);
    if icon > 0 {
        let color = match (message.kind, look.is_dark()) {
            _ if look.has_contrast => look.text,
            (Kind::Warning, true) => Color::rgb(0xFC, 0xE1, 0),
            (Kind::Warning, false) => Color::rgb(0x9D, 0x5D, 0),
            (_, true) => Color::rgb(0xFF, 0x99, 0xA4),
            (_, false) => Color::rgb(0xC4, 0x2B, 0x1C),
        };
        let place = turned(Rect::new(x, px(12) + px(2), px(16), px(16)));
        if message.kind == Kind::Warning {
            to.fill_mask(icons.get("warning", false, place.w), place, color);
        } else {
            to.fill_round(place, place.w as f32 / 2.0, color);
            let cross = place.grow(-px(3));
            to.fill_mask(icons.get("close", false, cross.w), cross, look.surface);
        }
        x += px(28);
    }
    if let Some(color) = message.color {
        let place = turned(Rect::new(x, (h - px(28)) / 2, px(28), px(28)));
        to.fill_round(place, radius, color);
        let help = if message.body.trim().is_empty() { "Color preview." } else { &message.body };
        named.push(Readable::new(Role::Picture, "Toast color swatch", help, place));
        x += px(40);
    }
    if let Some(picture) = &message.picture {
        let place = turned(Rect::new(x, (h - px(inline.1)) / 2, px(inline.0), px(inline.1)));
        to.fill_round(place, radius, look.hover);
        to.edge(place, radius, look);
        named.push(Readable::new(Role::Picture, "Inline toast preview", "Preview image shown inside this notification.", place));
        let room = place.grow(-px(inline.2));
        let share = (f64::from(room.w) / f64::from(picture.width.max(1))).min(f64::from(room.h) / f64::from(picture.height.max(1)));
        let fit = |size: i32, most: i32| ((f64::from(size) * share).round() as i32).clamp(1, most.max(1));
        let small = picture.scaled(fit(picture.width, room.w), fit(picture.height, room.h), look.surface);
        let at = Rect::new(room.x + (room.w - small.width) / 2, room.y + (room.h - small.height) / 2, small.width, small.height);
        to.fill_round_with(at, 0.0, |x, y| {
            let [b, g, r, _] = small.pixels[((y - at.y) * at.w + x - at.x) as usize].to_le_bytes();
            Color::rgb(r, g, b)
        });
        x += px(inline.0 + 12);
    }

    let mut y = (h - text_h) / 2;
    let lines = title.iter().map(|l| (l, &bold, look.text)).chain(body.iter().map(|l| (l, &plain, look.quiet())));
    let title_h = title.len() as i32 * px(LINE);
    let title_place = Rect::new(x, y, text_w, title_h);
    let body_place = Rect::new(x, y + title_h + if gap > 0 { px(gap) } else { 0 }, text_w, body.len() as i32 * px(LINE));
    named.extend(named_texts((&message.title, turned(title_place)), (&message.body, turned(body_place))));
    for (i, (line, style, color)) in lines.enumerate() {
        if i == title.len() && gap > 0 {
            y += px(gap);
        }
        let text = fonts.draw(line, style);
        to.fill_mask(&text.cover, turned(Rect::new(x, y + (px(LINE) - text.height) / 2, text.width, text.height)), color);
        y += px(LINE);
    }
    let action = action.map(|(text, (text_w, text_h))| {
        let place = turned(Rect::new(x, y + px(8), text_w + px(24), px(32)));
        to.fill_round(place, radius, if look.is_dark() { look.hover } else { look.button });
        to.edge(place, radius, look);
        let mask = fonts.draw(text, &plain);
        to.fill_mask(&mask.cover, Rect::new(place.x + px(12), place.y + (place.h - text_h) / 2, text_w, text_h), look.text);
        place
    });
    let close = can_close.then(|| turned(Rect::new(w - px(12) - px(32) + px(4), px(8), px(32), px(32))));
    Card { picture: Image { pixels, width: w, height: h }, close, action, action_name: message.action.clone().unwrap_or_default(), named }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Boxes;

    #[test]
    fn wraps_between_words_and_shortens_the_last_line() {
        let style = Style::plain(10.0); // each character is 5 wide
        assert_eq!(wrap(&mut Boxes, "one two three", &style, 40, 5), ["one two", "three"]);
        assert_eq!(wrap(&mut Boxes, "abcdefghijkl\nx", &style, 25, 5), ["abcde", "fghij", "kl", "x"]);
        assert_eq!(wrap(&mut Boxes, "one two three four", &style, 40, 2), ["one two", "three…"]);
        assert_eq!(wrap(&mut Boxes, "a\nb\nc", &style, 40, 3), ["a", "b", "c"]);
        assert_eq!(wrap(&mut Boxes, "", &style, 40, 3), [""]);
    }

    #[test]
    fn long_texts_say_that_they_are_shortened() {
        assert_eq!(limited(" short\n", MOST_OF_BODY), "short");
        assert_eq!(limited(&"x".repeat(MOST_OF_BODY), MOST_OF_BODY).len(), MOST_OF_BODY);
        assert_eq!(limited(&format!("{} y", "x".repeat(899)), MOST_OF_BODY), format!("{}\n... Details shortened.", "x".repeat(899)));
        assert_eq!(limited(&"x".repeat(200), MOST_OF_TITLE), format!("{}...", "x".repeat(140)));
    }

    #[test]
    fn a_card_says_what_is_on_it() {
        let look = Look::new(true, Color::rgb(76, 194, 255), 1.0);
        let message = Message { title: "Saved".into(), body: "word ".repeat(300), color: Some(Color::rgb(1, 2, 3)), ..Default::default() };
        let named = draw(&message, &look, &mut Boxes, &mut IconCache::default(), true).named;
        let names: Vec<&str> = named.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(names, ["Toast color swatch", "Toast title", "Toast message"]);
        // Also what did not fit.
        assert_eq!((named[1].help.as_str(), named[2].help.as_str()), ("Saved", message.body.trim()));
        assert!(named[1].place.bottom() <= named[2].place.y && named[0].place.right() <= named[1].place.x);
    }

    #[test]
    fn cards_hold_everything_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let look = Look::new(true, Color::rgb(76, 194, 255), scale);
            let card = |m: Message| draw(&m, &look, &mut Boxes, &mut IconCache::default(), true);
            let picture = Image { pixels: vec![0; 360 * 120], width: 360, height: 120 };
            for message in [
                Message { title: "Color copied".into(), body: "FF00AA".into(), color: Some(Color::rgb(255, 0, 170)), ..Default::default() },
                Message { title: "x".repeat(300), body: "word ".repeat(400), kind: Kind::Error, action: Some("Open settings".into()), ..Default::default() },
                Message { title: "ملف".into(), picture: Some(picture), kind: Kind::Warning, ..Default::default() },
            ] {
                let made = card(message);
                let all = Rect::new(0, 0, made.picture.width, made.picture.height);
                assert!(all.w >= look.px(196) - 8 && all.w <= look.px(360) + 8 && all.h <= look.px(24 + 7 * 20 + 2 + 40) + 8, "{all:?}");
                for part in made.action.into_iter().chain(made.close).chain(made.named.iter().map(|part| part.place)) {
                    assert_eq!(part.intersect(all), part);
                }
            }
        }
    }
}
