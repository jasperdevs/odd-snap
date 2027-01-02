//! The window with a text that was read, which can be changed, copied and translated.

use crate::{Control, Event, Field, Item, Part, Press, View};
use oddsnap_extras::{busy_text, source_language, target_language, Engine, Step, LANGUAGES};
use oddsnap_languages::Texts;
use oddsnap_pages::{Value, Values, NO_LANGUAGES};

const FROM: &str = "OcrDefaultTranslateFrom";
const TO: &str = "OcrDefaultTranslateTo";
const MODEL: &str = "TranslationModel";
const ENGINES: [(Engine, i64, &str); 3] =
    [(Engine::Local, 2, "Local model"), (Engine::Argos, 0, "Argos (offline)"), (Engine::Google, 1, "Google Translate")];

/// Its number in the settings.
pub fn engine_setting(engine: Engine) -> i64 {
    ENGINES.iter().find(|(other, ..)| *other == engine).map_or(2, |(_, number, _)| *number)
}

/// What the app has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// And tell how that went.
    Copy { text: String, is_translation: bool },
    /// Title and text of a message, in English.
    Tell(&'static str, &'static str),
    /// Then `progress` with this number. Whatever is still translating has to stop.
    Translate { run: u64, text: String, from: &'static str, to: &'static str, engine: Engine },
    Stop,
    Set(&'static str, Value),
    Close,
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    None,
    Checking,
    /// Since when.
    Translating(Option<f64>),
}

pub struct Reading {
    text: String,
    translated: String,
    from: &'static str,
    /// "auto" is the language of the user.
    to: &'static str,
    engine: Engine,
    /// The language of the user.
    reads: String,
    /// Already translated.
    status: String,
    job: Job,
    run: u64,
    /// There is something to lose now.
    stays: bool,
}

impl Reading {
    /// `reads` is `oddsnap_languages::content_code`.
    pub fn new(text: String, values: &Values, reads: &str) -> Self {
        let to = values.text(TO);
        Self {
            text,
            translated: String::new(),
            from: source_language(values.text(FROM)),
            to: if source_language(to) == "auto" { "auto" } else { target_language(to, reads) },
            engine: Engine::from_setting(values.int(MODEL)),
            reads: reads.to_owned(),
            status: String::new(),
            job: Job::None,
            run: 0,
            stays: false,
        }
    }

    /// The setting could not be saved, so the choice goes back to what is in `values`.
    pub fn not_saved(&mut self, key: &str, values: &Values, texts: &Texts) {
        let old = Self::new(String::new(), values, &self.reads);
        (self.from, self.to, self.engine) = (old.from, old.to, old.engine);
        let name = texts.translate(match key {
            FROM => "Source language",
            TO => "Target language",
            _ => "Translation model",
        });
        self.status = texts.format("{0} failed. Previous option restored.", &[(&*name).into()]);
    }

    /// `now` is in seconds and only goes up.
    pub fn view(&self, texts: &Texts, now: f64) -> View {
        let say = |text: &str| texts.translate(text).into_owned();
        let is_idle = !matches!(self.job, Job::Translating(_));
        let languages = |auto: &str| LANGUAGES.iter().map(|(code, name)| say(if *code == "auto" { auto } else { name })).collect();
        let languages = |auto, chosen| Control::Languages {
            items: languages(auto),
            codes: LANGUAGES.iter().map(|(code, _)| *code).collect(),
            none: say(NO_LANGUAGES),
            chosen,
        };
        let list = |id, name, control| Item { id, name: say(name), control, is_enabled: is_idle };
        let place = |code: &str| LANGUAGES.iter().position(|(known, _)| *known == code).unwrap_or(0);
        let engine = ENGINES.iter().position(|(engine, ..)| *engine == self.engine).unwrap_or(0);
        let translate = if self.job == Job::None { "Translate" } else { "Cancel" };
        let status = match self.job {
            Job::None => self.status.clone(),
            Job::Checking => say("Checking translation setup..."),
            Job::Translating(since) => {
                let seconds = since.map_or(0, |since| (now - since).max(0.0) as u64);
                format!("{} ({seconds}s)", texts.translate(busy_text(self.engine, seconds)))
            }
        };
        View {
            title: say("Text capture"),
            width: 520,
            height: Some(440),
            smallest: Some((420, 400)),
            stays_on_top: true,
            body: vec![
                Part::Field(Field { id: "text", name: say("Recognized text"), text: self.text.clone(), grows: true, least: 80, ..Field::default() }),
                Part::Line(vec![
                    list("from", "Translate from", languages("Auto-detect", place(self.from))),
                    list("to", "Translate to", languages("Interface language", place(self.to))),
                    list("engine", "Translation model", Control::Choice { items: ENGINES.iter().map(|(_, _, name)| say(name)).collect(), chosen: engine }),
                    Item { id: "translate", name: String::new(), control: Control::Button { label: say(translate), is_main: true }, is_enabled: true },
                ]),
                Part::Field(Field {
                    id: "translated",
                    name: say("Translated text"),
                    text: self.translated.clone(),
                    is_read_only: true,
                    least: 72,
                    most: 200,
                    status,
                    is_busy: !is_idle,
                    ..Field::default()
                }),
            ],
            // C# counts the two parts of an emoji too.
            note: texts.format("{0} characters", &[self.text.encode_utf16().count().to_string().as_str().into()]),
            buttons: vec![
                Press { id: "copy-translation", label: say("Copy result"), is_hidden: self.translated.is_empty(), ..Press::default() },
                Press { id: "copy", label: say("Copy text"), is_main: true, ..Press::default() },
            ],
            ..View::default()
        }
    }

