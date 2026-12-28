//! Text, colors and codes: how their cards look, and what a search finds in them.

use oddsnap_history::Note;
use oddsnap_languages::{Arg, Texts};
use std::collections::HashSet;

/// .NET counts letters in two bytes each, and so do the limits here.
fn letters(text: &str) -> usize {
    text.encode_utf16().count()
}

fn start(text: &str, most: usize) -> String {
    let mut count = 0;
    let end = text.char_indices().find(|(_, c)| {
        count += c.len_utf16();
        count > most
    });
    match end {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text.into(),
    }
}

/// A long text shows only its start until it is opened.
pub struct LongText {
    pub is_long: bool,
    /// While it is not opened.
    pub start: String,
    pub tip: String,
    pub help: String,
}

pub fn long_text(text: &str, texts: &Texts) -> LongText {
    const TIP: usize = 1800;
    let count = letters(text);
    let is_long = count > 220 || text.matches('\n').count() > 3;
    let full = |says: &str| texts.format(says, &[Arg::Number(count as i64)]);
    let (tip, help) = match count {
        0 => (texts.translate("Empty text capture").into_owned(), texts.translate("Empty recognized text.").into_owned()),
        1..=TIP => (text.into(), text.into()),
        _ => (
            format!("{}\n\n{}", start(text, TIP), full("Full text is {0:N0} characters. Use Copy all to copy it.")),
            full("Long recognized text, {0:N0} characters. Use Show more to expand it or Copy all to copy the full text."),
        ),
    };
    LongText { is_long, start: if is_long { start(text, 1200) } else { text.into() }, tip, help }
}

/// Red, green and blue of "#FF8800" or "FF8800".
pub fn color_of(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// "#FF8800" and "RGB(255, 136, 0)", or that it is none.
pub fn color_text(hex: &str, texts: &Texts) -> (String, String) {
    let hex = hex.trim();
    let shown = if hex.starts_with('#') { hex.into() } else { format!("#{hex}") };
    let parts = color_of(hex).map_or_else(|| texts.translate("Invalid color").into_owned(), |[r, g, b]| format!("RGB({r}, {g}, {b})"));
    (shown, parts)
}

fn color_names([r, g, b]: [u8; 3]) -> Vec<&'static str> {
    let [red, green, blue] = [r, g, b].map(|c| f64::from(c) / 255.0);
    let value = red.max(green).max(blue);
    let distance = value - red.min(green).min(blue);
    let strength = if value == 0.0 { 0.0 } else { distance / value };
    if value <= 0.12 {
        return vec!["black", "dark", "neutral"];
    }
    if strength <= 0.12 {
        return match value {
            0.88.. => vec!["neutral", "white", "light", "offwhite"],
            0.68.. => vec!["neutral", "silver", "gray", "grey", "light"],
            0.38.. => vec!["neutral", "gray", "grey", "muted"],
            _ => vec!["neutral", "gray", "grey", "dark", "charcoal"],
        };
    }
    let hue = 60.0
        * if value == red {
            ((green - blue) / distance).rem_euclid(6.0)
        } else if value == green {
            (blue - red) / distance + 2.0
        } else {
            (red - green) / distance + 4.0
        };
    let mut names = match hue {
        15.0..35.0 if value < 0.55 && strength < 0.75 => vec!["brown", "orange", "warm"],
        15.0..35.0 => vec!["orange", "warm"],
        35.0..60.0 if strength < 0.45 => vec!["beige", "tan", "warm"],
        35.0..60.0 => vec!["yellow", "gold", "warm"],
        60.0..160.0 => vec!["green", "cool"],
        160.0..200.0 => vec!["teal", "cyan", "cool"],
        200.0..255.0 => vec!["blue", "cool"],
        255.0..290.0 => vec!["purple", "violet", "cool"],
        290.0..330.0 => vec!["pink", "magenta", "warm"],
        330.0..345.0 => vec!["red", "pink", "warm"],
        _ if value < 0.4 => vec!["red", "maroon", "warm"],
        _ => vec!["red", "warm"],
    };
    names.extend(if value >= 0.82 { Some("light") } else { (value <= 0.28).then_some("dark") });
    names.extend(if strength >= 0.72 { Some("vibrant") } else { (strength <= 0.28).then_some("muted") });
    names
}

