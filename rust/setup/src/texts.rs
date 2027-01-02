//! What is shown about updates and removing, as plain values. The English texts are the keys of the translations.

use crate::updates::Problem;
use oddsnap_uploads::Translate;

pub(crate) fn fill(translate: &Translate, text: &str, part: &str) -> String {
    translate(text).replace("{0}", part)
}

/// A question with two buttons. Closing it means no.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub title: &'static str,
    pub text: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    /// The button for yes is red.
    pub is_loss: bool,
}

pub const UNINSTALL: Question = Question {
    title: "Confirm uninstall",
    text: "Uninstall OddSnap? This will remove the app data and try to remove the app folder.",
    yes: "Uninstall",
    no: "Cancel",
    is_loss: true,
};

/// A short message in the corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub title: String,
    pub text: String,
    pub is_error: bool,
}

pub fn uninstalling(translate: &Translate) -> Message {
    message(translate, "Uninstalling", translate("OddSnap will close and remove its files."))
}

/// Once per start, 3 seconds after it, when the setting is on. Not in the Store copy.
pub fn update_available(label: &str, translate: &Translate) -> Message {
    message(translate, "Update available", fill(translate, "{0} is ready. Update in Settings -> About.", label))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// "Check now", or "Checking..." while it can't be pressed.
    Check,
    Update,
    /// This copy can't update itself, so the installer is opened in the browser.
    OpenRelease,
    Cancel,
}

/// Where looking for an update and installing it is. Labels are like "v0.11.4".
#[derive(Clone, Copy, Debug)]
pub enum Step<'a> {
    /// Nothing is known yet.
    Unknown,
    Checking,
    /// `asked` is false when it was looked for without the user asking.
    UpToDate { asked: bool },
    CheckFailed { asked: bool, reason: &'a str },
    Available { can_update_itself: bool },
    /// The page was opened in the browser, or not.
    Opened { worked: bool },
    Preparing,
    Downloading { percent: u8 },
    /// Everything is saved, and the updater is about to start.
    Leaving,
    /// `opened` is if the installer was opened in the browser instead. Not for `Problem::Canceled`: then it is
    /// `Available` again.
    Failed { problem: &'a Problem, opened: bool },
}

/// The row about the program in Settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub detail: String,
    /// The bar, in percent.
    pub progress: Option<u8>,
    pub button: Button,
    pub button_text: String,
    pub can_press: bool,
}

const STALLED: &str = "The update download stopped making progress for {0} seconds. OddSnap will open the latest setup download so you can install it manually.";
const NOT_INSTALLED: &str = "OddSnap could not install the update automatically. OddSnap will try to open the latest setup download.";

/// `current` is the version of this copy.
pub fn row(step: Step, current: &str, translate: &Translate) -> Row {
    let version = |state: &str| {
        let version = fill(translate, "Version {0}", current.trim_start_matches('v'));
        if state.is_empty() {
            version
        } else {
            format!("{version} · {}", translate(state))
        }
    };
    let both = |title: &str, detail: &str| (translate(title), translate(detail));
    let name = || "OddSnap".to_owned();
    let (title, detail) = match step {
        Step::Unknown | Step::Checking => (name(), version("")),
        Step::UpToDate { .. } => (name(), version("Up to date")),
        Step::CheckFailed { reason, .. } => (name(), format!("{} · {reason}", translate("Update check failed"))),
        Step::Available { .. } => (name(), version("Update available")),
        Step::Opened { worked: true } => both("Release opened", "Use the installer from GitHub Releases to update this build."),
        Step::Opened { worked: false } => {
            both("Open release failed", "Windows did not open the release link. Try checking again or open GitHub Releases manually.")
        }
        Step::Preparing | Step::Leaving => both("Preparing update...", "OddSnap will close, update, and reopen automatically."),
        Step::Downloading { percent: 0 } => both("Downloading update...", "Keep OddSnap open until the download finishes."),
        Step::Downloading { percent } => (
            fill(translate, "Downloading update... {0}%", &percent.to_string()),
            translate("Keep OddSnap open until the download finishes."),
        ),
        Step::Failed { problem, opened } => {
            let is_slow = *problem == Problem::Stalled;
            let detail = match (opened, is_slow) {
                (true, _) => "Opened the latest setup download so you can install it manually.",
                (false, true) => "Automatic update timed out and Windows did not open the fallback download.",
                (false, false) => "Automatic update failed and Windows did not open the fallback download.",
            };
            both(if is_slow { "Update timed out" } else { "Update failed" }, detail)
        }
    };
    let (button, text, can_press) = match step {
        Step::Checking => (Button::Check, "Checking...", false),
        Step::Unknown | Step::UpToDate { .. } | Step::CheckFailed { .. } => (Button::Check, "Check now", true),
        Step::Available { can_update_itself: false } | Step::Opened { .. } => (Button::OpenRelease, "Open release", true),
        Step::Available { .. } | Step::Failed { .. } => (Button::Update, "Update", true),
        Step::Preparing | Step::Leaving => (Button::Update, "Updating...", false),
        Step::Downloading { .. } => (Button::Cancel, "Cancel", true),
    };
    let progress = if let Step::Downloading { percent } = step { Some(percent) } else { None };
    Row { title, detail, progress, button, button_text: translate(text), can_press }
}

