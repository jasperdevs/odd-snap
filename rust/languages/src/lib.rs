//! What the app says, in the language of the user. The texts are the files of the C# app.
//!
//! The code always says what the texts are for Windows. On macOS and Linux [`Texts`] has the words of that system, also in
//! English, so whatever is shown has to go through it.

mod system;

pub use system::System;

use flate2::read::DeflateDecoder;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Read};

pub const AUTO: &str = "auto";

#[derive(Debug)]
pub struct Language {
    pub code: &'static str,
    pub english_name: &'static str,
    pub native_name: &'static str,
    pub right_to_left: bool,
    /// Between whole numbers and the rest.
    pub decimal: char,
    /// Between the thousands of a number.
    group: &'static str,
    minus: &'static str,
    /// Packed by `build.rs`.
    file: &'static [u8],
}

/// What the texts of every language are for, in the order of its file.
const ENGLISH: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/texts.packed"));

fn unpack(file: &[u8]) -> io::Result<String> {
    let mut texts = String::with_capacity(file.len() * 4);
    DeflateDecoder::new(file).read_to_string(&mut texts)?;
    Ok(texts)
}

impl Language {
    fn texts(&self) -> io::Result<HashMap<String, String>> {
        let (english, own) = (unpack(ENGLISH)?, unpack(self.file)?);
        let own = own.split_terminator('\0').zip(english.split_terminator('\0'));
        Ok(own.map(|(own, english)| (english.to_owned(), if own.is_empty() { english } else { own }.to_owned())).collect())
    }
}

macro_rules! language {
    ($code:literal, $english:literal, $native:literal, $right_to_left:literal, $decimal:literal, $group:literal, $minus:literal) => {
        Language {
            code: $code,
            english_name: $english,
            native_name: $native,
            right_to_left: $right_to_left,
            decimal: $decimal,
            group: $group,
            minus: $minus,
            file: include_bytes!(concat!(env!("OUT_DIR"), "/", $code, ".packed")),
        }
    };
}

/// English first, then by English name, as they are listed in the settings. The signs in numbers are those of .NET.
pub static LANGUAGES: [Language; 40] = [
    language!("en", "English", "English", false, '.', ",", "-"),
    language!("ar", "Arabic", "العربية", true, '\u{66B}', "\u{66C}", "\u{61C}-"),
    language!("bg", "Bulgarian", "Български", false, ',', "\u{A0}", "-"),
    language!("ca", "Catalan", "Català", false, ',', ".", "-"),
    language!("zh-Hans", "Chinese (Simplified)", "简体中文", false, '.', ",", "-"),
    language!("zh-Hant", "Chinese (Traditional)", "繁體中文", false, '.', ",", "-"),
    language!("hr", "Croatian", "Hrvatski", false, ',', ".", "\u{2212}"),
    language!("cs", "Czech", "Čeština", false, ',', "\u{A0}", "-"),
    language!("da", "Danish", "Dansk", false, ',', ".", "-"),
    language!("nl", "Dutch", "Nederlands", false, ',', ".", "-"),
    language!("et", "Estonian", "Eesti", false, ',', "\u{A0}", "\u{2212}"),
    language!("fi", "Finnish", "Suomi", false, ',', "\u{A0}", "\u{2212}"),
    language!("fr", "French", "Français", false, ',', "\u{202F}", "-"),
    language!("de", "German", "Deutsch", false, ',', ".", "-"),
    language!("el", "Greek", "Ελληνικά", false, ',', ".", "-"),
    language!("he", "Hebrew", "עברית", true, '.', ",", "\u{200E}-"),
    language!("hi", "Hindi", "हिन्दी", false, '.', ",", "-"),
    language!("hu", "Hungarian", "Magyar", false, ',', "\u{A0}", "-"),
    language!("id", "Indonesian", "Indonesia", false, ',', ".", "-"),
    language!("it", "Italian", "Italiano", false, ',', ".", "-"),
    language!("ja", "Japanese", "日本語", false, '.', ",", "-"),
    language!("ko", "Korean", "한국어", false, '.', ",", "-"),
    language!("lv", "Latvian", "Latviešu", false, ',', "\u{A0}", "-"),
    language!("lt", "Lithuanian", "Lietuvių", false, ',', "\u{A0}", "\u{2212}"),
    language!("ms", "Malay", "Melayu", false, '.', ",", "-"),
    language!("nb", "Norwegian Bokmål", "Norsk bokmål", false, ',', "\u{A0}", "\u{2212}"),
    language!("pl", "Polish", "Polski", false, ',', "\u{A0}", "-"),
    language!("pt-BR", "Portuguese (Brazil)", "Português (Brasil)", false, ',', ".", "-"),
    language!("pt-PT", "Portuguese (Portugal)", "Português (Portugal)", false, ',', "\u{A0}", "-"),
    language!("ro", "Romanian", "Română", false, ',', ".", "-"),
    language!("ru", "Russian", "Русский", false, ',', "\u{A0}", "-"),
    language!("sr-Latn", "Serbian (Latin)", "Srpski (latinica)", false, ',', ".", "-"),
    language!("sk", "Slovak", "Slovenčina", false, ',', "\u{A0}", "-"),
    language!("sl", "Slovenian", "Slovenščina", false, ',', ".", "\u{2212}"),
    language!("es", "Spanish", "Español", false, ',', ".", "-"),
    language!("sv", "Swedish", "Svenska", false, ',', "\u{A0}", "\u{2212}"),
    language!("th", "Thai", "ไทย", false, '.', ",", "-"),
    language!("tr", "Turkish", "Türkçe", false, ',', ".", "-"),
    language!("uk", "Ukrainian", "Українська", false, ',', "\u{A0}", "-"),
    language!("vi", "Vietnamese", "Tiếng Việt", false, ',', ".", "-"),
];

