//! Puts the text that the system read from a picture together, as in `OcrService.cs`.

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// In the pixels of the picture.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub words: Vec<Word>,
}

struct Placed {
    text: String,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// `all` is what the system itself makes of it, for when it says nothing about places.
pub fn put_together(lines: &[Line], all: &str, language: &str, right_to_left: bool, new_line: &str) -> String {
    let placed = lines.iter().map(|line| place(line, right_to_left)).filter(|line| !line.text.trim().is_empty()).collect();
    without_added_spaces(&format(placed, all, right_to_left, new_line), language)
}

fn place(line: &Line, right_to_left: bool) -> Placed {
    let edge = |start: f64, of: fn(&Word) -> f64, better: fn(f64, f64) -> f64| line.words.iter().map(of).fold(start, better);
    if line.words.is_empty() {
        return Placed { text: line.text.clone(), left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 };
    }
    Placed {
        text: if right_to_left { from_the_right(&line.words) } else { line.text.clone() },
        left: edge(f64::MAX, |w| w.x, f64::min),
        top: edge(f64::MAX, |w| w.y, f64::min),
        right: edge(f64::MIN, |w| w.x + w.w, f64::max),
        bottom: edge(f64::MIN, |w| w.y + w.h, f64::max),
    }
}

fn format(mut lines: Vec<Placed>, all: &str, right_to_left: bool, new_line: &str) -> String {
    if lines.is_empty() {
        return all.trim().to_owned();
    }
    let edge = |line: &Placed| if right_to_left { -line.right } else { line.left };
    lines.sort_by(|a, b| a.top.total_cmp(&b.top).then(edge(a).total_cmp(&edge(b))));

    let height = median(lines.iter().map(|l| l.bottom - l.top)).unwrap_or(16.0);
    let letter = median(lines.iter().map(|l| (l.right - l.left) / l.text.trim().encode_utf16().count() as f64)).unwrap_or((height * 0.45).max(6.0));
    // Lines that start about where the first ones do have no indent.
    let first = lines.iter().map(edge).fold(f64::MAX, f64::min);
    let near: Vec<f64> = lines.iter().map(edge).filter(|e| e - first <= (letter * 2.0).max(8.0)).collect();
    let start = near.iter().sum::<f64>() / near.len() as f64;
    let indent = |line: &Placed| ((edge(line) - start) / letter).round().max(0.0) as usize;

    let mut text = String::new();
    let mut before: Option<&Placed> = None;
    for line in &lines {
        let spaces = indent(line);
        let new_paragraph = before.is_none_or(|b| line.top - b.bottom > (height * 0.85).max(8.0) || spaces >= indent(b) + 2);
        if !text.is_empty() {
            text.push_str(new_line);
            if new_paragraph {
                text.push_str(new_line);
            }
        }
        if new_paragraph && spaces >= 2 {
            text.push_str(&" ".repeat(spaces.min(8)));
        }
        text.push_str(line.text.trim());
        before = Some(line);
    }
    text.trim().to_owned()
}

/// Of those above zero.
fn median(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<f64> = values.filter(|v| *v > 0.0 && v.is_finite()).collect();
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => None,
        n if n % 2 == 1 => Some(values[middle]),
        _ => Some((values[middle - 1] + values[middle]) / 2.0),
    }
}

/// Arabic and Hebrew words by where they are. Latin words between them keep their own order.
fn from_the_right(words: &[Word]) -> String {
    let mut words: Vec<&Word> = words.iter().filter(|w| !w.text.trim().is_empty()).collect();
    words.sort_by(|a, b| b.x.total_cmp(&a.x));
    for run in words.chunk_by_mut(|a, b| (direction(&a.text) == Some(true)) == (direction(&b.text) == Some(true))) {
        if run.iter().any(|w| direction(&w.text) == Some(false)) {
            run.reverse();
        }
    }
    words.iter().map(|w| w.text.trim()).collect::<Vec<_>>().join(" ")
}

/// Whether the first letter is one of a script from right to left. None: there are no letters.
pub fn direction(text: &str) -> Option<bool> {
    text.chars().find_map(|c| match c as u32 {
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x1EE00..=0x1EEFF => Some(true),
        _ => c.is_alphabetic().then_some(false),
    })
}

/// Windows puts a space between all Japanese and Chinese characters.
fn without_added_spaces(text: &str, language: &str) -> String {
    if !matches!(language.split('-').next().unwrap_or("").to_ascii_lowercase().as_str(), "ja" | "zh") {
        return text.to_owned();
    }
    let is_ours = |c: Option<char>| {
        c.is_some_and(|c| matches!(c, '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF01}'..='\u{FF9D}'))
    };
    let is_space = |c: char| matches!(c, ' ' | '\t');
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(is_space) {
        let after = rest[start..].trim_start_matches(is_space);
        let before = rest[..start].chars().last();
        result.push_str(&rest[..start]);
        if !(is_ours(before) && is_ours(after.chars().next())) {
            result.push_str(&rest[start..rest.len() - after.len()]);
        }
        rest = after;
    }
    result + rest
}

/// The largest picture that is read at once.
const LONGEST: i32 = 6000;
const MOST_PIXELS: i64 = 12_000_000;