    pub fn event(&mut self, id: &str, event: Event, texts: &Texts) -> Vec<Wish> {
        match (id, event) {
            ("text", Event::Typed(text)) if text != self.text => {
                self.text = text;
                self.stays = true;
                self.forget()
            }
            ("from", Event::Chosen(index)) => {
                let Some((code, _)) = LANGUAGES.get(index).filter(|(code, _)| *code != self.from) else { return Vec::new() };
                self.from = code;
                self.changed(FROM, (*code).into())
            }
            ("to", Event::Chosen(index)) => {
                let Some((code, _)) = LANGUAGES.get(index).filter(|(code, _)| *code != self.to) else { return Vec::new() };
                self.to = code;
                self.changed(TO, (*code).into())
            }
            ("engine", Event::Chosen(index)) => {
                let Some((engine, number, _)) = ENGINES.get(index).filter(|(engine, ..)| *engine != self.engine) else { return Vec::new() };
                self.engine = *engine;
                self.changed(MODEL, (*number).into())
            }
            ("translate", Event::Pressed) if self.job != Job::None => {
                let wishes = self.forget();
                self.status = texts.translate("Translation canceled.").into_owned();
                wishes
            }
            ("translate", Event::Pressed) => {
                self.forget();
                if self.text.trim().is_empty() {
                    self.status = texts.translate("No text to translate.").into_owned();
                    return Vec::new();
                }
                (self.job, self.stays) = (Job::Checking, true);
                let to = target_language(self.to, &self.reads);
                vec![Wish::Translate { run: self.run, text: self.text.clone(), from: self.from, to, engine: self.engine }]
            }
            ("copy", Event::Pressed) if self.text.trim().is_empty() => vec![Wish::Tell("Nothing to copy", "OCR text is empty.")],
            ("copy", Event::Pressed) => vec![Wish::Copy { text: self.text.clone(), is_translation: false }],
            ("copy-translation", Event::Pressed) => vec![Wish::Copy { text: self.translated.clone(), is_translation: true }],
            (_, Event::Closing) => vec![Wish::Stop, Wish::Close],
            // A click elsewhere puts it away, as long as nothing was done with it.
            (_, Event::Left) if !self.stays => vec![Wish::Close],
            _ => Vec::new(),
        }
    }

    fn changed(&mut self, key: &'static str, value: Value) -> Vec<Wish> {
        let mut wishes = self.forget();
        wishes.push(Wish::Set(key, value));
        wishes
    }

    /// The translation is not one of this text any more.
    fn forget(&mut self) -> Vec<Wish> {
        let was_busy = self.job != Job::None;
        (self.job, self.run) = (Job::None, self.run + 1);
        self.translated.clear();
        self.status.clear();
        if was_busy { vec![Wish::Stop] } else { Vec::new() }
    }

    /// What is told about one that was stopped is left out.
    pub fn progress(&mut self, run: u64, step: Step, now: f64) {
        if run != self.run || self.job == Job::None {
            return;
        }
        match step {
            Step::Checking => self.job = Job::Checking,
            Step::Translating => self.job = Job::Translating(Some(now)),
            Step::Done(text) => (self.job, self.translated) = (Job::None, text),
            Step::Failed(why) => (self.job, self.status) = (Job::None, why),
            Step::Stopped => self.job = Job::None,
        }
    }