/// How the picture of a code is on its card: wide or square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Square,
    Wide,
}

/// None for one that cannot be drawn.
pub fn code_shape(note: &Note) -> Option<Code> {
    if note.text.trim().is_empty() || letters(&note.text) > 2048 {
        return None;
    }
    let square = ["QR_CODE", "AZTEC", "DATA_MATRIX", "PDF_417"].iter().any(|name| note.format.eq_ignore_ascii_case(name));
    Some(if square { Code::Square } else { Code::Wide })
}

pub fn code_name(format: &str) -> &str {
    match &*format.to_ascii_uppercase() {
        "QR_CODE" => "QR Code",
        "AZTEC" => "Aztec",
        "DATA_MATRIX" => "Data Matrix",
        "PDF_417" => "PDF 417",
        "CODE_128" => "Code 128",
        "CODE_39" => "Code 39",
        "CODE_93" => "Code 93",
        "CODABAR" => "Codabar",
        "ITF" => "ITF",
        "EAN_13" => "EAN-13",
        "EAN_8" => "EAN-8",
        "UPC_A" => "UPC-A",
        "UPC_E" => "UPC-E",
        name if name.trim().is_empty() => "Code",
        _ => format,
    }
}

/// The page that a text leads to, when the whole of it is a link to one.
pub fn link_in(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) || text.contains(char::is_control) {
        return None;
    }
    let lower = text.to_lowercase();
    let link = if lower.starts_with("www.") { format!("https://{text}") } else { text.to_owned() };
    let rest = &link[["https://", "http://"].into_iter().find(|start| link.to_ascii_lowercase().starts_with(start))?.len()..];
    let host = host(rest);
    (!host.is_empty() && !host.contains(['"', '<', '>', '\\', '^', '`', '{', '}', '|'])).then_some(link)
}

fn host(rest: &str) -> &str {
    let all = rest.split(['/', '?', '#']).next().unwrap_or("");
    let all = all.rsplit('@').next().unwrap_or("");
    if all.starts_with('[') { all } else { all.split(':').next().unwrap_or("") }
}

pub(crate) fn text_matches(note: &Note, query: &str) -> bool {
    note.text.to_lowercase().contains(&query.trim().to_lowercase())
}

/// "red, vibrant" wants both words.
pub(crate) fn terms(query: &str) -> Vec<String> {
    query.split([' ', '\t', ',', '/', '-', '_']).map(|term| term.trim().to_lowercase()).filter(|term| !term.is_empty()).collect()
}

/// Everything that a color can be found with, in small letters.
pub(crate) fn color_words(note: &Note) -> String {
    let hex = note.text.trim().trim_start_matches('#');
    let mut words = vec![note.text.clone(), hex.into(), format!("#{hex}")];
    if let Some([r, g, b]) = color_of(hex) {
        words.extend([r, g, b].map(|c| c.to_string()));
        words.extend([format!("rgb({r},{g},{b})"), format!("rgb({r}, {g}, {b})")]);
        words.extend(color_names([r, g, b]).into_iter().map(String::from));
    }
    words.join(" ").to_lowercase()
}

