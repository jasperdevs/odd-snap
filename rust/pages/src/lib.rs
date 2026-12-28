//! The settings pages, described once, and the settings file behind them. Each system draws `pages()` with its own
//! controls. The words are the English of the C# app, because translations are looked up by them.
//!
//! A row has a title, a description and any number of controls. One without controls only says something. What is
//! busy, like an install, is known only while the app runs: a layer turns those buttons off itself.
//!
//! # Secrets
//! Keys, tokens, passwords and the words to hide are encrypted in the settings file, and `Values` leaves them as they
//! are there. A kept secret is `dpapi:v1:` and then base64. Text without that start was never encrypted, and is
//! the secret itself. The C# app encrypts such text when it saves.
//!
//! - Windows: `CryptProtectData` for the current user, with `ENTROPY` as the extra entropy.
//! - Mac and Linux: AES-256-GCM. The key is the 32 bytes of `secrets.key` next to the settings file, which only the user
//!   can read. The bytes are a nonce of 12, a tag of 16 and then the text, with `ENTROPY` as associated data.

mod app;
mod base64;
mod buttons;
mod clean;
mod content;
mod keys;
mod pictures;
mod search;
mod shortcuts;
mod tags;
#[cfg(test)]
mod tests;
mod tools;
mod uploads;
mod values;
pub mod words;

pub use app::{ask, App, ButtonState, Concern, Saving};
pub use buttons::{PreviewButton, BUTTONS, DRAG_HERE, DROP_HERE, SPOTS};
pub use content::pages;
pub use keys::is_secret;
pub use pictures::{logo, picture_of, Picture};
pub use search::{matching, search, Found, Hit, NO_LANGUAGES, NOTHING_FOUND};
pub use serde_json::Value;
pub use shortcuts::{is_lone_function_key, needs_modifier, AI_REDIRECT, FUNCTION_KEY, NEEDS_MODIFIER, REPLACE};
pub use tags::{name_example, put_tag, without_tag};
pub use tools::{drag_scroll, drop_place, ToolRow, OTHER_SHORTCUTS};
pub use values::{copy_older, ImportError, Secrets, Usual, Values, ENTROPY, MAX_IMPORT_BYTES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Mac,
    Linux,
}

/// What a page depends on and the settings do not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    /// From the Microsoft Store, which does the updates.
    StoreVersion,
    NoFfmpeg,
    HasMicrophone,
    HasAudioOutput,
    HasCamera,
    NewVersion,
    LoadsSpeechModel,
    StickerSetupFailed,
    HasStickerModels,
    HasStickerRuntime,
}

pub struct Here {
    pub system: System,
    pub facts: Vec<Fact>,
}

/// When something is shown, or can be changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    Always,
    On(&'static str),
    Is(&'static str, &'static [i64]),
    System(System),
    Fact(Fact),
    Not(Box<Rule>),
    All(Vec<Rule>),
}

impl Rule {
    pub fn holds(&self, values: &Values, here: &Here) -> bool {
        match self {
            Self::Always => true,
            Self::On(key) => values.is_on(key),
            Self::Is(key, numbers) => values.get(key).as_i64().is_some_and(|n| numbers.contains(&n)),
            Self::System(system) => here.system == *system,
            Self::Fact(fact) => here.facts.contains(fact),
            Self::Not(rule) => !rule.holds(values, here),
            Self::All(rules) => rules.iter().all(|r| r.holds(values, here)),
        }
    }

    pub fn keys(&self) -> Vec<&'static str> {
        match self {
            Self::On(key) | Self::Is(key, _) => vec![key],
            Self::Not(rule) => rule.keys(),
            Self::All(rules) => rules.iter().flat_map(Rule::keys).collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    /// A character of Segoe Fluent Icons. On a Mac and Linux it stands for the picture there that means the same.
    Glyph(char),
    /// Filled outlines on a square of 16, with their colours. `None` is the colour of text.
    Drawing(&'static [(Option<u32>, &'static str)]),
}

/// The row with this is about OddSnap itself, with the logo before it.
pub const VERSION: &str = "version";

