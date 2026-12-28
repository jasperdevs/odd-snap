//! Windows itself reads what is written for its controls. No window is made.
#![cfg(windows)]

use oddsnap_languages::Texts;
use oddsnap_pages::{Usual, Values};
use oddsnap_panels::{how_it_works, Event, News, Note, Reading, Setup, Smaller, View};
use oddsnap_settings_window::try_view;

#[test]
fn windows_can_read_the_small_windows() {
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