fn find(code: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(code))
}

fn first_part(tag: &str) -> &str {
    tag.split('-').next().unwrap_or(tag)
}

fn alias(code: &str) -> &str {
    let is = |other: &str| code.eq_ignore_ascii_case(other);
    if first_part(code).eq_ignore_ascii_case("zh") {
        let script_or_region = code.split('-').nth(1).unwrap_or_default();
        return if ["TW", "HK", "MO", "Hant"].into_iter().any(|part| script_or_region.eq_ignore_ascii_case(part)) { "zh-Hant" } else { "zh-Hans" };
    }
    if is("pt") {
        "pt-BR"
    } else if is("no") {
        "nb"
    } else {
        code
    }
}

/// The language that was chosen, or none when it is automatic, empty or unknown.
fn chosen(setting: &str) -> Option<&'static Language> {
    let tag = setting.trim().replace('_', "-");
    let code = alias(&tag);
    find(code).or_else(|| find(alias(first_part(code))))
}

/// The setting as it is kept: the code of a language, or "auto".
pub fn normalize(setting: &str) -> &'static str {
    chosen(setting).map_or(AUTO, |l| l.code)
}

/// The language to show. `system` is the tag of the language of the system, such as "fr-FR".
pub fn resolve(setting: &str, system: &str) -> &'static Language {
    chosen(setting).or_else(|| chosen(system)).unwrap_or(&LANGUAGES[0])
}

/// The language that the user reads, for reading and translating texts. OddSnap may not have it itself.
pub fn content_code<'a>(setting: &str, system: &'a str) -> &'a str {
    match chosen(setting) {
        Some(language) => language.code,
        None if system.trim().is_empty() => LANGUAGES[0].code,
        None => system,
    }
}

/// What goes into {0}, {1}... of a text.
#[derive(Clone, Copy, Debug)]
pub enum Arg<'a> {
    Text(&'a str),
    Number(i64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(text)
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(text: &'a String) -> Self {
        Self::Text(text)
    }
}

impl From<i64> for Arg<'_> {
    fn from(number: i64) -> Self {
        Self::Number(number)
    }
}

/// The texts of the one language that is in use.
pub struct Texts {
    pub language: &'static Language,
    texts: HashMap<String, String>,
}

