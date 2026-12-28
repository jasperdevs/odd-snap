//! The first start, in four pages, and "How it works" on its own.

use crate::demo::{step_at, STEPS};
use crate::{Control, Event, Part, Press, View};
use oddsnap_core::key_names::{self, HERE};
use oddsnap_core::tools;
use oddsnap_languages::Texts;
use oddsnap_pages::{Value, Values};

/// Those that most people want.
const SHORTCUTS: [(&str, &str); 6] = [
    ("rect", "Screenshot"),
    ("center", "Center capture"),
    ("ocr", "Text capture"),
    ("picker", "Color picker"),
    ("sticker", "Sticker"),
    ("_record", "Record"),
];
const SWITCHES: [(&str, &str); 4] = [
    ("ShowCrosshairGuides", "Show crosshair guides"),
    ("ShowCaptureMagnifier", "Show pixel magnifier near cursor"),
    ("MuteSounds", "Mute sounds"),
    ("SaveToFile", "Save screenshots to file"),
];
const SIZES: [(i64, &str); 6] = [(0, "Original"), (2160, "2160p"), (1440, "1440p"), (1080, "1080p"), (720, "720p"), (480, "480p")];
const PAGES: usize = 4;
const HOW: usize = 1;

/// What the app has to do. All but the last leave it open.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Set(&'static str, Value),
    /// After the questions that new shortcuts need.
    Shortcut(&'static str, u32, u32),
    /// Ask for the folder where captures are saved.
    ChooseFolder,
    /// Setup is done, however it was left. True when the settings have to open.
    Finish(bool),
}

#[derive(Default)]
pub struct Setup {
    page: usize,
    /// The seconds at which the demo started, or where it was moved to.
    demo_start: f64,
}

fn keys(values: &Values, tool: &str) -> Option<String> {
    let (modifiers, key) = values.shortcut(tool);
    key_names::shortcut(modifiers, key, HERE)
}

fn steps(texts: &Texts, marked: usize) -> Vec<Part> {
    let mut parts = vec![Part::Picture(texts.translate("How it works").into_owned())];
    parts.extend(STEPS.iter().enumerate().map(|(i, (id, title, text))| Part::Step {
        id,
        number: i + 1,
        title: texts.translate(title).into_owned(),
        text: texts.translate(text).into_owned(),
        is_marked: i == marked,
    }));
    parts
}

/// The step that was pressed, of the demo.
pub fn pressed_step(id: &str) -> Option<usize> {
    STEPS.iter().position(|(step, ..)| *step == id)
}

/// The demo on its own, from the settings. `time` is the one of the demo.
pub fn how_it_works(texts: &Texts, time: f64) -> View {
    View {
        title: texts.translate("How it works").into_owned(),
        width: 480,
        body: steps(texts, step_at(time)),
        buttons: vec![Press { id: "done", label: texts.translate("Done").into_owned(), is_main: true, ..Press::default() }],
        ..View::default()
    }
}

