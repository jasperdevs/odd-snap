//! What the window with the settings asks of the app, on every system.

use crate::{needs_modifier, tools, Choice, Here, More, Row, Secrets, Setting, Values, FUNCTION_KEY, NEEDS_MODIFIER};
use crate::{is_lone_function_key, REPLACE};
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::tools::Kind;
use oddsnap_languages::{Texts, AUTO};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    Done,
    /// The app told the user why.
    Failed,
    /// The app asks for something first, and saves on its own after that.
    Asks,
}

/// Everything is asked again after a change and when the app says that something is different, so the window keeps nothing.
pub trait App {
    /// In the language that is set now.
    fn texts(&self) -> Rc<Texts>;
    fn here(&self) -> Here;
    fn secrets(&self) -> &dyn Secrets;
    /// After every change. Unless it is done, the change is taken back.
    fn save(&self, values: &mut Values) -> Saving;
    fn more(&self, more: More) -> Vec<Choice>;
    /// `more` answers at once. Until then no page is made ahead.
    fn is_ready(&self) -> bool {
        true
    }
    /// The text for `Row::live`, already translated. `None` leaves the description.
    fn live(&self, name: &str) -> Option<String>;
    fn button(&self, action: &str) -> ButtonState;
    /// Every question was answered with yes.
    fn act(&self, action: &str);
    fn open_web(&self, address: &str);
    /// This page is shown now, or none when the window goes away.
    fn opened(&self, _page: Option<&'static str>) {}
    /// The small picture of the sound for captures: how high each bar is, and how much of it was heard, from 0 to 1.
    /// True while it moves.
    fn wave(&self) -> Option<(Vec<(f64, f64)>, bool)> {
        None
    }
    /// In English, both are translated by the app.
    fn tell(&self, title: &str, text: &str);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonState {
    /// 0 is `label`, 1 the first of `later`.
    pub label: usize,
    pub enabled: bool,
    /// What {0} in its questions is.
    pub about: String,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self { label: 0, enabled: true, about: String::new() }
    }
}

impl Row {
    /// In English.
    pub fn says(&self, values: &Values, here: &Here) -> &'static str {
        self.instead.iter().find(|(rule, _)| rule.holds(values, here)).map_or(self.description, |(_, text)| text)
    }
}

/// What to do with a new shortcut before it is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Concern {
    /// It cannot be used: tell why.
    NeedsModifier,
    LoneFunctionKey,
    /// The id of what has it. It loses it after a yes.
    UsedBy(&'static str, &'static str),
}

impl Values {
    pub fn concerns(&self, tool: &str, modifiers: u32, key: u32) -> Vec<Concern> {
        let anywhere = tools::find(tool).is_none_or(|t| t.kind != Kind::Drawing);
        if anywhere && needs_modifier(modifiers, key) {
            return vec![Concern::NeedsModifier];
        }
        let lone = (anywhere && is_lone_function_key(modifiers, key)).then_some(Concern::LoneFunctionKey);
        lone.into_iter().chain(self.shortcut_owner(tool, modifiers, key).map(|(id, label)| Concern::UsedBy(id, label))).collect()
    }

    /// The setting that is wanted next, after this one was changed.
    pub fn next_after(&self, setting: Setting) -> Option<Setting> {
        const WORDS: &str = "PrivateInfoKeywords";
        let needs_words = setting == Setting::Key("HidePrivateInfo") && self.is_on("HidePrivateInfo") && !self.has_secret(WORDS);
        needs_words.then_some(Setting::Key(WORDS))
    }

    /// English on an English system is the same as following the system. False when nothing is different.
    pub fn follow_language(&mut self, system: &str) -> bool {
        const LANGUAGE: &str = "InterfaceLanguage";
        let is_same = self.text(LANGUAGE).eq_ignore_ascii_case("en") && oddsnap_languages::resolve(AUTO, system).code == "en";
        is_same && self.set(LANGUAGE, AUTO.into())
    }

    /// Does what needs nothing from the app. False for all else.
    pub fn act(&mut self, action: &str) -> bool {
        match action {
            "reset-toolbar" => self.reset_toolbar(),
            "reset-preview-buttons" => self.reset_buttons(),
            _ => return false,
        }
        true
    }
}

