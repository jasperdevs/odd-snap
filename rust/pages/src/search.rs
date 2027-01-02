//! Finds settings by what someone types, in English and in the language of the app. The rules of `SettingsSearchMatcher.cs`.

use crate::{content::pages, Here, Kind, List, Page, Row, Values};
use oddsnap_languages::Texts;

/// Words people type for things that have another name here.
const SAME: [&[&str]; 21] = [
    &["shortcut", "hotkey", "keybind", "keyboard"],
    &["folder", "directory", "path", "location"],
    &["startup", "autostart", "boot"],
    &["camera", "webcam", "facecam"],
    &["microphone", "mic"],
    &["cursor", "pointer", "mouse"],
    &["preview", "toast", "notification", "popup"],
    &["toolbar", "dock"],
    &["monitor", "screen", "display", "overlay"],
    &["text", "ocr", "index"],
    &["recording", "record", "video"],
    &["sound", "audio", "mute", "volume"],
    &["back up", "backup", "export", "import"],
    &["capture", "screenshot"],
    &["sticker", "background removal", "cutout"],
    &["scale", "size", "zoom"],
    &["delay", "timer", "countdown"],
    &["format", "png", "jpg", "jpeg", "filetype"],
    &["tutorial", "how it works"],
    &["log", "debug"],
    &["animation", "motion", "transition"],
];

const MOST: usize = 8;

pub const NOTHING_FOUND: &str = "No matching settings";
pub const NO_LANGUAGES: &str = "No languages match that filter.";

/// The places of the choices that a long list keeps after this was typed. Each is its text and its code.
pub fn matching<'a>(all: impl IntoIterator<Item = (&'a str, &'a str)>, typed: &str) -> Vec<usize> {
    let typed = typed.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&typed);
    all.into_iter().enumerate().filter(|(_, (label, code))| has(label) || has(code)).map(|(place, _)| place).collect()
}

pub struct Found {
    pub page: &'static Page,
    /// Empty when there is nothing to say beside the page.
    pub group: &'static str,
    /// In English.
    pub title: &'static str,
    pub hit: Hit,
}