impl Texts {
    /// `system` is as in [`resolve`].
    pub fn new(setting: &str, system: &str) -> Self {
        Self::on(System::HERE, setting, system)
    }

    /// With the words of another system, for tests and pictures of windows.
    pub fn on(words: System, setting: &str, system: &str) -> Self {
        let language = resolve(setting, system);
        let is_english = language.code == "en";
        // English is what the code says, so its file is not needed.
        if is_english && words == System::Windows {
            return Self { language, texts: HashMap::new() };
        }
        let mut texts = language.texts().unwrap_or_default();
        system::use_words(words, language.code, &mut texts);
        if is_english {
            texts.retain(|key, text| key != text);
        }
        Self { language, texts }
    }

    /// A text without a translation stays in English.
    pub fn translate<'a>(&'a self, text: &'a str) -> Cow<'a, str> {
        if self.texts.is_empty() {
            return text.into();
        }
        self.look_up(text).or_else(|| self.translate_lines(text).map(Cow::Owned)).unwrap_or(text.into())
    }

    /// Translates `template`, then fills in its {0}, {1}...
    pub fn format(&self, template: &str, args: &[Arg]) -> String {
        fill(&self.translate(template), args, self.language)
    }

    /// "1 capture" in English. The other languages have one text for every number.
    pub fn singular_if_one<'a>(&self, count: usize, text: &'a str) -> &'a str {
        if count == 1 && self.language.code == "en" {
            text.trim_end_matches('s')
        } else {
            text
        }
    }

    /// Spaces around a text are not in the files, and are put back around its translation.
    fn look_up(&self, text: &str) -> Option<Cow<'_, str>> {
        let find = |key: &str| self.texts.get(key).filter(|t| !t.trim().is_empty());
        if let Some(found) = find(text) {
            return Some(found.into());
        }
        let inner = text.trim();
        if inner.is_empty() || inner.len() == text.len() {
            return None;
        }
        let start = text.len() - text.trim_start().len();
        Some(format!("{}{}{}", &text[..start], find(inner)?, &text[start + inner.len()..]).into())
    }

    /// An error is an explanation with technical details on the next line, and only the explanation has a translation.
    /// Only whole sentences are looked up: a word in a text of the user can be the name of a button too.
    fn translate_lines(&self, text: &str) -> Option<String> {
        if !text.contains('\n') {
            return None;
        }
        let mut any = false;
        let lines: Vec<_> = text
            .split('\n')
            .map(|line| {
                let sentence = line.trim();
                if !sentence.ends_with(['.', '?', '!']) || !sentence.contains(' ') {
                    return line.into();
                }
                let found = self.look_up(line);
                any |= found.is_some();
                found.unwrap_or(line.into())
            })
            .collect();
        any.then(|| lines.join("\n"))
    }
}

