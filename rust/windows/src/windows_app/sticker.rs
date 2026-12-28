//! Stickers in the app.

use super::*;
use crate::secrets::ThisUser;
use oddsnap_stickers::{Maker, Places, Sticker, System};
use oddsnap_uploads::client::Internet;

/// A sticker is ready, or not. It brings a `Made`.
pub(super) const STICKER: u32 = WM_APP + 12;

pub(super) enum Made {
    /// Something has to be set up first.
    Missing(&'static str),
    Ready(Box<Sticker>),
    Failed(oddsnap_stickers::Error),
}

/// What is kept of a sticker with its file.
#[derive(Clone)]
pub(super) struct Extra {
    pub document: Option<oddsnap_stickers::Document>,
    pub provider: String,
    /// The folder with the drawings of captures.
    pub folder: PathBuf,
}

pub(super) fn places(program: &Program) -> Places {
    Places {
        data: program.places.data.clone(),
        home: std::env::var_os("USERPROFILE").unwrap_or_default().into(),
        app: program.copy.program.with_file_name(""),
    }
}

fn settings(values: &Values) -> oddsnap_stickers::Settings {
    let mut all = values.to_json()["StickerUploadSettings"].take();
    for name in oddsnap_stickers::SECRETS {
        let plain = values.secret(&format!("StickerUploadSettings.{name}"), &ThisUser).unwrap_or_default();
        all[name] = plain.into();
    }
    oddsnap_stickers::Settings::from_json(&all)
}

pub(super) fn make(app: &App, picture: Image) {
    let (places, settings, language) = (places(&app.program), settings(&app.values.borrow()), app.settings.borrow().language.clone());
    app.tell("Sticker", "Processing, please wait...");
    let stop = app.stop.clone();
    in_background(STICKER, 0, move || {
        let translate = updates::translator(&language);
        let maker = Maker { places: &places, client: &Internet, programs: &System, translate: &translate };
        if let Some(missing) = maker.missing(&settings) {
            return Made::Missing(missing);
        }
        match maker.sticker(&picture, &settings, &stop) {
            Ok(sticker) => Made::Ready(Box::new(sticker)),
            Err(why) => Made::Failed(why),
        }
    });
}

pub(super) fn done(app: &App, made: Made) {
    match made {
        Made::Ready(sticker) => {
            let Sticker { image, document, provider } = *sticker;
            let folder = app.program.history().drawings;
            keep::keep(app, image, Some(Extra { document, provider, folder }));
        }
        Made::Missing(what) => tell(app, Kind::Warning, "Sticker setup needed", what),
        Made::Failed(oddsnap_stickers::Error::Stopped) => {}
        Made::Failed(why) => {
            app.log.warning(&format!("capture.sticker: {why}"));
            tell(app, Kind::Error, "Sticker failed", "Check your model or provider in Settings > Stickers and try again.");
        }
    }
}

/// With a button that opens the page with the settings of stickers.
fn tell(app: &App, kind: Kind, title: &str, body: &str) {
    let message = Message { kind, title: app.text(title), body: app.text(body), action: Some(app.text("Open Sticker Settings")), ..Default::default() };
    let open = || {
        if let Some(app) = APP.with(|app| app.borrow().clone()) {
            settings::open(&app, Some("Stickers"));
        }
    };
    if kind == Kind::Error {
        app.sounds.play(Heard::Error);
    }
    preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(open)));
}
