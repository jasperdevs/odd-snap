//! What OddSnap uses but does not come with, in the app: FFmpeg, Python, the translators and the speech model.

use super::*;
use oddsnap_extras::{captions, Event as News, Extras, Page, Parts, System, ThisComputer, Whisper};
use oddsnap_recording::speech::Listener;
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::Translate;
use std::sync::Mutex;

/// The language that is set now, for other threads. Texts belong to one thread, so this has its own.
#[derive(Clone)]
pub(super) struct Speaker(Arc<Mutex<Arc<Translate>>>);

impl Speaker {
    pub fn new(language: &str) -> Self {
        Self(Arc::new(Mutex::new(Arc::new(updates::translator(language)))))
    }

    pub fn set_language(&self, language: &str) {
        *self.0.lock().unwrap_or_else(|gone| gone.into_inner()) = Arc::new(updates::translator(language));
    }

    pub fn say(&self, text: &str) -> String {
        let now = self.0.lock().unwrap_or_else(|gone| gone.into_inner()).clone();
        now(text)
    }
}

pub(super) fn new(program: &Program, ffmpeg: &Arc<Finder>, speaker: &Speaker) -> Extras {
    let (window, ffmpeg, speaker) = (TRAY_WINDOW.get() as isize, ffmpeg.clone(), speaker.clone());
    Extras::new(Parts {
        data: program.places.data.clone(),
        temporary: std::env::temp_dir(),
        find_ffmpeg: Arc::new(move || ffmpeg.find()),
        programs: Arc::new(System),
        computer: Arc::new(ThisComputer),
        client: Arc::new(Internet),
        translate: Arc::new(move |text: &str| speaker.say(text)),
        tell: Arc::new(move |event| run_here(window, move |app| heard(app, event))),
    })
}

fn heard(app: &Rc<App>, event: News) {
    match event {
        News::Changed => {}
        News::Message(told) => {
            if told.is_error {
                app.log.error(&format!("extras: {}: {}", told.title, told.text));
            }
            let kind = if told.is_error { Kind::Error } else { Kind::default() };
            let action = told.button.map(|(label, _)| app.text(label));
            let message = Message { kind, title: app.text(&told.title), body: app.text(&told.text), action, ..Default::default() };
            let Some((_, page)) = told.button else { return app.show(message) };
            app.sounds.play(if told.is_error { Heard::Error } else { Heard::Capture });
            preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(move || {
                files::open(page);
            })));
        }
        News::UseTranslator(engine) => {
            let mut new = app.values.borrow().clone();
            if new.set("TranslationModel", oddsnap_panels::engine_setting(engine).into()) {
                settings::replace(app, new);
            }
        }
        News::OpenWeb(page) => {
            files::open(page);
        }
        News::Log(log) => {
            let line = format!("{}: {}", log.about, log.text);
            if log.is_error { app.log.error(&line) } else { app.log.warning(&line) }
        }
    }
    oddsnap_settings_window::refresh();
}

/// The page of the settings with this title is shown.
pub(super) fn page(title: Option<&str>) -> Page {
    match title {
        Some("Recording") => Page::Recording,
        Some("OCR") => Page::Translation,
        Some("About") => Page::About,
        _ => Page::Other,
    }
}

/// Says that this needs FFmpeg, with a button that installs it. Both texts are English.
pub(super) fn tell_no_ffmpeg(app: &App, title: &str, body: &str) {
    let message = Message { kind: Kind::Warning, title: app.text(title), body: app.text(body), action: Some(app.text("Install FFmpeg")), ..Default::default() };
    let install = || {
        if let Some(app) = APP.with(|app| app.borrow().clone()) {
            app.extras.install_ffmpeg();
        }
    };
    app.sounds.play(Heard::Capture);
    preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(install)));
}

/// What understands speech, and the folder with its models. Nothing when captions are off or not ready. Slow.
pub(super) fn listener(settings: &RecordingSettings, data: &Path, program: &Path, log: &Log) -> Option<(Box<dyn Listener>, PathBuf)> {
    let folder = captions::folder(data);
    if !settings.captions || !settings.caption_model.is_ready(&folder) {
        return None;
    }
    let found = Whisper::find(program).ok_or_else(|| "its library is missing".to_owned());
    match found.and_then(|path| Whisper::load(&path).map_err(|why| why.to_string())) {
        Ok(whisper) => Some((Box::new(whisper), folder)),
        Err(why) => {
            log.error(&format!("recording.captions: {why}"));
            None
        }
    }
}
