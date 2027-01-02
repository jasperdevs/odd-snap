//! What is new, once after an update.

use crate::{Event, Part, Press, View};
use oddsnap_languages::Texts;

pub const WEBSITE: &str = "https://getoddsnap.com/";
pub const ISSUES: &str = "https://github.com/jasperdevs/odd-snap/issues/new/choose";

/// From the release on GitHub, in English.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub text: String,
    /// In bold before it.
    pub label: String,
    pub is_heading: bool,
}

/// Whether the notes of this version have to be shown at this start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Nothing to do.
    Yes,
    /// Nothing to show, but this version has to be remembered.
    Remember,
    /// At the next start, because of a game.
    Later,
    /// Show the notes and remember it once they are here.
    No,
}

/// `last` is the setting "LastNewsSeen", `is_wanted` "ShowNewsAfterUpdate". For someone new nothing is new. Turned off,
/// a version counts as seen, so turning it on again does not bring up old news.
pub fn is_due(last: &str, version: &str, is_wanted: bool, is_new_here: bool, has_game: bool) -> Seen {
    match () {
        _ if last == version => Seen::Yes,
        _ if is_new_here || !is_wanted => Seen::Remember,
        _ if has_game => Seen::Later,
        _ => Seen::No,
    }
}

pub struct News(pub Vec<Note>);

/// What a button of it wants. All but the link close it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Open(&'static str),
    OpenAndClose(&'static str),
    /// "ShowNewsAfterUpdate" goes off.
    Never,
    Close,
}

impl News {
    pub fn view(&self, texts: &Texts) -> View {
        let say = |text: &str| texts.translate(text).into_owned();
        let press = |id, label, is_main| Press { id, label: say(label), is_main, ..Press::default() };
        View {
            title: say("What's new in OddSnap"),
            width: 480,
            stays_on_top: true,
            is_in_corner: true,
            is_left_to_right: true,
            body: vec![
                Part::Title(say("What's new in OddSnap")),
                Part::Notes(self.0.clone(), 260),
                Part::Link { id: "report", label: say("Report bugs or request features") },
            ],
            buttons: vec![press("never", "Don't show again", false), press("website", "Website", false), press("close", "Close", true)],
            ..View::default()
        }
    }

    pub fn event(&self, id: &str, event: Event) -> Option<Wish> {
        match (id, event) {
            ("report", Event::Pressed) => Some(Wish::Open(ISSUES)),
            ("website", Event::Pressed) => Some(Wish::OpenAndClose(WEBSITE)),
            ("never", Event::Pressed) => Some(Wish::Never),
            ("close", Event::Pressed) | (_, Event::Closing) => Some(Wish::Close),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_come_once() {
        assert_eq!(is_due("v1", "v1", true, false, false), Seen::Yes);
        assert_eq!(is_due("v1", "v2", true, false, false), Seen::No);
        assert_eq!(is_due("v1", "v2", true, false, true), Seen::Later);
        assert_eq!(is_due("v1", "v2", false, false, true), Seen::Remember);
        assert_eq!(is_due("", "v2", true, true, false), Seen::Remember);
    }
}