/// The button for this has the picture of the sound in it.
pub const PLAY_SOUND: &str = "play-capture-sound";

/// OddSnap without the tile around it, 40 wide and 35 high. White on dark, and #0B2FB8 on light.
pub const LOGO: &str = "M0.3,1.8 L0.0,2.4 L0.2,3.1 L6.8,11.9 L7.1,12.7 L7.0,13.4 L6.3,14.2 L1.1,15.5 L0.9,15.7 L0.6,16.3 L0.6,18.9 L0.9,19.4 L1.3,19.7 L6.0,20.8 L6.7,21.3 L7.1,22.1 L7.0,22.7 L6.8,23.1 L0.1,32.1 L0.1,33.0 L1.8,34.9 L2.3,35.1 L3.1,34.9 L13.1,27.9 L14.0,27.5 L14.7,27.6 L15.4,28.2 L17.9,34.0 L18.5,34.5 L21.3,34.5 L21.8,34.3 L22.2,33.8 L24.4,28.3 L25.0,27.7 L25.7,27.5 L26.6,27.7 L37.1,35.0 L37.6,35.1 L38.0,35.0 L39.7,33.3 L40.0,32.7 L39.8,32.0 L33.2,23.2 L32.9,22.4 L33.0,21.7 L33.7,20.9 L38.8,19.6 L39.1,19.4 L39.4,18.9 L39.4,16.2 L39.1,15.7 L38.7,15.4 L33.9,14.3 L33.2,13.8 L32.9,13.0 L32.9,12.4 L33.1,12.0 L39.9,3.0 L39.9,2.1 L38.1,0.2 L37.6,0.0 L36.9,0.2 L26.8,7.2 L26.0,7.6 L25.3,7.5 L24.5,6.9 L22.1,1.1 L21.5,0.6 L18.7,0.6 L18.1,0.8 L17.7,1.3 L15.5,6.8 L14.9,7.4 L14.3,7.6 L13.4,7.4 L2.9,0.1 L2.3,0.0 L2.0,0.1z M12.0,12.4 L12.4,12.0 L12.9,11.8 L27.1,11.8 L27.5,12.0 L28.1,12.8 L28.1,22.3 L28.0,22.7 L27.6,23.1 L27.1,23.3 L12.8,23.3 L12.4,23.1 L11.9,22.3 L11.9,12.8z";

pub struct Page {
    pub title: &'static str,
    pub icon: Icon,
    pub mac_icon: Option<Icon>,
    /// More words that find this page. Words that mean the same as others are in `search`.
    pub words: &'static [&'static str],
    /// A line above it in the menu.
    pub line_before: bool,
    /// These settings are on this tab of the page. Its first tab is something else.
    pub tab: Option<&'static str>,
    pub groups: Vec<Group>,
}

pub struct Group {
    pub title: &'static str,
    pub description: &'static str,
    /// Small labels next to the title.
    pub badges: &'static [&'static str],
    /// Groups after each other with the same text here are together in a part with this title, closed at first.
    pub fold: Option<&'static str>,
    pub shown: Rule,
    pub rows: Vec<Row>,
}

