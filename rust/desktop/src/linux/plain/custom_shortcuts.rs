//! GNOME before version 48 and COSMIC have no shortcuts for programs. There they go to the custom ones in the keyboard
//! settings. One of them tells the running OddSnap, or starts it when it is not running.

pub const NAME: &str = "com.jasperdevs.oddsnap";
pub const PLACE: &str = "/com/jasperdevs/oddsnap";
pub const FOLDER: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// Such as "scroll-capture".
    pub word: &'static str,
    /// What it does, in the language of the user.
    pub name: String,
    /// As `keys::trigger` writes it.
    pub trigger: String,
}

/// The C# app had other words than the settings file has, and KDE and the portals keep what the user chose for them.
pub fn lasting_word(word: &'static str) -> &'static str {
    match word {
        "rect" => "capture",
        "free" => "freeform",
        "_fullscreen" => "fullscreen",
        "_activeWindow" => "active-window",
        "_lastRegion" => "last-region",
        "_copyOnly" => "copy-only",
        "_scrollCapture" => "scroll-capture",
        "_record" => "gif",
        "_recordGif" => "record-gif",
        "_pinLast" => "pin-last",
        "_recent" => "recent",
        "_toolbar" => "toolbar",
        oddsnap_pages::AI_REDIRECT => "ai-redirect",
        _ => word,
    }
}

fn quote(text: &str, sign: char) -> String {
    format!("{sign}{}{sign}", text.replace('\\', "\\\\").replace(sign, &format!("\\{sign}")))
}

/// For `gsettings`.
pub fn gnome_text(text: &str) -> String {
    quote(text, '\'')
}

pub fn gnome_place(word: &str) -> String {
    format!("{FOLDER}oddsnap-{word}/")
}

/// From how portals write it, like CTRL+SHIFT+s, to how GNOME does.
pub fn gnome_keys(trigger: &str) -> String {
    [("CTRL+", "<Control>"), ("ALT+", "<Alt>"), ("SHIFT+", "<Shift>"), ("LOGO+", "<Super>")]
        .iter()
        .fold(trigger.to_owned(), |text, (from, to)| text.replace(from, to))
}

/// The places in "['/a/', '/b/']". None in "@as []".
pub fn gnome_list(text: &str) -> Vec<String> {
    text.split('\'').skip(1).step_by(2).map(str::to_owned).collect()
}

/// The list with ours in it. Those of the user stay as they are.
pub fn gnome_with_ours(listed: &[String], ours: &[Shortcut]) -> Vec<String> {
    let start = gnome_place("").trim_end_matches('/').to_owned();
    listed.iter().filter(|place| !place.starts_with(&start)).cloned().chain(ours.iter().map(|one| gnome_place(one.word))).collect()
}

/// The word that starts OddSnap with the same action. It takes longer than telling it, and what should be in the picture
/// could be gone by then, so what needs a running OddSnap is a capture.
fn start_word(word: &str) -> &str {
    match word {
        "ocr" => "text",
        "picker" => "color",
        "gif" => "record",
        "record-gif" => "gif",
        "active-window" => "window",
        "scroll-capture" => "scroll",
        "last-region" => "last",
        "pin-last" => "pin",
        "copy-only" => "copy",
        "fullscreen" | "scan" | "sticker" | "toolbar" | "recent" => word,
        _ => "capture",
    }
}

pub fn command(program: &str, word: &str) -> String {
    let tell = format!("gdbus call --session --dest {NAME} --object-path {PLACE} --method {NAME}.Press \"$2\" >/dev/null 2>&1 || exec \"$1\" \"$3\"");
    format!("sh -c '{tell}' oddsnap '{}' {word} {}", program.replace('\'', "'\\''"), start_word(word))
}

pub fn cosmic_entry(shortcut: &Shortcut, program: &str) -> String {
    let mut parts: Vec<&str> = shortcut.trigger.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    let held: Vec<&str> = parts.iter().map(|part| match *part { "CTRL" => "Ctrl", "ALT" => "Alt", "SHIFT" => "Shift", _ => "Super" }).collect();
    format!(
        "(modifiers: [{}], key: {}, description: Some({})): Spawn({})",
        held.join(", "),
        quote(key, '"'),
        quote(&format!("OddSnap: {}", shortcut.name), '"'),
        quote(&command(program, shortcut.word), '"')
    )
}

/// The file of COSMIC with these entries in place of the ones we wrote before. None when it is not what we know.
pub fn cosmic_change(text: &str, ours: &[String]) -> Option<String> {
    let mut others = Vec::new();
    if !text.trim().is_empty() {
        let entries = split(text)?;
        let before = entries.len();
        others = entries.into_iter().filter(|entry| !entry.contains(NAME)).collect();
        if others.len() == before && ours.is_empty() {
            return Some(text.to_owned());
        }
    }
    // Of two for the same keys COSMIC takes the last, so those of the user come after ours.
    let all: String = ours.iter().chain(&others).map(|entry| format!("    {entry},\n")).collect();
    Some(format!("{{\n{all}}}\n"))
}

/// What is between the braces, cut at the commas that are not inside of something.
fn split(text: &str) -> Option<Vec<String>> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let (mut entries, mut depth, mut start) = (Vec::new(), 0, 0);
    let mut letters = inner.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        let next = letters.peek().map(|next| next.1);
        match letter {
            '"' => loop {
                match letters.next()?.1 {
                    '\\' => drop(letters.next()),
                    '"' => break,
                    _ => {}
                }
            },
            // Comments and raw strings, which COSMIC does not write itself.
            '/' if matches!(next, Some('/' | '*')) => return None,
            'r' if matches!(next, Some('"' | '#')) => return None,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            ',' if depth == 0 => {
                entries.push(inner[start..at].trim().to_owned());
                start = at + 1;
            }
            _ => {}
        }
    }
    entries.push(inner[start..].trim().to_owned());
    entries.retain(|entry| !entry.is_empty());
    (depth == 0).then_some(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut() -> Shortcut {
        Shortcut { word: "ocr", name: "Text \"capture\"".into(), trigger: "CTRL+LOGO+t".into() }
    }

    #[test]
    fn a_shortcut_keeps_the_word_it_had() {
        let words = ["rect", "free", "_record", "_recordGif", oddsnap_pages::AI_REDIRECT, "ocr", "center"].map(lasting_word);
        assert_eq!(words, ["capture", "freeform", "gif", "record-gif", "ai-redirect", "ocr", "center"]);
    }

    #[test]
    fn gnome_keeps_what_the_user_has() {
        assert_eq!(gnome_keys("CTRL+ALT+SHIFT+LOGO+Print"), "<Control><Alt><Shift><Super>Print");
        assert_eq!(gnome_text("it's \\"), "'it\\'s \\\\'");
        assert!(gnome_list("@as []").is_empty());
        let listed = gnome_list(&format!("['{FOLDER}custom0/', '{FOLDER}oddsnap-old/']"));
        assert_eq!(listed.len(), 2);
        assert_eq!(gnome_with_ours(&listed, &[shortcut()]), [format!("{FOLDER}custom0/"), format!("{FOLDER}oddsnap-ocr/")]);
        assert_eq!(gnome_with_ours(&listed, &[]), [format!("{FOLDER}custom0/")]);
    }

    #[test]
    fn the_command_tells_or_starts() {
        let command = command("/home/a b/it's.AppImage", "scroll-capture");
        assert!(command.starts_with("sh -c 'gdbus call --session --dest com.jasperdevs.oddsnap --object-path /com/jasperdevs/oddsnap"), "{command}");
        assert!(command.ends_with(" oddsnap '/home/a b/it'\\''s.AppImage' scroll-capture scroll"), "{command}");
        assert_eq!([start_word("ruler"), start_word("scan"), start_word("capture")], ["capture", "scan", "capture"]);
    }

    #[test]
    fn cosmic_puts_ours_before_those_of_the_user() {
        let entry = cosmic_entry(&shortcut(), "/opt/oddsnap");
        assert!(entry.starts_with("(modifiers: [Ctrl, Super], key: \"t\", description: Some(\"OddSnap: Text \\\"capture\\\"\")): Spawn(\"sh -c 'gdbus"), "{entry}");
        let users = "(modifiers: [Super], key: \"e, }\"): Spawn(\"a\\\"b,c\")";
        let first = cosmic_change(&format!("{{\n    {users},\n}}"), std::slice::from_ref(&entry)).unwrap();
        assert_eq!(first, format!("{{\n    {entry},\n    {users},\n}}\n"));
        assert_eq!(cosmic_change(&first, std::slice::from_ref(&entry)).unwrap(), first);
        assert_eq!(cosmic_change(&first, &[]).unwrap(), format!("{{\n    {users},\n}}\n"));
        assert_eq!(cosmic_change("", &[]).unwrap(), "{\n}\n");
    }

    #[test]
    fn cosmic_files_that_are_not_understood_stay() {
        for text in ["{ // mine\n}", "{ a: r\"x\" }", "{ (a }", "{ \"open }", "[]", "{ ) ( }", "{ /* */ }"] {
            assert_eq!(cosmic_change(text, &["x".into()]), None, "{text}");
        }
    }
}
