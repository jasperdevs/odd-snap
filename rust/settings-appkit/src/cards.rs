//! What is on a card of the History page, in the language of the user.

use oddsnap_core::image::Image;
use oddsnap_gallery::{ago, code_name, code_shape, color_of, color_text, day_title, info, link_in, long_text, Code, Dates, Info, Item, Page, Place, Tab};
use oddsnap_history::{Entry, Kind, Note};
use oddsnap_languages::Texts;

/// For the pointer and for screen readers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub tip: String,
    pub name: String,
    pub help: String,
}

impl Said {
    fn of(texts: &Texts, tip: &str, name: &str, help: &str) -> Self {
        let [tip, name, help] = [tip, name, help].map(|text| if text.is_empty() { String::new() } else { texts.translate(text).into_owned() });
        Self { tip, name, help }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub said: Said,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Day(String),
    File { info: Box<Info>, is_sticker: bool, is_moving: bool, more: Said },
    Text { text: String, lines: usize, right_to_left: bool, when: String },
    /// The color is `None` when its text is no color.
    Color { color: Option<[u8; 3]>, hex: String, about: String },
    Code { text: String, about: String, is_wide: bool },
}

/// Two that are equal look the same, so a card that is shown already can stay as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Empty for a day.
    pub key: String,
    pub said: Said,
    pub look: Look,
    /// Opens the link of a code, or the rest of a text.
    pub open: Option<Button>,
    pub copy: Option<Button>,
}

/// `details` has the status of a screenshot, where the search found something, and all that is known about it.
pub fn card(page: &Page, place: Place, details: &dyn Fn(&Entry) -> [String; 3], dates: &dyn Dates, texts: &Texts) -> Option<Card> {
    let i = match place {
        Place::Day(i) => {
            let title = day_title(&dates.clock(page.item(i)?.at()), dates, texts);
            return Some(Card { key: String::new(), said: Said { name: title.clone(), ..Said::default() }, look: Look::Day(title), open: None, copy: None });
        }
        Place::Card(i) => i,
    };
    let item = page.item(i)?;
    let mut card = match (item, page.tab()) {
        (Item::File(entry), _) => file(entry, details(entry), dates, texts),
        (Item::Note(note), Tab::Colors) => color(note, dates, texts),
        (Item::Note(note), Tab::Codes) => code(note, dates, texts),
        (Item::Note(note), _) => text(note, page.is_opened(i), dates, texts),
    };
    card.key = item.key();
    Some(card)
}

fn file(entry: &Entry, [status, found, details]: [String; 3], dates: &dyn Dates, texts: &Texts) -> Card {
    let info = Box::new(info(entry, &status, &found, dates, texts));
    let tip = if details.is_empty() { info.tip.clone() } else { format!("{}\n\n{details}", info.tip) };
    let more = Said {
        tip: info.more_name.clone(),
        name: info.more_name.clone(),
        help: texts.translate("Press Enter or Space to open this history item's actions.").into_owned(),
    };
    Card {
        key: String::new(),
        // A screen reader has to tell one card from the other.
        said: Said { tip, name: format!("{}, {}", info.name, info.title), help: info.help.clone() },
        look: Look::File { info, is_sticker: entry.kind == Kind::Sticker, is_moving: matches!(entry.kind, Kind::Video | Kind::Gif), more },
        open: None,
        copy: None,
    }
}

fn button(texts: &Texts, label: &str, tip: &str, name: &str, help: &str) -> Option<Button> {
    Some(Button { label: texts.translate(label).into_owned(), said: Said::of(texts, tip, name, help) })
}