/// string.Format of .NET, with the formats that the texts use: {0}, {0:N0} and {0:X}. A mistake in a text stays
/// visible instead of stopping the app.
fn fill(template: &str, args: &[Arg], language: &Language) -> String {
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("{{") || rest.starts_with("}}") {
            out.push_str(&rest[..1]);
            rest = &rest[2..];
            continue;
        }
        let end = rest.find('}').map_or(1, |end| end + 1);
        match placeholder(&rest[..end]).and_then(|(index, format)| write_arg(*args.get(index)?, format, language)) {
            Some(text) => {
                out.push_str(&text);
                rest = &rest[end..];
            }
            None => {
                out.push_str(&rest[..1]);
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

fn placeholder(text: &str) -> Option<(usize, &str)> {
    let inner = text.strip_prefix('{')?.strip_suffix('}')?;
    let (index, format) = inner.split_once(':').unwrap_or((inner, ""));
    Some((index.parse().ok()?, format))
}

fn write_arg(arg: Arg, format: &str, language: &Language) -> Option<String> {
    let number = match arg {
        Arg::Text(text) => return Some(text.to_owned()),
        Arg::Number(number) => number,
    };
    let digits = number.unsigned_abs().to_string();
    let digits = match format {
        "" => digits,
        "N0" => group(&digits, language),
        // An error code is an int in C#, so a negative one has eight digits.
        "X" => return Some(i32::try_from(number).map_or_else(|_| format!("{number:X}"), |n| format!("{n:X}"))),
        _ => return None,
    };
    Some(if number < 0 { format!("{}{digits}", language.minus) } else { digits })
}

fn group(digits: &str, language: &Language) -> String {
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        let left = digits.len() - i;
        // Hindi has groups of two after the first thousand: 12,34,567.
        let starts = if language.code == "hi" && left > 3 { left % 2 == 1 } else { left.is_multiple_of(3) };
        if i > 0 && starts {
            out.push_str(language.group);
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn texts(code: &str) -> Texts {
        Texts::new(code, "")
    }

    #[test]
    fn the_setting_becomes_a_code_or_auto() {
        for (setting, code) in [
            ("", "auto"),
            ("  ", "auto"),
            ("auto", "auto"),
            ("AUTO", "auto"),
            ("zh-TW", "zh-Hant"),
            ("zh-HK", "zh-Hant"),
            ("zh-MO", "zh-Hant"),
            ("zh-Hant", "zh-Hant"),
            ("zh-Hant-HK", "zh-Hant"),
            ("zhx", "auto"),
            ("zh-CN", "zh-Hans"),
            ("zh-SG", "zh-Hans"),
            ("zh", "zh-Hans"),
            ("pt", "pt-BR"),
            ("pt-br", "pt-BR"),
            ("pt-PT", "pt-PT"),
            ("pt-AO", "pt-BR"),
            ("no", "nb"),
            ("en_US", "en"),
            (" de-DE ", "de"),
            ("fr", "fr"),
            ("JA", "ja"),
            ("xx-YY", "auto"),
            ("é", "auto"),
        ] {
            assert_eq!(normalize(setting), code, "{setting}");
        }
    }

    #[test]
    fn auto_follows_the_system_and_else_is_english() {
        for (setting, system, code) in [
            ("de", "fr-FR", "de"),
            ("zh-TW", "fr-FR", "zh-Hant"),
            ("auto", "fr-FR", "fr"),
            ("auto", "pt-BR", "pt-BR"),
            ("auto", "sw-KE", "en"),
            ("xx", "sw-KE", "en"),
            ("auto", "", "en"),
            ("auto", "zh-CN", "zh-Hans"),
            ("auto", "zh-TW", "zh-Hant"),
            ("auto", "zh_Hant_TW", "zh-Hant"),
            ("auto", "pt-AO", "pt-BR"),
            ("auto", "pt-PT", "pt-PT"),
            ("auto", "no-NO", "nb"),
            ("auto", "zhx", "en"),
        ] {
            assert_eq!(resolve(setting, system).code, code, "{setting} {system}");
        }
        assert_eq!(content_code("auto", "sw-KE"), "sw-KE");
        assert_eq!(content_code("de-AT", "sw-KE"), "de");
        assert_eq!(content_code("", " "), "en");
    }

    #[test]
    fn languages_are_listed_once_with_english_first() {
        assert_eq!(LANGUAGES[0].code, "en");
        assert!(LANGUAGES[1..].windows(2).all(|l| l[0].english_name < l[1].english_name));
        assert_eq!(LANGUAGES.iter().map(|l| l.code.to_lowercase()).collect::<BTreeSet<_>>().len(), LANGUAGES.len());
        assert!(LANGUAGES.iter().all(|l| !l.native_name.trim().is_empty()));
        let right_to_left: Vec<_> = LANGUAGES.iter().filter(|l| l.right_to_left).map(|l| l.code).collect();
        assert_eq!(right_to_left, ["ar", "he"]);

        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/OddSnap/Localization");
        let files: BTreeSet<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(files, LANGUAGES.iter().map(|l| format!("{}.json", l.code)).collect());
    }

    /// The placeholders of a text, sorted. Any other brace is a mistake.
    fn placeholders(text: &str) -> Vec<(usize, &str)> {
        let mut all = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}']) {
            let end = at + rest[at..].find('}').unwrap() + 1;
            let found = placeholder(&rest[at..end]).unwrap_or_else(|| panic!("{text}"));
            assert!(["", "N0", "X"].contains(&found.1), "{text}");
            all.push(found);
            rest = &rest[end..];
        }
        all.sort();
        all
    }

    #[test]
    fn every_file_has_every_text_with_the_placeholders_of_english() {
        let read = |l: &Language| l.texts().unwrap_or_else(|e| panic!("{}: {e}", l.code));
        let english = read(&LANGUAGES[0]);
        for language in &LANGUAGES {
            let texts = read(language);
            assert_eq!(texts.len(), english.len(), "{}", language.code);
            for (key, text) in &texts {
                assert!(english.contains_key(key), "{}: {key}", language.code);
                assert!(!text.trim().is_empty(), "{}: {key}", language.code);
                assert_eq!(placeholders(text), placeholders(key), "{}: {key}", language.code);
            }
        }
    }

    #[test]
    fn translates_what_it_knows() {
        let german = texts("de");
        assert_eq!(texts("en").translate("History"), "History");
        assert_eq!(german.translate("History"), "Verlauf");
        assert_eq!(german.translate("  History "), "  Verlauf ");
        for same in ["", " ", "this-key-does-not-exist-in-any-catalog-12345"] {
            assert_eq!(german.translate(same), same);
        }
    }

    #[test]
    fn translates_only_the_explanation_of_an_error() {
        let german = texts("de");
        let explanation = "OddSnap could not open this image.";
        let translated = german.translate(explanation);
        assert_ne!(translated, explanation);
        assert_eq!(german.translate(&format!("{explanation}\nAccess denied (0x5)")), format!("{translated}\nAccess denied (0x5)"));
        assert_eq!(german.translate("Save\nDelete"), "Save\nDelete");
    }

    #[test]
    fn fills_in_names_and_numbers() {
        assert_eq!(texts("en").format("Saved to {0}", &["a{1}.png".into()]), "Saved to a{1}.png");
        assert_eq!(texts("de").format("{0} AI redirect provider", &["X".into()]), "KI-Weiterleitungsanbieter: X");
        let fill = |code: &str, text: &str, args: &[Arg]| fill(text, args, resolve(code, ""));
        assert_eq!(fill("en", "{1} {{0}} {0}", &["a".into(), 2.into()]), "2 {0} a");
        assert_eq!(fill("en", "0x{0:X} 0x{1:X}", &[0x7C.into(), (-2147024891).into()]), "0x7C 0x80070005");
        // A mistake stays as it is.
        assert_eq!(fill("en", "{0} {1} {x} { é", &["a".into()]), "a {1} {x} { é");
        for (code, number, seen) in [
            ("en", 999, "999"),
            ("en", 1000, "1,000"),
            ("en", 1234567, "1,234,567"),
            ("de", 1234567, "1.234.567"),
            ("fr", 123456, "123\u{202F}456"),
            ("hi", 1234567, "12,34,567"),
            ("hi", 123456, "1,23,456"),
            ("ar", 1234, "1\u{66C}234"),
            ("sv", -1234, "\u{2212}1\u{A0}234"),
        ] {
            assert_eq!(fill(code, "{0:N0}", &[number.into()]), seen, "{code}");
        }
        assert_eq!(fill("de", "{0}", &[1234567.into()]), "1234567");
    }

    #[test]
    fn only_english_has_a_singular() {
        assert_eq!(texts("en").singular_if_one(1, "1 captures"), "1 capture");
        assert_eq!(texts("en").singular_if_one(2, "2 captures"), "2 captures");
        assert_eq!(texts("es").singular_if_one(1, "1 capturas"), "1 capturas");
    }

    fn on(system: System, code: &str) -> Texts {
        Texts::on(system, code, "")
    }

    const OTHERS: [System; 2] = [System::Linux, System::Mac];

    #[test]
    fn every_language_has_the_same_words_of_each_system() {
        let english: HashMap<String, String> = LANGUAGES[0].texts().unwrap();
        for system in OTHERS {
            let words = system::own_words(system);
            assert_eq!(words.keys().map(String::as_str).collect::<BTreeSet<_>>(), LANGUAGES.iter().map(|l| l.code).collect());
            for (code, texts) in &words {
                assert_eq!(texts.keys().collect::<BTreeSet<_>>(), words["en"].keys().collect(), "{code}");
                for (key, text) in texts {
                    assert!(english.contains_key(key), "{key}");
                    assert_eq!(placeholders(text), placeholders(key), "{code}: {key}");
                }
            }
        }
    }

    #[test]
    fn no_text_names_windows_elsewhere() {
        let english: HashMap<String, String> = LANGUAGES[0].texts().unwrap();
        for system in OTHERS {
            let wrong: &[&str] = if system == System::Mac { &["Windows", "Explorer", "Recycle Bin", "Ctrl", "Strg"] } else { &["Windows", "Explorer", "Recycle Bin"] };
            for language in &LANGUAGES {
                let texts = on(system, language.code);
                for key in english.keys().filter(|key| !["Windows only", "Windows-only detection", "Windows window"].contains(&key.as_str())) {
                    let text = texts.translate(key);
                    assert!(!wrong.iter().any(|name| text.contains(name)), "{}: {text}", language.code);
                }
            }
        }
    }

    #[test]
    fn unpacked_texts_are_those_of_the_files() {
        for language in &LANGUAGES {
            let file = format!("{}/../../src/OddSnap/Localization/{}.json", env!("CARGO_MANIFEST_DIR"), language.code);
            let file: HashMap<String, String> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
            assert!(language.texts().unwrap() == file, "{}", language.code);
        }
    }

    #[test]
    #[ignore = "only to measure"]
    fn unpacking_a_language() {
        let mut times: Vec<_> = (0..200)
            .map(|_| {
                let began = std::time::Instant::now();
                assert!(LANGUAGES[13].texts().unwrap().len() > 2000);
                began.elapsed()
            })
            .collect();
        times.sort();
        println!("{:?} at best, {:?} in the middle", times[0], times[100]);
    }

    #[test]
    fn windows_keeps_its_texts() {
        assert!(on(System::Windows, "en").texts.is_empty());
        for language in &LANGUAGES[1..] {
            assert_eq!(on(System::Windows, language.code).texts, language.texts().unwrap());
        }
    }

    #[test]
    fn each_system_has_its_own_words() {
        for (text, linux, mac) in [
            ("Start OddSnap automatically when Windows starts.", "Start OddSnap automatically when you log in.", "Open OddSnap automatically when you log in."),
            ("Windows could not install it. You can download it yourself instead.", "The system could not install it. You can download it yourself instead.", "macOS could not install it. You can download it yourself instead."),
            ("Use the Windows system language for text recognition when available.", "Use the system language for text recognition when available.", "Use the macOS system language for text recognition when available."),
            ("Export your settings to a file, or import them on another PC.", "Export your settings to a file, or import them on another PC.", "Export your settings to a file, or import them on another Mac."),
            ("Opened {0}. Use Ctrl+V in the chat box.", "Opened {0}. Use Ctrl+V in the chat box.", "Opened {0}. Use \u{2318}V in the chat box."),
            ("Ctrl and scroll", "Ctrl and scroll", "\u{2318} and scroll"),
            ("Windows only", "Windows only", "Windows only"),
            ("History", "History", "History"),
            // A text of the user is not from here.
            ("My Windows PC", "My Windows PC", "My Windows PC"),
        ] {
            assert_eq!((&*on(System::Linux, "en").translate(text), &*on(System::Mac, "en").translate(text)), (linux, mac));
        }
        assert_eq!(on(System::Mac, "en").format("Opened {0}. Use Ctrl+V in the chat box.", &["Ctrl+V.png".into()]), "Opened Ctrl+V.png. Use \u{2318}V in the chat box.");
        assert_ne!(on(System::Mac, "de").translate("Ctrl and scroll"), texts_of_windows("de", "Ctrl and scroll"));
    }

    fn texts_of_windows(code: &str, text: &str) -> String {
        on(System::Windows, code).translate(text).into_owned()
    }
}