    pub fn changes_in(&self) -> Option<f64> {
        matches!(self.job, Job::Translating(_)).then_some(0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::tests::values;

    fn made(text: &str) -> (Reading, Texts) {
        (Reading::new(text.to_owned(), &values("{}"), "de"), Texts::new("en", "en"))
    }

    fn status(reading: &Reading, texts: &Texts, now: f64) -> (String, String, bool) {
        let view = reading.view(texts, now);
        let Part::Field(field) = &view.body[2] else { panic!() };
        (field.text.clone(), field.status.clone(), view.buttons[0].is_hidden)
    }

    #[test]
    fn a_choice_goes_back_when_it_is_not_saved() {
        let (mut reading, texts) = made("Hello");
        let place = LANGUAGES.iter().position(|(code, _)| *code == "fr").unwrap();
        let wishes = reading.event("to", Event::Chosen(place), &texts);
        assert_eq!((wishes, reading.to), (vec![Wish::Set(TO, "fr".into())], "fr"));
        reading.not_saved(TO, &values("{}"), &texts);
        assert_eq!((reading.to, &*reading.status), ("auto", "Target language failed. Previous option restored."));
    }

    #[test]
    fn a_text_is_translated() {
        let (mut reading, texts) = made("Hello");
        assert_eq!(reading.view(&texts, 0.0).note, "5 characters");
        let wishes = reading.event("translate", Event::Pressed, &texts);
        assert_eq!(wishes, [Wish::Translate { run: 1, text: "Hello".into(), from: "auto", to: "de", engine: Engine::Local }]);
        assert_eq!(status(&reading, &texts, 0.0).1, "Checking translation setup...");
        reading.progress(1, Step::Translating, 10.0);
        assert_eq!((status(&reading, &texts, 12.5).1.as_str(), reading.changes_in()), ("Detecting language... (2s)", Some(0.5)));
        reading.progress(1, Step::Done("Hallo".into()), 13.0);
        assert_eq!(status(&reading, &texts, 13.0), ("Hallo".into(), String::new(), false));
        assert_eq!(reading.event("copy-translation", Event::Pressed, &texts), [Wish::Copy { text: "Hallo".into(), is_translation: true }]);
        // Another text has another translation.
        assert_eq!(reading.event("text", Event::Typed("Bye".into()), &texts), []);
        assert_eq!(status(&reading, &texts, 14.0), (String::new(), String::new(), true));
    }

    #[test]
    fn one_that_was_stopped_says_nothing_later() {
        let (mut reading, texts) = made("Hello");
        reading.event("translate", Event::Pressed, &texts);
        assert_eq!(reading.event("translate", Event::Pressed, &texts), [Wish::Stop]);
        reading.progress(1, Step::Done("Hallo".into()), 1.0);
        assert_eq!(status(&reading, &texts, 1.0), (String::new(), "Translation canceled.".into(), true));
    }

    #[test]
    fn it_goes_away_only_while_nothing_was_done() {
        let (mut reading, texts) = made("Hello");
        assert_eq!(reading.event("", Event::Left, &texts), [Wish::Close]);
        // The field tells its text when it is made.
        reading.event("text", Event::Typed("Hello".into()), &texts);
        assert_eq!(reading.event("", Event::Left, &texts), [Wish::Close]);
        reading.event("text", Event::Typed("Hello!".into()), &texts);
        assert_eq!(reading.event("", Event::Left, &texts), []);
        assert_eq!(reading.event("engine", Event::Chosen(2), &texts), [Wish::Set("TranslationModel", 1.into())]);
        assert_eq!(reading.event("to", Event::Chosen(6), &texts), [Wish::Set("OcrDefaultTranslateTo", "cs".into())]);
        assert_eq!(reading.event("", Event::Closing, &texts), [Wish::Stop, Wish::Close]);
    }

    #[test]
    fn empty_text_has_nothing_to_give() {
        let (mut reading, texts) = made(" ");
        assert_eq!(reading.event("translate", Event::Pressed, &texts), []);
        assert_eq!(status(&reading, &texts, 0.0).1, "No text to translate.");
        assert!(matches!(reading.event("copy", Event::Pressed, &texts)[..], [Wish::Tell("Nothing to copy", _)]));
    }
}