/// A question in the language of the app: title, text, yes and no. `with` is for {0}, {1}...
pub fn ask(question: &crate::Question, texts: &Texts, with: &[&str]) -> [String; 4] {
    let with: Vec<_> = with.iter().map(|text| (*text).into()).collect();
    [question.title, question.text, question.yes, question.no].map(|text| texts.format(text, &with))
}

impl Concern {
    /// `Err` is something to tell instead.
    pub fn question(self, modifiers: u32, key: u32, texts: &Texts) -> Result<[String; 4], (&'static str, &'static str)> {
        let name = key_names::shortcut(modifiers, key, HERE).unwrap_or_default();
        match self {
            Self::NeedsModifier => Err(NEEDS_MODIFIER),
            Self::LoneFunctionKey => Ok(ask(&FUNCTION_KEY, texts, &[&name])),
            Self::UsedBy(_, label) => Ok(ask(&REPLACE, texts, &[&name, &texts.translate(label)])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::tests::from;
    use crate::{Fact, Rule, System, AI_REDIRECT};

    #[test]
    fn a_new_shortcut_is_checked_first() {
        let values = from("{}");
        assert_eq!(values.concerns("rect", 0, 0x41), [Concern::NeedsModifier]);
        assert_eq!(values.concerns("rect", 0, 0x70), [Concern::LoneFunctionKey]);
        assert_eq!(values.concerns("rect", 5, 'T' as u32).len(), 1);
        assert_eq!(values.concerns("arrow", 0, 0x46), []);
        assert_eq!(values.concerns("arrow", 0, 0x31), [Concern::UsedBy("select", "Select")]);
        assert_eq!(values.concerns(AI_REDIRECT, 5, 'Q' as u32), []);
        let texts = Texts::new("en", "en");
        let [_, text, ..] = Concern::UsedBy("select", "Select").question(5, 'S' as u32, &texts).unwrap();
        let keys = if cfg!(target_os = "macos") { "⌥⇧S" } else { "Alt+Shift+S" };
        assert!(text.starts_with(&format!("{keys} is already used by \"Select\".")), "{text}");
    }

    #[test]
    fn words_to_hide_are_asked_for() {
        let hides = Setting::Key("HidePrivateInfo");
        assert_eq!(from("{}").next_after(hides), None);
        assert_eq!(from(r#"{"HidePrivateInfo":true}"#).next_after(hides), Some(Setting::Key("PrivateInfoKeywords")));
        assert_eq!(from(r#"{"HidePrivateInfo":true,"PrivateInfoKeywords":"x"}"#).next_after(hides), None);
        assert_eq!(from(r#"{"HidePrivateInfo":true}"#).next_after(Setting::Key("ShowCursor")), None);
    }

    #[test]
    fn english_on_an_english_system_follows_it() {
        let mut values = from(r#"{"InterfaceLanguage":"en"}"#);
        assert!(!values.follow_language("de-DE") && values.text("InterfaceLanguage") == "en");
        assert!(values.follow_language("en-GB") && values.text("InterfaceLanguage") == AUTO);
        assert!(!values.follow_language("en-GB"));
    }

    #[test]
    fn a_row_says_what_is_missing() {
        let rows = || crate::pages().iter().flat_map(|p| &p.groups).flat_map(|g| &g.rows);
        let row = rows().find(|r| r.instead.iter().any(|(_, text)| *text == "No microphone found")).unwrap();
        let here = |facts| Here { system: System::Windows, facts };
        assert_eq!(row.says(&from("{}"), &here(vec![])), "No microphone found");
        assert_eq!(row.says(&from("{}"), &here(vec![Fact::HasMicrophone])), row.description);
        assert!(matches!(row.instead[0].0, Rule::Not(_)));
    }

    #[test]
    fn resets_without_the_app() {
        let mut values = from("{}");
        values.pin_tool("rect", false);
        assert!(values.act("reset-toolbar") && values.toolbar().0.contains(&"rect"));
        assert!(!values.act("uninstall"));
    }
}