impl Setup {
    /// `moves` is false when nothing should move on this computer. The seconds are since the window was shown.
    pub fn view(&self, values: &Values, texts: &Texts, seconds: f64, moves: bool) -> View {
        let say = |text: &str| texts.translate(text).into_owned();
        let row = |id, icon, title, help, control| Part::Row { id, icon, title: say(title), help, control };
        let choice = |items: &[&str], chosen| Control::Choice { items: items.iter().map(|item| say(item)).collect(), chosen };
        let button = |label| Control::Button { label: say(label), is_main: false };
        let body = match self.page {
            0 => {
                let mut parts = vec![Part::Logo, Part::Heading(say("Welcome to OddSnap")), Part::Quiet(say("Set up your capture hotkeys"))];
                parts.extend(SHORTCUTS.iter().map(|(id, title)| {
                    let keys = keys(values, id).unwrap_or_else(|| say("Add shortcut"));
                    row(id, Some(tools::icon_of(id)), title, String::new(), Control::Shortcut(keys))
                }));
                parts.push(Part::Small(say("Click a box and press your preferred shortcut")));
                parts
            }
            HOW => {
                let mut parts = vec![Part::Heading(say("How it works")), Part::Quiet(say("Draw first, then capture"))];
                parts.extend(steps(texts, step_at(self.demo_time(seconds, moves))));
                parts
            }
            2 => {
                let mut parts = vec![Part::Heading(say("Capture")), Part::Quiet(say("Screenshots and saving"))];
                parts.extend(SWITCHES.iter().map(|(id, title)| row(id, None, title, String::new(), Control::Switch(values.is_on(id)))));
                let format = values.int("CaptureImageFormat").clamp(0, 3) as usize;
                parts.push(row("CaptureImageFormat", None, "Image format", String::new(), choice(&["PNG", "JPG", "BMP", "WebP"], format)));
                let size = SIZES.iter().position(|(size, _)| *size == values.int("CaptureMaxLongEdge")).unwrap_or(0);
                parts.push(row("CaptureMaxLongEdge", None, "Max image size", String::new(), choice(&SIZES.map(|(_, name)| name), size)));
                parts.push(row("folder", None, "Save directory", values.text("SaveDirectory").to_owned(), button("Browse")));
                parts
            }
            _ => vec![Part::Middle(vec![
                Part::Heading(say("You're all set!")),
                Part::Quiet(format!(
                    "{}\n{}",
                    say("OddSnap is running in your system tray."),
                    say("Use your hotkeys or right-click the tray icon to get started.")
                )),
                Part::Quiet(say("More options live in Settings.")),
                row("settings", None, "", String::new(), button("Open Settings")),
            ])],
        };
        let is_last = self.page == PAGES - 1;
        let press = |id, label, is_hidden| Press { id, label: say(label), is_main: id == "next", is_hidden, ..Press::default() };
        View {
            title: "OddSnap".to_owned(),
            width: 520,
            height: Some(672),
            moves_anywhere: true,
            stays_on_top: true,
            page: self.page,
            body,
            dots: Some((self.page, PAGES)),
            buttons: vec![
                press("skip", "Skip setup", is_last),
                press("back", "Back", self.page == 0),
                press("next", if is_last { "Get started" } else { "Next" }, false),
            ],
            ..View::default()
        }
    }

    pub fn event(&mut self, id: &str, event: Event, seconds: f64) -> Option<Wish> {
        if let Some(step) = pressed_step(id) {
            self.demo_start = seconds - crate::LOOP_STARTS[step];
            return None;
        }
        match (id, event) {
            ("next", Event::Pressed) if self.page + 1 < PAGES => self.go_to(self.page + 1, seconds),
            ("back", Event::Pressed) => self.go_to(self.page.saturating_sub(1), seconds),
            ("next" | "skip", Event::Pressed) | (_, Event::Closing) => Some(Wish::Finish(false)),
            ("settings", Event::Pressed) => Some(Wish::Finish(true)),
            ("folder", Event::Pressed) => Some(Wish::ChooseFolder),
            ("CaptureImageFormat", Event::Chosen(index)) => Some(Wish::Set("CaptureImageFormat", index.into())),
            ("CaptureMaxLongEdge", Event::Chosen(index)) => Some(Wish::Set("CaptureMaxLongEdge", SIZES.get(index)?.0.into())),
            (_, Event::Switched(on)) => Some(Wish::Set(SWITCHES.iter().find(|(key, _)| *key == id)?.0, on.into())),
            (_, Event::Keys(modifiers, key)) => Some(Wish::Shortcut(SHORTCUTS.iter().find(|(tool, _)| *tool == id)?.0, modifiers, key)),
            _ => None,
        }
    }

    fn go_to(&mut self, page: usize, seconds: f64) -> Option<Wish> {
        (self.page, self.demo_start) = (page, seconds);
        None
    }

    /// Where the demo is.
    pub fn demo_time(&self, seconds: f64, moves: bool) -> f64 {
        crate::demo::time(seconds - self.demo_start, moves)
    }