pub(crate) fn code_words(note: &Note) -> String {
    let mut words = vec![note.text.clone(), note.format.clone(), code_name(&note.format).into()];
    if let Some(link) = link_in(&note.text) {
        let (scheme, rest) = link.split_once("://").unwrap_or_default();
        words.extend([host(rest).into(), scheme.into(), "link".into(), "url".into(), link.clone()]);
    }
    let more: &[&str] = match &*note.format.to_ascii_uppercase() {
        "QR_CODE" => &["qr", "qrcode"],
        "AZTEC" | "DATA_MATRIX" | "PDF_417" => &["2d", "barcode"],
        _ => &["barcode", "1d"],
    };
    words.extend(more.iter().map(|word| word.to_string()));
    let mut seen = HashSet::new();
    words.retain(|word| seen.insert(word.to_lowercase()));
    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{note, texts};

    #[test]
    fn long_texts_are_cut() {
        let en = texts("en");
        assert!(!long_text("short", &en).is_long);
        assert!(long_text("a\nb\nc\nd\ne", &en).is_long);
        let long = long_text(&"word ".repeat(500), &en);
        assert_eq!(long.start.len(), 1199 + 3);
        assert!(long.tip.ends_with("\n\nFull text is 2,500 characters. Use Copy all to copy it."));
        assert!(long.help.starts_with("Long recognized text, 2,500 characters."));
        assert_eq!(long_text("", &en).tip, "Empty text capture");
        // Never in the middle of a letter.
        assert_eq!(start("a😀b", 2), "a...");
    }

    #[test]
    fn colors_have_names() {
        for (hex, names) in [
            ("000000", "black dark neutral"),
            ("FFFFFF", "neutral white light offwhite"),
            ("808080", "neutral gray grey muted"),
            ("FF0000", "red warm light vibrant"),
            ("500000", "red maroon warm vibrant"),
            ("FF8800", "orange warm light vibrant"),
            ("#0000FF", "blue cool light vibrant"),
            ("FF0099", "pink magenta warm light vibrant"),
            ("00FF00", "green cool light vibrant"),
        ] {
            assert_eq!(color_names(color_of(hex).unwrap()).join(" "), names, "{hex}");
        }
        for wrong in ["", "#12345", "12345G", "1234567", "+12345", "ééé"] {
            assert_eq!(color_of(wrong), None, "{wrong}");
        }
        assert_eq!(color_text("ff8800", &texts("en")), ("#ff8800".into(), "RGB(255, 136, 0)".into()));
        assert_eq!(color_text("?", &texts("en")).1, "Invalid color");
    }

    #[test]
    fn a_search_finds_colors_and_codes_by_every_word() {
        let has = |words: &str, query: &str| terms(query).iter().all(|term| words.contains(term));
        let orange = color_words(&note("FF8800", "", 0));
        for query in ["#ff88", "255, 136", "rgb(255,136,0)", "Orange vibrant", "warm/light"] {
            assert!(has(&orange, query), "{query}: {orange}");
        }
        assert!(!has(&orange, "orange cool"));
        let code = code_words(&note("https://example.com/page", "QR_CODE", 0));
        for query in ["qr", "example.com", "link", "QR Code"] {
            assert!(has(&code, query), "{query}: {code}");
        }
        assert!(!has(&code, "1d"));
        assert!(has(&code_words(&note("4006381333931", "EAN_13", 0)), "ean barcode"));
    }

    #[test]
    fn only_links_to_pages_are_links() {
        assert_eq!(link_in(" www.example.com/a ").unwrap(), "https://www.example.com/a");
        assert_eq!(link_in("HTTP://example.com").unwrap(), "HTTP://example.com");
        for wrong in ["", "example.com", "file:///c:/a", "https://", "https:///a", "javascript:alert(1)", "https://example.com and more", "https://a\nb"] {
            assert_eq!(link_in(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn codes_have_shapes_and_names() {
        assert_eq!(code_shape(&note("a", "qr_code", 0)), Some(Code::Square));
        assert_eq!(code_shape(&note("a", "EAN_8", 0)), Some(Code::Wide));
        assert_eq!(code_shape(&note(" ", "QR_CODE", 0)), None);
        assert_eq!(code_shape(&note(&"a".repeat(2049), "QR_CODE", 0)), None);
        assert_eq!([code_name("upc_a"), code_name(""), code_name("NEW")], ["UPC-A", "Code", "NEW"]);
    }
}
