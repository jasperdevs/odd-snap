//! Finds the words someone wants to keep private in a screenshot and paints over them. The pixels are replaced, so
//! nothing can be recovered from the saved picture. Reading text is never perfect, so every choice here prefers covering
//! a little too much over leaving something readable.

use crate::ink::{word_space, Ink, Place};
use crate::private;
use crate::read::Reader;
use fancy_regex::Regex;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::Line;

/// Text that one size misreads or skips is usually right at the other.
const SCALES: [f32; 2] = [2.0, 2.5];
const SECOND_LOOK_SCALES: [f32; 3] = [2.0, 3.0, 1.5];
const MOST_SECOND_LOOKS: usize = 80;

const BLACK: u32 = 0xFF00_0000;

/// Splits "name, *@gmail.com, sk-*" into its parts.
pub fn parse_keywords(text: &str) -> Vec<String> {
    let mut keywords: Vec<String> = Vec::new();
    for keyword in text.split([',', ';', '\r', '\n']).map(str::trim) {
        let says_something = keyword.contains(|c: char| c.is_alphanumeric() || c == '@');
        if says_something && !keywords.iter().any(|known| known.to_lowercase() == keyword.to_lowercase()) {
            keywords.push(keyword.to_owned());
        }
    }
    keywords
}

/// Paints over the keywords, and with `by_itself` over what looks private. Returns how many places were covered. After
/// an error nothing is covered, and the user has to know.
pub fn hide(image: &mut Image, keywords: &str, by_itself: bool, reader: &mut Reader) -> Result<usize, String> {
    let keywords = parse_keywords(keywords);
    if keywords.is_empty() && !by_itself {
        return Ok(0);
    }
    let search = Search::new(&keywords, by_itself)?;
    let ink = Ink::new(image);
    let mut covers = Vec::new();
    let mut read = Vec::new();
    for (pass, scale) in SCALES.into_iter().enumerate() {
        let lines = reader.words(image, scale, pass % 2 == 1)?;
        covers.extend(search.covers(&lines, Some(&ink))?);
        read.extend(lines);
    }
    // Windows sometimes skips a long word in the middle of a line, but can read it on its own.
    for area in skipped_text(&read, &ink).into_iter().take(MOST_SECOND_LOOKS) {
        for scale in SECOND_LOOK_SCALES {
            covers.extend(search.covers(&reader.words_in(image, area, scale)?, Some(&ink))?);
        }
    }

    let covers = merge(covers);
    let whole = Rect::new(0, 0, image.width, image.height);
    for cover in covers.iter().map(|cover| cover.intersect(whole)) {
        for y in cover.y..cover.bottom() {
            let row = (y * image.width) as usize;
            image.pixels[row + cover.x as usize..row + cover.right() as usize].fill(BLACK);
        }
    }
    Ok(covers.len())
}

/// A word with where it starts and ends in its line, counted in letters.
struct Placed {
    from: usize,
    to: usize,
    at: Place,
}

struct Search {
    patterns: Vec<Regex>,
    /// Long enough to recognize even with a wrong letter or two.
    loose: Vec<Vec<char>>,
    by_itself: bool,
}

impl Search {
    fn new(keywords: &[String], by_itself: bool) -> Result<Self, String> {
        let mut loose: Vec<Vec<char>> = Vec::new();
        for piece in keywords.iter().flat_map(|keyword| keyword.split('*')) {
            let piece: Vec<char> = compact(&piece.chars().collect::<Vec<_>>()).into_iter().map(|(c, _)| c).collect();
            if piece.len() >= 6 && !loose.contains(&piece) {
                loose.push(piece);
            }
        }
        let patterns = keywords.iter().map(|keyword| pattern(keyword)).collect::<Result<_, _>>().map_err(|error| error.to_string())?;
        Ok(Self { patterns, loose, by_itself })
    }

    /// One rectangle per match. A match always covers the whole words it touches.
    fn covers(&self, lines: &[Line], ink: Option<&Ink>) -> Result<Vec<Rect>, String> {
        let mut covers = Vec::new();
        for line in lines {
            let mut text: Vec<char> = Vec::new();
            let mut words = Vec::new();
            for word in &line.words {
                if !words.is_empty() {
                    text.push(' ');
                }
                let from = text.len();
                text.extend(word.text.chars());
                words.push(Placed { from, to: text.len(), at: place(word) });
            }
            let hidden = self.hidden(&text, &words, ink).map_err(|error| error.to_string())?;
            let mut i = 0;
            while i < words.len() {
                if !hidden[i] {
                    i += 1;
                    continue;
                }
                let mut at = words[i].at;
                i += 1;
                while i < words.len() && hidden[i] {
                    at = at.union(words[i].at);
                    i += 1;
                }
                // Letters recognition left out entirely still have ink next to the word.
                if let Some(ink) = ink {
                    at = ink.whole_word(at);
                }
                covers.push(at.grow((at.h * 0.2).max(2.0)).ceil());
            }
        }
        Ok(covers)
    }

