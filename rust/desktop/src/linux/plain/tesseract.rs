//! What Tesseract says, which every distribution has.

use oddsnap_core::read_text::{Line, Word};

const NAMES: [(&str, &str, &str); 39] = [
    ("eng", "en", "English"), ("deu", "de", "German"), ("fra", "fr", "French"), ("spa", "es", "Spanish"), ("ita", "it", "Italian"),
    ("por", "pt", "Portuguese"), ("nld", "nl", "Dutch"), ("pol", "pl", "Polish"), ("rus", "ru", "Russian"), ("ukr", "uk", "Ukrainian"),
    ("tur", "tr", "Turkish"), ("ara", "ar", "Arabic"), ("heb", "he", "Hebrew"), ("fas", "fa", "Persian"), ("hin", "hi", "Hindi"),
    ("jpn", "ja", "Japanese"), ("kor", "ko", "Korean"), ("chi_sim", "zh-Hans", "Chinese (Simplified)"), ("chi_tra", "zh-Hant", "Chinese (Traditional)"),
    ("ces", "cs", "Czech"), ("dan", "da", "Danish"), ("fin", "fi", "Finnish"), ("ell", "el", "Greek"), ("hun", "hu", "Hungarian"),
    ("nor", "nb", "Norwegian Bokmål"), ("ron", "ro", "Romanian"), ("slk", "sk", "Slovak"), ("slv", "sl", "Slovenian"), ("swe", "sv", "Swedish"),
    ("vie", "vi", "Vietnamese"), ("tha", "th", "Thai"), ("ind", "id", "Indonesian"), ("bul", "bg", "Bulgarian"), ("hrv", "hr", "Croatian"),
    ("srp", "sr", "Serbian"), ("cat", "ca", "Catalan"), ("est", "et", "Estonian"), ("lav", "lv", "Latvian"), ("lit", "lt", "Lithuanian"),
];

/// The tags of the languages that are installed, from what `--list-langs` writes.
pub fn installed(output: &str) -> Vec<&'static str> {
    let mut tags = Vec::new();
    for line in output.lines().map(str::trim) {
        if let Some((_, tag, _)) = NAMES.iter().find(|(name, ..)| *name == line).filter(|(_, tag, _)| !tags.contains(tag)) {
            tags.push(*tag);
        }
    }
    tags
}

/// The name that Tesseract has for a tag, and the one in English.
pub fn names(tag: &str) -> Option<(&'static str, &'static str)> {
    NAMES.iter().find(|(_, own, _)| *own == tag).map(|(name, _, english)| (*name, *english))
}

/// The chosen one, or the one the user reads, or English, or the first there is.
pub fn choose(installed: &[&'static str], chosen: &str, own: &str) -> Option<&'static str> {
    let first_part = |tag: &str| tag.split('-').next().unwrap_or(tag).to_ascii_lowercase();
    let find = |wanted: &str| {
        let wanted = wanted.trim();
        if wanted.is_empty() || wanted == "auto" {
            return None;
        }
        let same = installed.iter().find(|tag| tag.eq_ignore_ascii_case(wanted));
        same.or_else(|| installed.iter().find(|tag| first_part(tag) == first_part(wanted))).copied()
    };
    find(chosen).or_else(|| find(own)).or_else(|| find("en")).or_else(|| installed.first().copied())
}

pub fn is_right_to_left(tag: &str) -> bool {
    matches!(tag, "ar" | "he" | "fa")
}

/// Its table: level, page, block, paragraph, line, word, left, top, width, height, confidence, text.
pub fn read(table: &str) -> Vec<Line> {
    let mut lines: Vec<(Vec<&str>, Vec<Word>)> = Vec::new();
    for row in table.lines().skip(1) {
        let cells: Vec<&str> = row.split('\t').collect();
        if cells.len() < 12 || cells[0] != "5" || cells[11].trim().is_empty() {
            continue;
        }
        let number = |i: usize| cells[i].parse().unwrap_or(0.0);
        let word = Word { text: cells[11].to_owned(), x: number(6), y: number(7), w: number(8), h: number(9) };
        match lines.last_mut() {
            Some((key, words)) if key[..] == cells[1..5] => words.push(word),
            _ => lines.push((cells[1..5].to_vec(), vec![word])),
        }
    }
    let line = |words: Vec<Word>| Line { text: words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" "), words };
    lines.into_iter().map(|(_, words)| line(words)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_put_into_lines() {
        let table = "level\tpage_num\n1\t1\t0\t0\t0\t0\t0\t0\t640\t480\t-1\t\n5\t1\t1\t1\t1\t1\t10\t20\t30\t12\t96.5\tHello\r\n5\t1\t1\t1\t1\t2\t45\t20\t40\t12\t90\tworld\n\
                     5\t1\t1\t1\t2\t1\t10\t40\t5\t12\t90\t \n5\t1\t1\t1\t2\t2\t10\t40\t25\t12\t90\tagain\n5\tbroken\n";
        let lines = read(table);
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["Hello world", "again"]);
        let word = &lines[0].words[1];
        assert_eq!([word.x, word.y, word.w, word.h], [45.0, 20.0, 40.0, 12.0]);
        assert!(read("").is_empty());
    }

    #[test]
    fn the_language_is_chosen_in_order() {
        let tags = installed("List of available languages in \"/usr/share\" (4):\ndeu\nosd\nchi_sim\neng\ndeu\n");
        assert_eq!(tags, ["de", "zh-Hans", "en"]);
        assert_eq!(choose(&tags, "zh-TW", "de-AT"), Some("zh-Hans"));
        assert_eq!(choose(&tags, "auto", "de-AT"), Some("de"));
        assert_eq!(choose(&tags, "xx", "fr"), Some("en"));
        assert_eq!(choose(&["pl", "cs"], "", ""), Some("pl"));
        assert_eq!(choose(&[], "en", "en"), None);
        assert_eq!(names("zh-Hans"), Some(("chi_sim", "Chinese (Simplified)")));
        assert!(is_right_to_left("he") && !is_right_to_left("en"));
    }
}
