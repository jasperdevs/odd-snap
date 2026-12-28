//! Windows itself reads what is written for its controls. No window is made.
#![cfg(windows)]

use oddsnap_languages::Texts;
use oddsnap_pages::{Usual, Values};
use oddsnap_panels::{how_it_works, Event, News, Note, Reading, Setup, Smaller, View};
use oddsnap_settings_window::{try_fonts, try_page, try_question, try_slides, try_to_hold, try_view};

/// One test, because the controls only work on one thread at a time.
#[test]
fn windows_can_read_what_is_written() {
    read_small_windows();
    read_every_page();
    try_slides().unwrap();
    assert_eq!(try_question().unwrap(), 2);
    hold_what_windows_moves();
    letters_follow_the_language();
}

fn read_small_windows() {
    let values = Values::new(Usual { folder: "C:\\{Captures} & \"more\"".into(), portable: false });
    let mut all: Vec<(String, View)> = Vec::new();
    for language in ["en", "de", "ar"] {
        let texts = Texts::new(language, language);
        all.push((format!("{language} reading"), Reading::new("{a} <b>\r\n\"c\"".into(), &values, "en").view(&texts, 0.0)));
        let notes = [("{x} & y", "New", false), ("Fixes", "", true), ("<z>", "", false)];
        let notes = notes.map(|(text, label, is_heading)| Note { text: text.into(), label: label.into(), is_heading });
        all.push((format!("{language} news"), News(notes.to_vec()).view(&texts)));
        all.push((format!("{language} how"), how_it_works(&texts, 3.0)));
        all.push((format!("{language} smaller"), Smaller::new(70_000_000, true, ',').view(&texts)));
        let mut setup = Setup::default();
        for page in 0..4 {
            all.push((format!("{language} setup {page}"), setup.view(&values, &texts, 0.0, false)));
            setup.event("next", Event::Pressed, 0.0);
        }
    }
    for (name, view) in all {
        let found = try_view(&view).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(found > 0, "{name}");
    }
}

fn read_every_page() {
    for language in ["en", "de", "ar"] {
        let texts = Texts::new(language, language);
        for page in oddsnap_pages::pages() {
            for dark in [true, false] {
                try_page(page, &texts, dark).unwrap_or_else(|error| panic!("{language} {}: {error}", page.title));
            }
        }
    }
}

/// Only what is in the styles of Windows can say whether it holds still, and that is there without a window.
fn hold_what_windows_moves() {
    let [held, after, again] = try_to_hold().unwrap();
    assert_eq!((held, again), (0, 0));
    assert!(after > 20, "{after}");
}

fn letters_follow_the_language() {
    for (language, font) in [("ja", "Yu Gothic UI"), ("ko", "Malgun Gothic"), ("en", "Microsoft YaHei UI"), ("zh-Hant", "Microsoft YaHei UI")] {
        for (control, fonts) in try_fonts(language).unwrap() {
            assert_eq!(fonts.split(", ").nth(2), Some(font), "{language} {control}: {fonts}");
        }
    }
}