    pub fn shows_demo(&self) -> bool {
        self.page == HOW
    }
}

/// What Windows says after a start: how to begin.
pub fn ready_text(values: &Values, texts: &Texts) -> String {
    match (keys(values, "rect"), keys(values, "picker")) {
        (Some(capture), Some(color)) => texts.format("{0} to capture, {1} for colors", &[capture.as_str().into(), color.as_str().into()]),
        (Some(capture), None) => texts.format("{0} to capture. Right-click the tray icon for more tools.", &[capture.as_str().into()]),
        (None, Some(color)) => texts.format("{0} for colors. Left-click the tray icon to capture.", &[color.as_str().into()]),
        (None, None) => texts.translate("Left-click the tray icon to capture; right-click it for tools.").into_owned(),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use oddsnap_pages::Usual;

    pub fn values(json: &str) -> Values {
        Values::from_json(json, Usual { folder: "C:\\Captures".into(), portable: false }).unwrap()
    }

    #[test]
    fn setup_goes_through_its_pages() {
        let (mut setup, values, texts) = (Setup::default(), values("{}"), Texts::new("en", "en"));
        let hidden = |setup: &Setup| setup.view(&values, &texts, 0.0, true).buttons.iter().map(|b| b.is_hidden).collect::<Vec<_>>();
        assert_eq!(hidden(&setup), [false, true, false]);
        let shortcuts = setup.view(&values, &texts, 0.0, true).body.iter().filter(|p| matches!(p, Part::Row { .. })).count();
        assert_eq!(shortcuts, 6);
        assert_eq!(setup.event("ocr", Event::Keys(5, 0x54), 0.0), Some(Wish::Shortcut("ocr", 5, 0x54)));
        assert_eq!(setup.event("next", Event::Pressed, 3.0), None);
        assert!(setup.shows_demo());
        // It starts from its beginning, and a click goes to a step.
        assert_eq!(setup.demo_time(3.0, true), 0.0);
        setup.event("draw", Event::Pressed, 5.0);
        assert!((setup.demo_time(5.5, true) - (crate::LOOP_STARTS[1] + 0.5)).abs() < 1e-9);
        setup.event("next", Event::Pressed, 6.0);
        assert_eq!(setup.event("CaptureMaxLongEdge", Event::Chosen(3), 6.0), Some(Wish::Set("CaptureMaxLongEdge", 1080.into())));
        assert_eq!(setup.event("MuteSounds", Event::Switched(true), 6.0), Some(Wish::Set("MuteSounds", true.into())));
        setup.event("next", Event::Pressed, 7.0);
        assert_eq!(hidden(&setup), [true, false, false]);
        assert_eq!(setup.event("settings", Event::Pressed, 7.0), Some(Wish::Finish(true)));
        assert_eq!(setup.event("", Event::Closing, 7.0), Some(Wish::Finish(false)));
    }

    #[test]
    fn the_first_message_says_how_to_begin() {
        let texts = Texts::new("en", "en");
        assert!(ready_text(&values("{}"), &texts).contains(" to capture"));
        let none = values(r#"{"HotkeyKey": 0, "HotkeyModifiers": 0, "PickerHotkeyKey": 0, "PickerHotkeyModifiers": 0}"#);
        assert!(ready_text(&none, &texts).starts_with("Left-click"));
    }

    /// Every text has to be a key of the languages, or it stays English.
    #[test]
    fn all_texts_are_known() {
        let known: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string("../../src/OddSnap/Localization/de.json").unwrap()).unwrap();
        for text in ["Add shortcut", "How it works", "Done", "Text capture", "Copy result", "Copy text", "{0} characters", "Interface language"]
            .into_iter()
            .chain(SHORTCUTS.iter().chain(&SWITCHES).map(|(_, text)| *text))
            .chain(STEPS.iter().flat_map(|(_, title, text)| [*title, *text]))
        {
            assert!(known.get(text).is_some(), "{text}");
        }
    }
}