pub enum Hit {
    Page,
    Row(&'static Row),
    /// The row of this tool.
    Tool(&'static str),
}

/// The best first. Nothing for less than two letters.
pub fn search(query: &str, texts: &Texts, values: &Values, here: &Here) -> Vec<Found> {
    let query = query.trim().to_lowercase();
    if query.chars().count() < 2 {
        return Vec::new();
    }
    let both = |text: &str| [text.to_lowercase(), texts.translate(text).to_lowercase()];
    let mut all: Vec<(u8, Found)> = Vec::new();
    let mut add = |details: &[&str], found: Found| {
        let details: Vec<String> = details.iter().filter(|d| !d.is_empty()).flat_map(|d| both(d)).collect();
        let score = score(&query, &both(found.title), &details);
        let known = all.iter().any(|(_, f)| f.title == found.title && std::ptr::eq(f.page, found.page));
        if score > 0 && !known {
            all.push((score, found));
        }
    };
    for page in pages() {
        add(page.words, Found { page, group: "", title: page.title, hit: Hit::Page });
        for group in page.groups.iter().filter(|g| g.shown.holds(values, here)) {
            let title = if group.title == page.title { "" } else { group.title };
            for row in group.rows.iter().filter(|r| r.shown.holds(values, here)) {
                for control in &row.controls {
                    let Kind::List(list @ (List::ToolbarTools | List::MoreTools | List::OtherShortcuts)) = control.kind else {
                        continue;
                    };
                    for row in values.tool_rows(list) {
                        let hit = Hit::Tool(row.tool.id);
                        add(
                            &["Keyboard shortcuts", "Toolbar", page.title],
                            Found { page, group: title, title: row.tool.label, hit },
                        );
                    }
                }
                if !row.title.is_empty() {
                    let found = Found { page, group: title, title: row.title, hit: Hit::Row(row) };
                    add(&[row.description, group.title, page.title], found);
                }
            }
        }
    }
    all.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    all.into_iter().take(MOST).map(|(_, found)| found).collect()
}

/// Every word has to be somewhere. All in small letters.
fn score(query: &str, titles: &[String], details: &[String]) -> u8 {
    let any = |texts: &[String], test: &dyn Fn(&str) -> bool| texts.iter().any(|text| test(text));
    if any(titles, &|t| t == query) {
        return 100;
    }
    if any(titles, &|t| t.starts_with(query)) {
        return 90;
    }
    if any(titles, &|t| starts_word(t, query)) {
        return 80;
    }
    let word_score = |word: &str| {
        if any(titles, &|t| t.contains(word)) {
            70
        } else if any(titles, &|t| has_same(t, word)) {
            60
        } else if any(details, &|t| t.contains(word)) {
            40
        } else if any(details, &|t| has_same(t, word)) {
            20
        } else {
            0
        }
    };
    query.split_whitespace().map(word_score).min().unwrap_or(0)
}

fn starts_word(text: &str, query: &str) -> bool {
    text.find(query).is_some_and(|at| text[..at].chars().next_back().is_some_and(|c| !c.is_alphanumeric()))
}

fn has_same(text: &str, word: &str) -> bool {
    // With fewer letters, "re" would find everything about recording.
    let text = format!(" {text}");
    word.chars().count() >= 3
        && SAME.iter().filter(|g| g.iter().any(|e| e.starts_with(word))).any(|g| g.iter().any(|e| starts_word(&text, e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::tests::from;
    use crate::{Fact, System};

    fn score_of(query: &str, title: &str, detail: &str) -> u8 {
        score(&query.to_lowercase(), &[title.to_lowercase()], &[detail.to_lowercase()])
    }

    #[test]
    fn finds_by_other_words_in_any_order() {
        for (query, title, detail) in [
            ("hotkey", "Rectangle select", "Keyboard shortcuts"),
            ("webcam", "Show camera in recordings", ""),
            ("directory", "Save folder", ""),
            ("export", "Back up settings", ""),
            ("autostart", "Launch on startup", ""),
            ("folder save", "Save folder", ""),
            ("SAVE FOL", "Save folder", ""),
        ] {
            assert!(score_of(query, title, detail) > 0, "{query}");
        }
        for query in ["save banana", "xyz"] {
            assert_eq!(score_of(query, "Save folder", ""), 0, "{query}");
        }
    }

    #[test]
    fn a_long_list_gets_shorter() {
        let all = [("Auto-detect", "auto"), ("German", "de"), ("Danish", "da"), ("Русский", "ru")];
        assert_eq!(matching(all, ""), [0, 1, 2, 3]);
        assert_eq!(matching(all, " DE"), [0, 1]);
        assert_eq!(matching(all, "рус"), [3]);
        assert_eq!(matching(all, "xyz"), [0; 0]);
    }

    #[test]
    fn titles_are_above_descriptions() {
        let start = score_of("sound", "Sound pack", "");
        let inside = score_of("sound", "Mute capture sounds", "");
        let detail = score_of("sound", "Custom file", "Choose the sounds OddSnap plays.");
        assert!(start > inside && inside > detail && detail > 0);
    }

    #[test]
    fn finds_pages_rows_and_tools_that_are_shown() {
        let texts = Texts::new("de", "en");
        let here = |facts| Here { system: System::Windows, facts };
        let values = from("{}");
        let titles =
            |query: &str, facts| search(query, &texts, &values, &here(facts)).iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles("capture", vec![])[0], "Capture");
        assert_eq!(titles("save folder", vec![])[0], "Save folder");
        assert_eq!(titles("dropbox", vec![])[0], "Uploads");
        assert!(titles("releases", vec![]).contains(&"Releases"));
        assert!(!titles("releases", vec![Fact::StoreVersion]).contains(&"Releases"));
        assert!(titles("jpg quality", vec![]).is_empty());
        assert!(titles("s", vec![]).is_empty() && titles(" ", vec![]).is_empty());
        assert!(titles("on", vec![]).len() <= MOST);
        let german = texts.translate("Save folder").into_owned();
        assert_ne!(german, "Save folder");
        assert_eq!(titles(&german, vec![])[0], "Save folder");
        let found = search("arrow", &texts, &values, &here(vec![]));
        assert!(matches!(found[0].hit, Hit::Tool("arrow")) && found[0].page.title == "Tools");
    }
}
