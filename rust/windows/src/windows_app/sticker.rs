//! Stickers in the app.

use super::*;
use crate::secrets::ThisUser;
use oddsnap_extras::{failure, failure_details, Job};
use oddsnap_extras::Error as SetupError;
use oddsnap_pages::{ButtonState, Fact};
use oddsnap_stickers::{Engine, Maker, Places, Provider, RunsOn, Sticker, System};
use oddsnap_uploads::client::Internet;

enum Made {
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
    in_background(done, move || {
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

fn done(app: &Rc<App>, made: Made) {
    match made {
        Made::Ready(sticker) => {
            let Sticker { image, document, provider } = *sticker;
            keep::keep(app, image, keep::With { sticker: Some(Extra { document, provider }), ..Default::default() });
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

/// The model that the settings choose.
struct Local {
    engine: Engine,
    runs_on: RunsOn,
    places: Places,
}

impl Local {
    fn of(app: &App) -> Self {
        let settings = settings(&app.values.borrow());
        let engine = if settings.runs_on == RunsOn::Gpu { settings.gpu_engine } else { settings.cpu_engine };
        Self { engine, runs_on: settings.runs_on, places: places(&app.program) }
    }

    fn key(&self) -> String {
        format!("runtime:sticker-model:{:?}", self.engine)
    }

    fn is_there(&self) -> bool {
        self.places.model(self.engine).is_some()
    }

    /// Why getting it did not work, once that is known and still so. `failure` gives a short text or everything.
    fn failure(&self, app: &App, failure: fn(&[Option<&oddsnap_extras::Snapshot>]) -> Option<String>) -> Option<String> {
        if self.is_there() && self.places.is_ready(self.runs_on) {
            return None;
        }
        let job = app.extras.jobs().snapshot(&self.key()).filter(|job| job.succeeded == Some(false));
        failure(&[job.as_ref()])
    }
}

/// What the row of the model says, and its button.
pub(super) fn row(app: &App) -> (String, ButtonState) {
    let local = Local::of(app);
    let (jobs, key) = (app.extras.jobs(), local.key());
    let about = local.engine.label().to_owned();
    if let Some(job) = jobs.snapshot(&key).filter(|job| job.is_running) {
        return (job.status, ButtonState { label: 2, enabled: jobs.can_cancel(&key), about });
    }
    let (is_there, is_ready) = (local.is_there(), local.places.is_ready(local.runs_on));
    let text = match (is_there, is_ready) {
        _ if local.failure(app, failure).is_some() => "Sticker setup failed. Try again or select Copy details.",
        (false, _) if local.runs_on.is_inside() => "Download a model to create stickers.",
        (false, _) => "Download a model to create stickers. OddSnap also installs the required runtime.",
        (true, false) => "The model is downloaded. Select Set up model to finish setup.",
        (true, true) => "Ready to create stickers.",
    };
    let label = match (is_there, is_ready) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 3,
    };
    (app.text(text), ButtonState { label, enabled: true, about })
}

/// Of the buttons that remove more than one model.
pub(super) fn removal(app: &App) -> ButtonState {
    let is_busy = app.extras.jobs().snapshot(&Local::of(app).key()).is_some_and(|job| job.is_running);
    ButtonState { enabled: !is_busy, about: "rembg".into(), ..Default::default() }
}

pub(super) fn facts(app: &App) -> impl Iterator<Item = Fact> {
    let local = Local::of(app);
    let is_used = settings(&app.values.borrow()).provider == Provider::Local;
    [
        (is_used && local.failure(app, failure).is_some()).then_some(Fact::StickerSetupFailed),
        (is_used && local.places.has_any_model()).then_some(Fact::HasStickerModels),
        (is_used && local.places.has_runtime(local.runs_on)).then_some(Fact::HasStickerRuntime),
    ]
    .into_iter()
    .flatten()
}

/// False for buttons that are not from here.
pub(super) fn act(app: &App, action: &str) -> bool {
    let local = Local::of(app);
    match action {
        "download-sticker-model" if app.extras.jobs().cancel(&local.key()) => {}
        "download-sticker-model" if local.is_there() && local.places.is_ready(local.runs_on) => {
            if local.places.remove_model(local.engine) {
                app.tell("Sticker engine", "Removed the local sticker model.");
            } else {
                app.tell_error("Sticker engine error", "OddSnap could not remove the local sticker model. Try again from Settings -> Stickers, or remove the model files manually.", "");
            }
        }
        "download-sticker-model" => download(app, local),
        "remove-sticker-models" => {
            if local.places.remove_all_models() {
                app.tell("Sticker engine", "Removed all downloaded local sticker models.");
            } else {
                app.tell_error("Sticker engine error", "OddSnap could not remove the downloaded sticker models. Try again from Settings -> Stickers, or remove the model files manually.", "");
            }
        }
        "uninstall-sticker-runtime" => {
            // It has thousands of files.
            let after = |app: &Rc<App>, is_gone: bool| {
                if is_gone {
                    app.tell("Sticker runtime", "Uninstalled rembg runtime.");
                } else {
                    app.tell_error("Sticker runtime error", "The rembg runtime was not removed. Close active sticker captures and try again from Settings -> Stickers.", "");
                }
                oddsnap_settings_window::refresh();
            };
            in_background(after, move || local.places.remove_runtime(local.runs_on));
        }
        "open-sticker-engine" => {
            if !files::open(local.engine.project_url()) {
                app.tell_error("Open project failed", "Windows did not open the sticker project link. Copy the link from Settings -> Stickers and open it manually.", "");
            }
        }
        "copy-sticker-error" => {
            if let Some(why) = local.failure(app, failure_details) {
                match app.copy_text(&why) {
                    Ok(()) => app.tell("Copied", "Sticker details copied to clipboard."),
                    Err(why) => app.tell_error("Copy failed", "OddSnap could not copy the sticker details. Check Settings -> Stickers and try again.", &why),
                }
            }
        }
        _ => return false,
    }
    true
}

fn download(app: &App, local: Local) {
    let label = local.engine.label();
    let texts = app.texts.borrow().clone();
    let with_label = |text: &str| texts.format(text, &[Arg::Text(label)]);
    let job = Job {
        key: local.key(),
        label: label.into(),
        starting: with_label("Preparing {0}..."),
        success_title: "Sticker model ready".into(),
        success_text: with_label("Downloaded {0}."),
        failure_title: "Sticker model setup failed".into(),
        can_cancel: true,
        ..Default::default()
    };
    let speaker = app.speaker.clone();
    let started = app.extras.jobs().start(job, move |progress, stop| {
        let translate = move |text: &str| speaker.say(text);
        let maker = Maker { places: &local.places, client: &Internet, programs: &System, translate: &translate };
        maker.install_model(local.engine, local.runs_on, progress, stop).map(drop).map_err(|why| match why {
            oddsnap_stickers::Error::Stopped => SetupError::Stopped,
            oddsnap_stickers::Error::Other(text) => SetupError::Other(text),
        })
    });
    if !started {
        app.tell("Sticker engine", "That model is already downloading in the background.");
    }
}