fn text(one: &Note, is_opened: bool, dates: &dyn Dates, texts: &Texts) -> Card {
    let long = long_text(&one.text, texts);
    let is_opened = is_opened && long.is_long;
    let (shown, lines) = match (is_opened, long.is_long) {
        (true, _) => (one.text.clone(), 0),
        (_, true) => (long.start.clone(), 4),
        _ => (long.start.clone(), 8),
    };
    let open = long.is_long.then(|| {
        let (label, says) = if is_opened { ("Show less", "Show less text") } else { ("Show more", "Show more text") };
        button(texts, label, says, says, "")
    });
    let help = "Press Enter or Space to copy this text item. In select mode, press Enter or Space to select it.";
    let mut said = Said::of(texts, "Copy this text history item", "Text history item", help);
    // The start of the text tells one card from the other.
    said.name = format!("{}, {}", said.name, long.start.chars().take(80).collect::<String>());
    Card {
        key: String::new(),
        said,
        look: Look::Text { right_to_left: oddsnap_core::read_text::direction(&shown) == Some(true), text: shown, lines, when: ago(one.captured_at, dates, texts) },
        open: open.flatten(),
        copy: button(texts, "Copy all", "Copy all text", "Copy text history item", "Copy all text from this history item."),
    }
}

fn color(one: &Note, dates: &dyn Dates, texts: &Texts) -> Card {
    let (hex, parts) = color_text(&one.text, texts);
    let help = "Press Enter or Space to copy this color. In select mode, press Enter or Space to select it.";
    // In the C# app this name is only there in English.
    let said = Said { name: format!("Color history item {hex}"), ..Said::of(texts, "Copy this color value", "", help) };
    Card {
        key: String::new(),
        said,
        look: Look::Color { color: color_of(&one.text), about: format!("{parts} \u{b7} {}", ago(one.captured_at, dates, texts)), hex },
        open: None,
        copy: button(texts, "Copy", "Copy this color value", "Copy color value", "Copy this color value to the clipboard."),
    }
}

fn code(one: &Note, dates: &dyn Dates, texts: &Texts) -> Card {
    let kind = code_name(&one.format);
    let help = "Press Enter or Space to copy this QR/barcode text. In select mode, press Enter or Space to select it.";
    let name = texts.format("{0} history item", &[kind.into()]);
    let text = long_text(&one.text, texts).start;
    let has_link = link_in(&one.text).is_some();
    let open = has_link
        .then(|| button(texts, "Open", "Open this code URL", "Open code URL", "Open this QR/barcode URL in your default browser."));
    Card {
        key: String::new(),
        said: Said { name: format!("{name}, {text}"), ..Said::of(texts, "Copy this QR/barcode text", "", help) },
        look: Look::Code { text, about: format!("{kind} \u{b7} {}", ago(one.captured_at, dates, texts)), is_wide: code_shape(one) == Some(Code::Wide) },
        open: open.flatten(),
        copy: button(texts, "Copy", "Copy this QR/barcode text", "Copy code text", "Copy this QR/barcode text to the clipboard."),
    }
}

/// The names of the formats as `oddsnap_reading` wants them.
const FORMATS: [&str; 13] = [
    "QR_CODE", "AZTEC", "DATA_MATRIX", "PDF_417", "CODE_128", "CODE_39", "CODE_93", "CODABAR", "ITF", "EAN_13", "EAN_8", "UPC_A", "UPC_E",
];

pub fn code_picture(note: &Note) -> Option<Image> {
    code_shape(note)?;
    let format = FORMATS.iter().find(|name| note.format.eq_ignore_ascii_case(name))?;
    oddsnap_reading::draw(&oddsnap_reading::Code { text: note.text.clone(), format })
}