    fn hidden(&self, text: &[char], words: &[Placed], ink: Option<&Ink>) -> Result<Vec<bool>, fancy_regex::Error> {
        let mut hidden = vec![false; words.len()];
        let mut hide = |from: usize, to: usize| {
            for (hidden, word) in hidden.iter_mut().zip(words) {
                *hidden |= word.from < to && word.to > from;
            }
        };
        if self.by_itself {
            let line: String = text.iter().collect();
            for range in private::find(&line)? {
                hide(line[..range.start].chars().count(), line[..range.end].chars().count());
            }
        }
        let folded: String = text.iter().map(|c| fold(*c)).collect();
        for pattern in &self.patterns {
            for found in pattern.find_iter(&folded) {
                let found = found?;
                hide(folded[..found.start()].chars().count(), folded[..found.end()].chars().count());
            }
        }
        let compact = compact(text);
        for piece in &self.loose {
            for (from, to) in similar(&compact, piece, if piece.len() >= 9 { 2 } else { 1 }) {
                hide(compact[from].1, compact[to - 1].1 + 1);
            }
        }
        // Recognition can split one long word. Pieces without a real space between them belong together.
        for i in 1..words.len() {
            hidden[i] |= hidden[i - 1] && touches(words[i - 1].at, words[i].at, ink);
        }
        for i in (1..words.len()).rev() {
            hidden[i - 1] |= hidden[i] && touches(words[i - 1].at, words[i].at, ink);
        }
        Ok(hidden)
    }
}

fn place(word: &oddsnap_core::read_text::Word) -> Place {
    Place { x: word.x as f32, y: word.y as f32, w: word.w as f32, h: word.h as f32 }
}

/// Ink on the same height as recognized text that no recognized word covers.
fn skipped_text(lines: &[Line], ink: &Ink) -> Vec<Rect> {
    let mut words: Vec<Place> = lines.iter().flat_map(|line| &line.words).map(place).collect();
    words.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut found: Vec<Rect> = Vec::new();
    for line in lines.iter().filter(|line| !line.words.is_empty()) {
        let line = line.words.iter().map(place).reduce(Place::union).unwrap_or(words[0]);
        let (top, bottom) = (line.y, line.bottom());
        let height = bottom - top;
        let (left, right) = (line.x - height * 25.0, line.right() + height * 25.0);
        let same_row: Vec<Place> =
            words.iter().copied().filter(|word| word.bottom().min(bottom) - word.y.max(top) > word.h.min(height) * 0.4).collect();
        for (from, to) in ink.segments(Place::edges(left, top, right, bottom), (height * 0.6).ceil() as i32) {
            // Cut away what was read; a long piece that remains was skipped.
            let (mut start, to) = (from as f32, to as f32);
            let end = Place { x: to, y: top, w: 0.0, h: height };
            for word in same_row.iter().copied().filter(|word| word.right() > from as f32 && word.x < to).chain([end]) {
                if word.x - start > height * 2.0 {
                    let half = height * 0.5;
                    let area = Place::edges(start - half, top - half, word.x + half, bottom + half).ceil().intersect(ink.bounds());
                    let known = |other: &Rect| {
                        let shared = other.intersect(area);
                        shared.w as f32 > area.w as f32 * 0.7 && shared.h as f32 > area.h as f32 * 0.6
                    };
                    if !area.is_empty() && !found.iter().any(known) {
                        found.push(area);
                    }
                }
                start = start.max(word.right());
            }
        }

        // A whole line can be skipped too: look between this line and the next one below it.
        let below = words.iter().filter(|word| word.y > bottom && word.x < right && word.right() > left).map(|word| word.y);
        let next = below.reduce(f32::min).unwrap_or(bottom + height * 8.0);
        if !(height * 1.2..=height * 10.0).contains(&(next - bottom)) {
            continue;
        }
        let gap = Place::edges(left + height * 20.0, bottom + height * 0.1, right, next - height * 0.1).ceil().intersect(ink.bounds());
        let place = Place { x: gap.x as f32, y: gap.y as f32, w: gap.w as f32, h: gap.h as f32 };
        if place.w > height * 2.0
            && place.h > height * 0.6
            && ink.segments(place, height.ceil() as i32).iter().any(|(from, to)| (to - from) as f32 > height * 2.0)
            && !found.iter().any(|other| other.intersect(gap) == gap)
        {
            found.push(gap);
        }
    }
    found
}