pub struct Row {
    pub title: &'static str,
    pub description: &'static str,
    /// The first that holds is there instead of the description.
    pub instead: Vec<(Rule, &'static str)>,
    /// The app replaces the description, by this name, when it knows more. For example how far an install is.
    pub live: Option<&'static str>,
    pub icon: Option<Icon>,
    /// Where the title links to.
    pub web: Option<&'static str>,
    pub shown: Rule,
    pub controls: Vec<Control>,
}

pub struct Control {
    pub kind: Kind,
    pub setting: Setting,
    /// For screen readers.
    pub name: &'static str,
    /// More about it, for when the pointer is on it. When empty, the description is enough.
    pub hint: &'static str,
    pub shown: Rule,
    pub enabled: Rule,
}

/// What a control reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    None,
    /// A name in the settings file. A dot goes into an object.
    Key(&'static str),
    /// Half of `AfterCapture`.
    CopyAfterCapture,
    /// The other half.
    PreviewAfterCapture,
    /// GIF has its own number.
    FramesPerSecond,
    /// The id of a tool.
    Shortcut(&'static str),
}

impl Setting {
    /// Shown and changed with `Values::secret` and `set_secret`, also in a control for normal text.
    pub fn is_secret(self) -> bool {
        matches!(self, Self::Key(key) if is_secret(key))
    }

    pub fn keys(self) -> Vec<&'static str> {
        match self {
            Self::None => Vec::new(),
            Self::Key(key) => vec![key],
            Self::CopyAfterCapture | Self::PreviewAfterCapture => vec!["AfterCapture"],
            Self::FramesPerSecond => vec!["RecordingFormat", "GifFps", "RecordingFps"],
            Self::Shortcut(tool) => shortcuts::keys_of(tool).map_or_else(|| vec!["ToolHotkeys"], |keys| keys.into()),
        }
    }
}

pub enum Kind {
    Switch,
    Choice {
        choices: Vec<Choice>,
        /// More choices that only the system knows, after those above.
        more: Option<More>,
        /// The choice that is shown for a value that is not in the list.
        unlisted: Unlisted,
        /// A long list: typing makes it shorter.
        filter: bool,
    },
    Number {
        min: i64,
        max: i64,
    },
    Slider {
        min: i64,
        max: i64,
        step: i64,
        unit: &'static str,
    },
    Text {
        placeholder: &'static str,
        lines: bool,
        /// Always from left to right, like code.
        code: bool,
        /// Buttons that add this text, with their names.
        tags: &'static [(&'static str, &'static str)],
    },
    /// Shown as dots.
    Secret,
    Shortcut,
    /// Shows the folder, and a button with this text to choose another.
    Folder(&'static str),
    Button {
        label: &'static str,
        /// What the app does.
        action: &'static str,
        /// The label at other times, for example while an install runs.
        later: &'static [&'static str],
        danger: bool,
        /// All have to be answered with yes first. With `later`, only its last label asks: that one removes something.
        questions: Vec<Question>,
    },
    /// The whole row opens this page.
    Link(&'static str),
    List(List),
    /// ARGB in one number. No page has one yet.
    Colour,
}

pub struct Choice {
    pub label: String,
    pub value: Value,
    /// A name, like that of a language, which is never translated.
    pub is_name: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    Microphones,
    AudioOutputs,
    Cameras,
    /// The languages that the system can read from a picture.
    ReadingLanguages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlisted {
    Nth(usize),
    /// The first choice whose number here is not more than the value, or else the last.
    From(&'static [i64]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    ToolbarTools,
    MoreTools,
    OtherShortcuts,
    PreviewButtons,
    /// The buttons that are not on a preview.
    UnusedButtons,
}

impl List {
    pub fn keys(self) -> Vec<&'static str> {
        match self {
            Self::ToolbarTools | Self::MoreTools => {
                let own = tools::all().filter_map(|tool| shortcuts::keys_of(tool.id)).flatten();
                own.chain(["ToolbarToolOrderIds", "ToolbarPinnedToolIds", "EnabledTools", "ToolHotkeys"]).collect()
            }
            Self::OtherShortcuts => vec!["ToolHotkeys"],
            Self::PreviewButtons | Self::UnusedButtons => vec!["ToastButtons"],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Question {
    pub title: &'static str,
    pub text: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
}

impl Kind {
    /// The choice to show for what is set. `None` is one of `more`, or nothing at all.
    pub fn chosen(&self, value: &Value) -> Option<usize> {
        let Self::Choice { choices, more, unlisted, .. } = self else { return None };
        let same = |choice: &Choice| match (choice.value.as_f64(), value.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 0.001,
            _ => match (choice.value.as_str(), value.as_str()) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                _ => false,
            },
        };
        choices.iter().position(same).or_else(|| match unlisted {
            _ if more.is_some() => None,
            Unlisted::Nth(n) => Some(*n),
            Unlisted::From(steps) => {
                let value = value.as_i64()?;
                Some(steps.iter().position(|step| value >= *step).unwrap_or(steps.len()))
            }
        })
    }
}