/// Blue, green, red and how much of them there is, with the colors multiplied by that.
pub fn multiplied(pixels: &[u32]) -> Vec<u8> {
    let bytes = |pixel: &u32| {
        let [b, g, r, a] = pixel.to_le_bytes();
        let part = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        [part(b), part(g), part(r), a]
    };
    pixels.iter().flat_map(bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_gallery::{Data, English, Search};
    use oddsnap_history::{Moment, Now, Sources};
    use std::sync::Arc;
    use std::time::SystemTime;

    fn dates() -> English {
        English(|| Now { utc: SystemTime::now(), offset_minutes: 0 })
    }

    fn page(tab: Tab, data: Data) -> Page {
        let mut page = Page::new(Search { bar: true, sources: Sources { name: true, text: true }, exact: false });
        page.open(tab);
        page.load(Some(data));
        page
    }

    fn note(text: &str, format: &str) -> Note {
        Note::new(text, format, Moment::local(SystemTime::now()))
    }

    fn of_note(tab: Tab, text: &str, format: &str) -> Card {
        let page = page(tab, Data::Notes(vec![note(text, format)]));
        card(&page, Place::Card(0), &|_| Default::default(), &dates(), &Texts::new("en", "en")).unwrap()
    }

    #[test]
    fn colors_are_multiplied() {
        assert_eq!(multiplied(&[0xFF10_2030, 0x80FF_0000, 0]), [0x30, 0x20, 0x10, 0xFF, 0, 0, 0x80, 0x80, 0, 0, 0, 0]);
    }

    #[test]
    fn every_format_of_a_code_has_a_picture() {
        let long = |format: &str| match format {
            "EAN_13" => "4006381333931",
            "EAN_8" => "96385074",
            "UPC_A" => "036000291452",
            "UPC_E" => "01234565",
            "ITF" => "1234567890",
            "CODABAR" => "A1234B",
            _ => "ODDSNAP",
        };
        for format in FORMATS {
            assert!(code_picture(&note(long(format), format)).is_some(), "{format}");
        }
    }

    #[test]
    fn notes_have_the_buttons_that_fit() {
        let color = of_note(Tab::Colors, "FF8800", "");
        assert!(matches!(&color.look, Look::Color { color: Some([0xFF, 0x88, 0]), hex, .. } if hex.contains("FF8800")), "{color:?}");
        assert!(color.open.is_none() && color.copy.is_some());
        let link = of_note(Tab::Codes, "https://example.com", "QR_CODE");
        assert_eq!(link.open.unwrap().label, "Open");
        assert!(of_note(Tab::Codes, "4006381333931", "EAN_13").open.is_none());
        assert!(matches!(of_note(Tab::Codes, "4006381333931", "EAN_13").look, Look::Code { is_wide: true, .. }));
    }

    #[test]
    fn a_long_text_can_be_opened() {
        let long = "word ".repeat(400);
        let mut page = page(Tab::Text, Data::Notes(vec![note(&long, "")]));
        let of = |page: &Page| card(page, Place::Card(0), &|_| Default::default(), &dates(), &Texts::new("en", "en")).unwrap();
        let closed = of(&page);
        assert_eq!(closed.open.as_ref().unwrap().label, "Show more");
        assert!(matches!(closed.look, Look::Text { lines: 4, .. }));
        page.set_opened(0, true);
        let opened = of(&page);
        assert_eq!(opened.open.as_ref().unwrap().label, "Show less");
        assert!(matches!(&opened.look, Look::Text { lines: 0, text, .. } if text.len() > 1900));
        assert_eq!(closed.key, opened.key);
    }

    #[test]
    fn a_file_says_what_it_is() {
        let entry = Entry {
            file_name: "a.gif".into(), path: "a.gif".into(), captured_at: Moment::local(SystemTime::now()), width: 1, height: 1, size: 1,
            kind: Kind::Gif, upload_url: None, upload_provider: None, upload_error: None,
        };
        let page = page(Tab::Videos, Data::Files { entries: vec![Arc::new(entry)], elsewhere: false });
        let texts = Texts::new("en", "en");
        let details = |_: &Entry| [String::new(), String::new(), "All about it".to_owned()];
        let one = card(&page, Place::Card(0), &details, &dates(), &texts).unwrap();
        assert_eq!((&*one.said.name, one.said.tip.ends_with("\n\nAll about it")), ("GIF history item, a.gif", true));
        assert!(matches!(one.look, Look::File { is_moving: true, is_sticker: false, .. }));
        let day = card(&page, Place::Day(0), &details, &dates(), &texts).unwrap();
        assert_eq!((day.look, &*day.key), (Look::Day("Today".into()), ""));
        assert_eq!(card(&page, Place::Card(7), &details, &dates(), &texts), None);
    }
}