fn touches(left: Place, right: Place, ink: Option<&Ink>) -> bool {
    let height = left.h.max(right.h);
    let gap = right.x - left.right();
    let Some(ink) = ink else { return gap < height * 0.3 };
    // Recognized edges are a few pixels off, so look at the picture. An underscore or dash that was not recognized fills
    // the gap with ink as well.
    let between = Place::edges(left.right() - 3.0, left.y.min(right.y), right.x + 3.0, left.bottom().max(right.bottom()));
    gap < height * 2.0 && ink.largest_gap(between) < word_space(height)
}

fn merge(mut covers: Vec<Rect>) -> Vec<Rect> {
    covers.sort_by_key(|cover| (cover.y, cover.x));
    let mut merged: Vec<Rect> = Vec::new();
    for cover in covers {
        let same = merged.iter_mut().find(|other| other.intersect(cover).h > other.h.min(cover.h) / 2);
        match same {
            Some(other) => *other = other.union(cover),
            None => merged.push(cover),
        }
    }
    merged
}

/// * stands for anything without a space. Spaces around symbols are optional, since recognition adds them.
fn pattern(keyword: &str) -> Result<Regex, fancy_regex::Error> {
    let mut pattern = String::new();
    for c in keyword.chars().map(fold) {
        match c {
            '*' => pattern += r"\S*",
            '-' | '_' => pattern += r"\s?[-_~=.–—]\s?",
            '@' => pattern += r"\s?(?:[@©®qo]|\(a\))\s?",
            c if c.is_whitespace() => pattern += r"\s*",
            c if c.is_alphanumeric() => pattern.push(c),
            c => pattern += &format!(r"\s?{}\s?", fancy_regex::escape(&c.to_string())),
        }
    }
    // "an" should not hide "banana".
    let whole_word = keyword.chars().filter(|c| c.is_alphanumeric()).count() <= 2 && !keyword.contains('*');
    Regex::new(&if whole_word { format!(r"(?<!\w){pattern}(?!\w)") } else { pattern })
}

/// Characters that look the same become equal, one for one so places stay right.
fn fold(c: char) -> char {
    let mut small = c.to_lowercase();
    match small.next().filter(|_| small.next().is_none()).unwrap_or(c) {
        '0' => 'o',
        '1' | 'i' | '|' => 'l',
        '5' => 's',
        '8' => 'b',
        '2' => 'z',
        '9' => 'g',
        c => c,
    }
}

/// Only letters and digits, with "rn" read as "m", and where each came from.
fn compact(text: &[char]) -> Vec<(char, usize)> {
    let mut result = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let mut c = fold(text[i]);
        if c == 'r' && text.get(i + 1).is_some_and(|next| fold(*next) == 'n') {
            c = 'm';
            i += 1;
        }
        if c.is_alphanumeric() {
            result.push((c, i));
        }
        i += 1;
    }
    result
}

