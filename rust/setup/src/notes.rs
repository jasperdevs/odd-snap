//! What changed in a version, as its release on GitHub says it. The app has no copy, so a correction there is enough.

use crate::names::Names;
use crate::updates::{get, read_text};
use oddsnap_uploads::{Client, Failure, Stop};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub text: String,
    /// The short text in bold in front, if there is one.
    pub label: String,
    pub is_heading: bool,
}

const MOST: u64 = 2 * 1024 * 1024;

/// `version` is a label, "v0.11.4". Empty when that version has no release or no notes. An error means to try again
/// at the next start.
pub fn load(client: &dyn Client, names: &Names, version: &str) -> Result<Vec<Note>, Failure> {
    let repository = names.website.trim_start_matches("https://github.com/");
    let url = format!("https://api.github.com/repos/{repository}/releases/tags/{version}");
    let end = Instant::now() + Duration::from_secs(15);
    let response = get(client, names, version, &url, &Stop::default().until(end))?;
    if response.status == 404 {
        return Ok(Vec::new());
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::Other(format!("GitHub returned HTTP {}.", response.status)));
    }
    let release: serde_json::Value = serde_json::from_str(&read_text(response, MOST)?).map_err(|error| Failure::Other(error.to_string()))?;
    Ok(read(release["body"].as_str().unwrap_or_default()))
}

/// The headings and changes under "What's new". The downloads around it are left out.
pub fn read(body: &str) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut changes = false;
    for line in body.lines().map(str::trim) {
        if line.starts_with("## ") {
            changes = line == "## What's new";
        } else if !changes {
        } else if let Some(heading) = line.strip_prefix("### ") {
            notes.push(Note { text: plain(heading), is_heading: true, ..Note::default() });
        } else if let Some(change) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let labeled = change.strip_prefix("**").and_then(|rest| rest.split_once("**")).filter(|(label, _)| !label.is_empty());
            let (label, text) = labeled.unwrap_or(("", change));
            notes.push(Note { text: plain(text), label: plain(label), is_heading: false });
        }
    }
    if notes.iter().all(|note| note.is_heading) {
        notes.clear();
    }
    notes
}

/// Without the marks that GitHub turns into links, code and bold text.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let link = after.split_once("](").and_then(|(name, address)| Some((name, address.split_once(')')?.1)));
        match link {
            Some((name, after)) if !name.is_empty() && !name.contains(']') => {
                out.push_str(name);
                rest = after;
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    (out + rest).replace('`', "").replace("**", "").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_the_changes_of_the_release_without_marks() {
        let body = "<p><a href=\"https://example.com/setup.exe\">Setup</a></p>\r\n\r\n- A download, which is not a change.\r\n\r\n\
            ## What's new\r\n\r\n### New\r\n- **New website.** Visit [example.com](https://example.com/).\r\n- Run `OddSnap.exe`.\r\n\r\n\
            Found a bug? [Report it here](https://example.com/).\r\n\r\n## Other downloads\r\n- Not a change either.";
        let note = |text: &str, label: &str, is_heading| Note { text: text.into(), label: label.into(), is_heading };
        assert_eq!(read(body), [note("New", "", true), note("Visit example.com.", "New website.", false), note("Run OddSnap.exe.", "", false)]);
    }

    #[test]
    fn notes_without_changes_are_empty() {
        for body in ["", "## Changes\n- From an older release.", "## What's new\n### New\n"] {
            assert!(read(body).is_empty());
        }
    }

    #[test]
    fn the_next_release_has_notes_for_the_app() {
        let changes = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CHANGELOG.md");
        assert!(!read(&format!("## What's new\n{}", std::fs::read_to_string(changes).unwrap())).is_empty());
    }

    #[test]
    fn brackets_that_are_no_link_stay() {
        assert_eq!(plain("a [b] c [d](e) [f"), "a [b] c d [f");
    }
}
