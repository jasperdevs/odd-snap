//! The texts are written for Windows. What has another name on macOS or Linux is in the files `mac.json` and `linux.json`
//! of the C# app, by language, and everything else that only names the system gets its name here.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
    Mac,
}

impl System {
    pub const HERE: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };

    fn file(self) -> &'static str {
        match self {
            Self::Windows => "{}",
            Self::Linux => include_str!("../../../src/OddSnap.Desktop/Localization/linux.json"),
            Self::Mac => include_str!("../../../src/OddSnap.Desktop/Localization/mac.json"),
        }
    }
}

pub(crate) type Words = HashMap<String, String>;

/// These mean the windows of apps, not the system.
const ABOUT_WINDOWS_OF_APPS: [&str; 3] = ["Windows only", "Windows-only detection", "Windows window"];

/// By language.
pub(crate) fn own_words(system: System) -> HashMap<String, Words> {
    serde_json::from_str(system.file()).unwrap_or_default()
}

/// Puts the words of the system in place of those of Windows.
pub(crate) fn use_words(system: System, language: &str, texts: &mut Words) {
    if system == System::Windows {
        return;
    }
    for (key, text) in texts.iter_mut() {
        if !ABOUT_WINDOWS_OF_APPS.contains(&key.as_str()) {
            *text = named(text, system, language == "en");
        }
        if system == System::Mac {
            *text = with_command(text);
        }
    }
    texts.extend(own_words(system).remove(language).unwrap_or_default());
}

fn is_of_a_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Replaces a word where it stands alone. `new` gets what is before and after it, and gives the text for it and how much of
/// what follows goes away with it.
fn replace_word(text: &str, word: &str, new: impl Fn(&str, &str) -> (&'static str, usize)) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, _) in text.match_indices(word) {
        let (before, after) = (&text[..at], &text[at + word.len()..]);
        if before.chars().next_back().is_some_and(is_of_a_word) || after.chars().next().is_some_and(is_of_a_word) {
            continue;
        }
        let (new, more) = new(before, after);
        out += &text[done..at];
        out += new;
        done = at + word.len() + more;
    }
    out + &text[done..]
}

fn named(text: &str, system: System, is_english: bool) -> String {
    match system {
        System::Windows => text.to_owned(),
        System::Mac => replace_word(&text.replace("Windows", "macOS"), "PC", |_, _| ("Mac", 0)),
        System::Linux if !is_english => text.replace("Windows", "Linux"),
        // In English "the system" reads better than the name of the one Linux system or another.
        System::Linux => replace_word(text, "Windows", |before, after| {
            // "the Windows language" and "Windows system language" are both "the system language".
            let is_said_twice = after.starts_with(" system language");
            let is_about_language = is_said_twice || after.starts_with(" language");
            let new = match before {
                _ if before.is_empty() || before.trim_end().ends_with(['.', '!', '?']) => "The system",
                _ if is_about_language && before.ends_with("the ") => "system",
                _ => "the system",
            };
            (new, if is_said_twice && !before.is_empty() { " system".len() } else { 0 })
        }),
    }
}

/// The key of a Mac, with the "+" between it and a letter: Ctrl+V is ⌘V.
fn with_command(text: &str) -> String {
    let is_letter = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_alphabetic());
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    while let Some(at) = ["Ctrl", "Strg"].iter().filter_map(|name| text[done..].find(name)).min() {
        let (start, end) = (done + at, done + at + 4);
        let after = &text[end..];
        out += &text[done..start];
        done = end;
        if is_letter(text[..start].chars().next_back()) || is_letter(after.chars().next()) {
            out += &text[start..end];
        } else {
            out.push('\u{2318}');
            done = text.len() - after_plus(after).unwrap_or(after).len();
        }
    }
    out + &text[done..]
}

/// What comes after a "+", with a space on each side at most, when that is one large letter.
fn after_plus(text: &str) -> Option<&str> {
    fn no_space(text: &str) -> &str {
        text.strip_prefix(char::is_whitespace).unwrap_or(text)
    }
    let letter = no_space(no_space(text).strip_prefix('+')?);
    let mut letters = letter.chars();
    (letters.next()?.is_ascii_uppercase() && !letters.next().is_some_and(|next| next.is_ascii_alphabetic())).then_some(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_begins_with_a_large_letter() {
        let text = "Turn it off. Windows keeps it, and Windows is asked.";
        assert_eq!(named(text, System::Linux, true), "Turn it off. The system keeps it, and the system is asked.");
    }

    #[test]
    fn the_control_key_becomes_the_command_key() {
        for (text, expected) in [
            ("Ctrl+V", "⌘V"),
            ("press Ctrl + C.", "press ⌘C."),
            ("Strg+V drücken", "⌘V drücken"),
            ("Ctrl+Shift+Z", "⌘+Shift+Z"),
            ("Ctrl++", "⌘++"),
            ("CtrlCtrl aCtrl", "CtrlCtrl aCtrl"),
            ("Ctrl, Ctrl+Vé", "⌘, ⌘Vé"),
            ("按Ctrl+V键", "按⌘V键"),
            ("Ctrl", "⌘"),
        ] {
            assert_eq!(with_command(text), expected);
        }
    }

    #[test]
    fn the_system_gets_its_name() {
        for (text, english, other, mac) in [
            ("Windows did it", "The system did it", "Linux did it", "macOS did it"),
            ("Ask Windows.", "Ask the system.", "Ask Linux.", "Ask macOS."),
            ("Use the Windows language", "Use the system language", "Use the Linux language", "Use the macOS language"),
            ("a Windows system language", "a the system language", "a Linux system language", "a macOS system language"),
            ("this PC, PCs, 这台PC上 PC", "this PC, PCs, 这台PC上 PC", "this PC, PCs, 这台PC上 PC", "this Mac, PCs, 这台PC上 Mac"),
        ] {
            let all = [named(text, System::Linux, true), named(text, System::Linux, false), named(text, System::Mac, true)];
            assert_eq!(all, [english, other, mac]);
        }
    }
}