/// Too large to be read at once without losing small letters, like a long scrolling capture.
pub fn is_long(width: i32, height: i32) -> bool {
    width.max(height) > LONGEST || i64::from(width) * i64::from(height) > MOST_PIXELS
}

/// Only the words, line for line, for a picture that was read in strips.
pub fn in_lines(lines: &[Line], language: &str, right_to_left: bool, new_line: &str) -> String {
    let one = |line: &Line| match right_to_left {
        true => from_the_right(&line.words),
        false => line.words.iter().map(|word| &*word.text).collect::<Vec<_>>().join(" "),
    };
    without_added_spaces(&lines.iter().map(one).collect::<Vec<_>>().join(new_line), language)
}

/// How large the picture should be for reading: small Japanese, Chinese and Korean twice as large, huge ones smaller.
pub fn best_size(width: i32, height: i32, language: &str) -> (i32, i32) {
    let (longest, most) = (f64::from(LONGEST), MOST_PIXELS as f64);
    let (w, h) = (f64::from(width), f64::from(height));
    let is_east_asian = matches!(language.split('-').next().unwrap_or("").to_ascii_lowercase().as_str(), "ja" | "zh" | "ko");
    if is_east_asian && width.max(height) <= 1600 && w * h * 4.0 <= most {
        return (width * 2, height * 2);
    }
    let share = (longest / w.max(h)).min((most / (w * h)).sqrt());
    if share >= 1.0 {
        return (width, height);
    }
    (((w * share) as i32).max(1), ((h * share) as i32).max(1))
}

/// All in one line and not longer than this many characters, for a message.
pub fn short(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}...", line[..end].trim_end()),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[(&str, f64)]) -> Vec<Word> {
        list.iter().map(|(text, x)| Word { text: text.to_string(), x: *x, y: 0.0, w: 10.0, h: 10.0 }).collect()
    }

    fn line(text: &str, x: f64, y: f64) -> Line {
        Line { text: text.into(), words: vec![Word { text: text.into(), x, y, w: text.len() as f64 * 8.0, h: 16.0 }] }
    }

    #[test]
    fn long_captures_are_read_line_for_line() {
        assert!(!is_long(4000, 3000) && is_long(4000, 3001) && is_long(100, 6001));
        let word = |text: &str, x: f64| Word { text: text.into(), x, y: 0.0, w: 10.0, h: 10.0 };
        let line = |words: Vec<Word>| Line { text: String::new(), words };
        let lines = [line(vec![word("a", 0.0), word("b", 20.0)]), line(vec![word("\u{65e5}", 0.0), word("\u{672c}", 20.0)])];
        assert_eq!(in_lines(&lines, "en", false, "\n"), "a b\n\u{65e5} \u{672c}");
        assert_eq!(in_lines(&lines, "ja", false, "\n"), "a b\n\u{65e5}\u{672c}");
        assert_eq!(in_lines(&[line(vec![word("\u{5d1}", 0.0), word("\u{5d0}", 20.0)])], "he", true, "\n"), "\u{5d0} \u{5d1}");
    }

    #[test]
    fn as_the_tests_of_csharp() {
        assert_eq!(without_added_spaces("グ ラ ブ ル リ リ ン ク Visual Studio", "ja-JP"), "グラブルリリンク Visual Studio");
        assert_eq!(without_added_spaces("你 好 ， 世 界", "zh-Hans"), "你好，世界");
        assert_eq!(without_added_spaces("한국어 단어 간격", "ko-KR"), "한국어 단어 간격");
        let mixed = words(&[("Visual", 60.0), ("Studio", 110.0), ("من", 180.0), ("بالعالم", 250.0), ("مرحبا", 340.0), ("في", 20.0)]);
        assert_eq!(from_the_right(&mixed), "مرحبا بالعالم من Visual Studio في");
        assert_eq!(from_the_right(&words(&[("Visual", 80.0), ("2026", 130.0), ("من", 200.0)])), "من Visual 2026");
        assert_eq!(from_the_right(&words(&[("עולם", 40.0), ("שלום", 140.0)])), "שלום עולם");
        assert_eq!(best_size(551, 105, "ja-JP"), (1102, 210));
        assert_eq!(best_size(551, 105, "en-US"), (551, 105));
        assert_eq!(best_size(4000, 2000, "ja-JP"), (4000, 2000));
        assert_eq!(best_size(12000, 100, "en-US"), (6000, 50));
    }

    #[test]
    fn keeps_lines_paragraphs_and_indents() {
        let lines = [line("second line", 10.0, 20.0), line("first line", 10.0, 0.0), line("indented", 42.0, 40.0), line("new part", 10.0, 100.0)];
        assert_eq!(put_together(&lines, "", "en", false, "\n"), "first line\nsecond line\n\n    indented\n\nnew part");
        assert_eq!(put_together(&[], " all of it ", "en", false, "\n"), "all of it");
    }

    #[test]
    fn short_ones_are_one_line() {
        assert_eq!(short(" a\n b\tc ", 80), "a b c");
        assert_eq!(short("abcd efgh", 5), "abcd...");
    }
}
