//! "Make smaller": asks how large a capture may be.

use crate::{Event, Part, Press, View};
use oddsnap_languages::Texts;
use oddsnap_recording::export::{first_limit, LIMITS};

const PRESETS: [&str; 7] = ["preset-0", "preset-1", "preset-2", "preset-3", "preset-4", "preset-5", "preset-6"];

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// A copy that is not larger than so many bytes. Then `progress` and `failed`.
    Save(u64),
    /// Whatever is still being saved has to stop.
    Close,
}

pub struct Smaller {
    size: u64,
    is_recording: bool,
    /// What the user's system has between whole numbers and the rest.
    decimal: char,
    limit: String,
    is_saving: bool,
    /// Already translated. Instead of what will happen.
    status: Option<String>,
}

/// As people read it. A megabyte is a million bytes, like upload limits count.
pub fn size_text(bytes: u64, decimal: char) -> String {
    if bytes < 1_000_000 {
        return format!("{} KB", (bytes / 1000).max(1));
    }
    format!("{} MB", number(bytes as f64 / 1_000_000.0, 1, decimal))
}

/// Without zeros at the end.
fn number(value: f64, digits: usize, decimal: char) -> String {
    let text = format!("{value:.digits$}");
    text.trim_end_matches('0').trim_end_matches('.').replace('.', &decimal.to_string())
}

impl Smaller {
    pub fn new(size: u64, is_recording: bool, decimal: char) -> Self {
        Self { size, is_recording, decimal, limit: number(first_limit(size), 2, decimal), is_saving: false, status: None }
    }

    fn bytes(&self) -> Option<u64> {
        let megabytes: f64 = self.limit.trim().replace(self.decimal, ".").parse().ok()?;
        (megabytes >= 0.01 && megabytes * 1_000_000.0 < self.size as f64).then_some((megabytes * 1_000_000.0) as u64)
    }

    pub fn view(&self, texts: &Texts) -> View {
        let say = |text: &str| texts.translate(text).into_owned();
        let presets = LIMITS.iter().zip(PRESETS).filter(|(limit, _)| *limit * 1_000_000 < self.size);
        let what = if self.is_recording {
            "It gets a lower quality first, then fewer pixels if that is not enough."
        } else {
            "It becomes a JPEG if needed, with fewer pixels if that is not enough."
        };
        View {
            title: say("Make smaller"),
            width: 440,
            body: vec![
                Part::Text(texts.format("It is {0} now. Make it fit into:", &[size_text(self.size, self.decimal).as_str().into()])),
                Part::Presets(presets.map(|(limit, id)| Press { id, label: format!("{limit} MB"), is_off: self.is_saving, ..Press::default() }).collect()),
                Part::Short { id: "limit", name: say("Megabytes"), text: self.limit.clone(), after: "MB".into(), most: 6, is_enabled: !self.is_saving },
                Part::Small(self.status.clone().unwrap_or_else(|| say(what))),
            ],
            buttons: vec![
                Press { id: "cancel", label: say("Cancel"), ..Press::default() },
                Press { id: "save", label: say("Save as new"), is_main: true, is_off: self.is_saving || self.bytes().is_none(), ..Press::default() },
            ],
            ..View::default()
        }
    }

    pub fn event(&mut self, id: &str, event: Event, texts: &Texts) -> Option<Wish> {
        match (id, event) {
            ("cancel", Event::Pressed) | (_, Event::Closing) => return Some(Wish::Close),
            _ if self.is_saving => {}
            ("limit", Event::Typed(text)) => (self.limit, self.status) = (text, None),
            ("save", Event::Pressed) => {
                let bytes = self.bytes()?;
                (self.is_saving, self.status) = (true, Some(texts.translate("Saving...").into_owned()));
                return Some(Wish::Save(bytes));
            }
            (id, Event::Pressed) => {
                let limit = LIMITS.get(PRESETS.iter().position(|preset| *preset == id)?)?;
                (self.limit, self.status) = (limit.to_string(), None);
            }
            _ => {}
        }
        None
    }

    /// From 0 to 1.
    pub fn progress(&mut self, done: f64, texts: &Texts) {
        self.status = Some(texts.format("Saving, {0}%", &[oddsnap_recording::percent(done).to_string().as_str().into()]));
    }

    /// It can be tried again. `why` is in the language of the user.
    pub fn failed(&mut self, why: String) {
        (self.is_saving, self.status) = (false, Some(why));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_chosen_or_typed() {
        let texts = Texts::new("en", "en");
        let mut smaller = Smaller::new(30_500_000, false, ',');
        let is_off = |smaller: &Smaller| smaller.view(&texts).buttons[1].is_off;
        let view = smaller.view(&texts);
        assert_eq!(view.body[0], Part::Text("It is 30,5 MB now. Make it fit into:".into()));
        assert!(matches!(&view.body[1], Part::Presets(all) if all.len() == 4));
        assert!(matches!(&view.body[2], Part::Short { text, .. } if text == "10"));
        for (text, off) in [("31", true), ("0", true), ("x", true), ("", true), ("2,5", false)] {
            assert_eq!(smaller.event("limit", Event::Typed(text.into()), &texts), None);
            assert_eq!(is_off(&smaller), off, "{text}");
        }
        assert_eq!(smaller.event("save", Event::Pressed, &texts), Some(Wish::Save(2_500_000)));
        assert!(is_off(&smaller));
        smaller.progress(0.5, &texts);
        assert!(matches!(&smaller.view(&texts).body[3], Part::Small(text) if text == "Saving, 50%"));
        smaller.failed("No".into());
        assert_eq!(smaller.event("preset-3", Event::Pressed, &texts), None);
        assert_eq!(smaller.event("save", Event::Pressed, &texts), Some(Wish::Save(25_000_000)));
        assert_eq!(smaller.event("", Event::Closing, &texts), Some(Wish::Close));
    }

    #[test]
    fn sizes_are_read_easily() {
        assert_eq!([400, 999_999, 1_000_000, 1_250_000].map(|size| size_text(size, '.')), ["1 KB", "999 KB", "1 MB", "1.2 MB"]);
        assert_eq!(number(first_limit(900_000), 2, '.'), "0.45");
    }
}