/// What is said in the corner at this step, if anything.
pub fn news(step: Step, current: &str, translate: &Translate) -> Option<Message> {
    let failed = |title: &str, text: String, reason: &str| {
        Some(Message { is_error: true, ..message(translate, title, format!("{text}\n{reason}")) })
    };
    match step {
        Step::UpToDate { asked: true } => Some(message(translate, "OddSnap is up to date", current.to_owned())),
        Step::CheckFailed { asked: true, reason } => {
            let text = translate("OddSnap could not check GitHub Releases. Check your connection and try again.");
            failed("Update check failed", text, reason)
        }
        Step::Leaving => Some(message(translate, "Updating OddSnap", translate("OddSnap will close, update, and reopen."))),
        Step::Failed { problem: Problem::Failed(reason), .. } => failed("Update failed", translate(NOT_INSTALLED), reason),
        Step::Failed { problem: Problem::Busy, .. } => failed("Update failed", translate(NOT_INSTALLED), "").map(trimmed),
        Step::Failed { problem: Problem::Stalled, .. } => failed("Update timed out", fill(translate, STALLED, "60"), "").map(trimmed),
        _ => None,
    }
}

fn message(translate: &Translate, title: &str, text: String) -> Message {
    Message { title: translate(title), text, is_error: false }
}

fn trimmed(message: Message) -> Message {
    Message { text: message.text.trim_end().to_owned(), ..message }
}

/// Opened by the Store copy instead of looking for updates.
pub const STORE_UPDATES: &str = "ms-windows-store://downloadsandupdates";
/// Opened by the Store copy instead of removing itself.
pub const LIST_OF_APPS: &str = "ms-settings:appsfeatures";
/// When Windows doesn't let the Store copy start itself.
pub const STARTUP_IS_OFF: &str = "OddSnap is turned off under Startup apps in Windows Settings. Turn it on there.";

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_uploads::english;

    #[test]
    fn the_row_follows_an_update() {
        let row = |step| row(step, "v0.11.4", &english);
        let short = |step| {
            let row = row(step);
            format!("{} | {} | {:?} | {} {}", row.title, row.detail, row.progress, row.button_text, row.can_press)
        };
        assert_eq!(short(Step::Checking), "OddSnap | Version 0.11.4 | None | Checking... false");
        assert_eq!(short(Step::UpToDate { asked: false }), "OddSnap | Version 0.11.4 · Up to date | None | Check now true");
        assert_eq!(short(Step::Available { can_update_itself: true }), "OddSnap | Version 0.11.4 · Update available | None | Update true");
        assert_eq!(row(Step::Available { can_update_itself: false }).button, Button::OpenRelease);
        assert_eq!(
            short(Step::Downloading { percent: 41 }),
            "Downloading update... 41% | Keep OddSnap open until the download finishes. | Some(41) | Cancel true"
        );
        assert_eq!(row(Step::Failed { problem: &Problem::Stalled, opened: false }).title, "Update timed out");
    }

    #[test]
    fn only_what_the_user_asked_for_is_told_in_the_corner() {
        let news = |step| news(step, "v0.11.4", &english);
        assert_eq!(news(Step::UpToDate { asked: false }), None);
        assert_eq!(news(Step::UpToDate { asked: true }).unwrap().text, "v0.11.4");
        assert_eq!(news(Step::CheckFailed { asked: false, reason: "x" }), None);
        assert!(news(Step::CheckFailed { asked: true, reason: "x" }).unwrap().text.ends_with("try again.\nx"));
        assert!(news(Step::Failed { problem: &Problem::Stalled, opened: true }).unwrap().text.contains("for 60 seconds"));
    }

    /// The translations are found by these texts, so each must be in the C# app as it is.
    #[test]
    fn every_text_is_one_of_the_app() {
        use std::sync::{Arc, Mutex};
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        let listen = move |text: &str| {
            kept.lock().unwrap().push(text.to_owned());
            text.to_owned()
        };
        let failed = Problem::Failed("x".into());
        for step in [
            Step::Unknown,
            Step::Checking,
            Step::UpToDate { asked: true },
            Step::CheckFailed { asked: true, reason: "x" },
            Step::Available { can_update_itself: true },
            Step::Available { can_update_itself: false },
            Step::Opened { worked: true },
            Step::Opened { worked: false },
            Step::Preparing,
            Step::Downloading { percent: 0 },
            Step::Downloading { percent: 1 },
            Step::Leaving,
            Step::Failed { problem: &Problem::Stalled, opened: true },
            Step::Failed { problem: &Problem::Stalled, opened: false },
            Step::Failed { problem: &failed, opened: false },
        ] {
            row(step, "1", &listen);
            news(step, "1", &listen);
        }
        uninstalling(&listen);
        update_available("v1", &listen);
        let mut asked = asked.lock().unwrap().clone();
        asked.extend([UNINSTALL.title, UNINSTALL.text, UNINSTALL.yes, UNINSTALL.no, STARTUP_IS_OFF].map(str::to_owned));
        let app = crate::testing::sources_of_the_app();
        for text in asked {
            assert!(app.contains(&format!("\"{text}\"")), "{text}");
        }
    }
}