/// Every place where `piece` occurs with at most this many wrong, missing or extra letters.
fn similar(text: &[(char, usize)], piece: &[char], allowed: usize) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize, usize)> = Vec::new();
    // How different the text up to here is from the first letters of the piece, and where in the text that began. It may
    // begin anywhere.
    let mut row: Vec<(usize, usize)> = (0..=piece.len()).map(|cost| (cost, 0)).collect();
    for i in 1..=text.len() {
        let mut before = std::mem::replace(&mut row[0], (0, i));
        for j in 1..=piece.len() {
            let replace = before.0 + usize::from(text[i - 1].0 != piece[j - 1]);
            let (extra, missing) = (row[j].0 + 1, row[j - 1].0 + 1);
            let start = if replace <= extra && replace <= missing {
                before.1
            } else if missing < extra {
                row[j - 1].1
            } else {
                row[j].1
            };
            before = std::mem::replace(&mut row[j], (replace.min(extra).min(missing), start));
        }
        let (cost, start) = row[piece.len()];
        if cost > allowed || start >= i {
            continue;
        }
        // The same occurrence shows up again with a letter more or less; keep the closest reading.
        match found.last_mut() {
            Some(last) if last.1 > start => {
                if cost < last.2 {
                    *last = (start, i, cost);
                }
            }
            _ => found.push((start, i, cost)),
        }
    }
    found.into_iter().map(|(from, to, _)| (from, to)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_core::read_text::Word;

    fn line(words: &[(&str, f64, f64, f64)]) -> Line {
        let words = words.iter().map(|(text, x, w, h)| Word { text: text.to_string(), x: *x, y: 0.0, w: *w, h: *h }).collect();
        Line { text: String::new(), words }
    }

    fn hidden_words(text: &str, keywords: &str) -> Vec<usize> {
        let words: Vec<_> = text.split(' ').enumerate().map(|(i, text)| (text, i as f64 * 100.0, 60.0, 20.0)).collect();
        let covers = Search::new(&parse_keywords(keywords), false).unwrap().covers(&[line(&words)], None).unwrap();
        (0..words.len()).filter(|i| covers.iter().any(|c| c.x <= *i as i32 * 100 + 30 && c.right() > *i as i32 * 100 + 30)).collect()
    }

    #[test]
    fn hides_the_words_that_match() {
        for (text, keywords, expected) in [
            ("Signed in as Jane Doe today", "jane doe", &[3, 4][..]),
            ("Mail jane.doe@gmail.com now", "*@gmail.com", &[1]),
            ("Mail jane.doe @ gmail.com now", "*@gmail.com", &[1, 2, 3]), // recognition split it
            ("key sk-Ab12xyz used", "sk-*", &[1]),
            ("Call 555-0134 soon", "555-0134", &[1]),
            ("Call 555-O134 soon", "555-0134", &[1]), // letter O read instead of zero
            ("user jasperdevs, online", "jasper", &[1]),
            ("the passvord is here", "password", &[1]), // one letter read wrong
            ("a banana split", "an", &[]),
            ("nothing to see", "secret, other", &[]),
            ("one two three", "one; three", &[0, 2]),
        ] {
            assert_eq!(hidden_words(text, keywords), expected, "{text}");
        }
    }

    #[test]
    fn covers_every_piece_of_a_split_word() {
        let line = line(&[("sk-demo-9fK2mQx71", 336.0, 277.5, 26.0), ("LpZ", 620.5, 46.5, 29.0), ("used", 677.0, 60.0, 22.0)]);
        let covers = Search::new(&["sk-*".into()], false).unwrap().covers(&[line], None).unwrap();
        assert!(covers.len() == 1 && (667..=676).contains(&covers[0].right()), "{covers:?}");
    }

    #[test]
    fn ignores_empty_keywords() {
        for text in ["", " , ,", "*"] {
            assert!(parse_keywords(text).is_empty()); // * would hide everything
        }
        assert_eq!(parse_keywords(" a b,A B;\r\nc"), ["a b", "c"]);
    }

    #[test]
    fn what_was_read_is_gone_and_errors_are_told() {
        let mut image = Image { pixels: vec![0xFFFF_FFFF; 200 * 60], width: 200, height: 60 };
        for y in 20..36 {
            image.pixels[y * 200 + 50..y * 200 + 90].fill(0xFF40_4040);
        }
        let before = image.clone();
        let mut fails = |_: &Image| Err("no language".to_owned());
        assert_eq!(hide(&mut image, "secret", false, &mut Reader { longest_side: 4000, read: &mut fails }), Err("no language".into()));
        assert_eq!(hide(&mut image, "", false, &mut Reader { longest_side: 4000, read: &mut fails }), Ok(0));
        assert!(image == before);

        let mut reads = |picture: &Image| {
            let scale = f64::from(picture.width) / 280.0;
            let word = Word { text: "secret".into(), x: 90.0 * scale, y: 60.0 * scale, w: 40.0 * scale, h: 16.0 * scale };
            Ok(vec![Line { text: "secret".into(), words: vec![word] }])
        };
        assert_eq!(hide(&mut image, "secret", false, &mut Reader { longest_side: 4000, read: &mut reads }), Ok(1));
        assert!(!image.pixels.contains(&0xFF40_4040));
        assert!(image.pixels.iter().filter(|p| **p == BLACK).count() < 55 * 26);
    }
}
