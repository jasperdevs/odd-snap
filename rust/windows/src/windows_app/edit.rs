//! The windows where captures are changed: the editor, that of stickers, and pictures that stay on top.

use super::*;
use crate::dialogs;
use crate::editor_window::{setup, Edited, EditedSticker, Editors, Host};
use crate::drawn::pin::Pins;
use crate::recording_window::{Here, Outcome as Ended, RecordingEditors, RecordingHost};
use crate::sticker_window::StickerEditors;
use crate::drawings;
use oddsnap_core::file_name;
use oddsnap_drawing::Document;
use oddsnap_editor::board::Words;
use oddsnap_pictures::backdrop::Style;
use oddsnap_pictures::open;
use oddsnap_stickers::Document as Sticker;

pub(super) struct Windows {
    editors: Rc<Editors>,
    stickers: Rc<StickerEditors>,
    pins: Rc<Pins>,
    pub(super) recordings: Rc<RecordingEditors>,
}

impl Windows {
    pub fn new() -> Self {
        let host: Rc<dyn Host> = Rc::new(Desk);
        let pins = Pins::new(host.clone());
        Self { editors: Editors::new(host.clone(), pins.clone()), stickers: StickerEditors::new(host), pins, recordings: RecordingEditors::new(Rc::new(Desk)) }
    }

    pub fn have_changes(&self) -> bool {
        self.editors.have_changes() || self.stickers.have_changes() || self.recordings.have_changes()
    }
}

/// Why a picture cannot be opened, on the next line.
fn cannot_open(app: &App, title: &str, why: &str) {
    app.tell_error(title, "OddSnap could not open this image.", why);
}

/// Something slow with a file, and then what it gave.
fn with_file<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&Rc<App>, T) + Send + 'static) {
    std::thread::spawn(move || {
        let read = read();
        run_here(move |app| then(app, read));
    });
}

fn is_sticker(app: &App, path: &Path) -> bool {
    let name = oddsnap_history::path_key(&path.to_string_lossy());
    let known = app.history.jobs().ask(move |history| history.entries_of(&[Captured::Sticker]).iter().any(|entry| oddsnap_history::path_key(&entry.path) == name));
    known == Some(true) || oddsnap_stickers::has(&app.program.history().drawings, path)
}

/// In the editor for what it is.
pub(super) fn open_file(app: &Rc<App>, path: PathBuf) {
    if press::is_recording(&path) {
        return open_recording(app, path);
    }
    if app.windows.editors.bring_forward(&path) || app.windows.stickers.bring_forward(&path) {
        return;
    }
    if is_sticker(app, &path) { open_sticker(app, path) } else { open_picture(app, path) }
}

fn open_recording(app: &App, path: PathBuf) {
    let before = path.clone();
    app.windows.recordings.open(path, false, move |ended| {
        let Some(app) = self::app() else { return };
        match ended {
            Ended::Unchanged => {}
            Ended::Saved(path) => small::added_recording(&app, &path),
            Ended::Deleted => deleted_recording(&app, &before),
        }
    });
}

/// One that was just made. `then` gets where it is now and whether it was changed, or nothing when it was deleted.
pub(super) fn edit_new_recording(app: &App, path: PathBuf, then: impl FnOnce(&App, Option<(PathBuf, bool)>) + 'static) {
    let before = path.clone();
    app.windows.recordings.open(path, true, move |ended| {
        let Some(app) = self::app() else { return };
        match ended {
            Ended::Unchanged => then(&app, Some((before, false))),
            Ended::Saved(path) => {
                // Saved as another one, so the one that was made is still there too.
                if path != before && app.settings.borrow().history {
                    record::track(&app, &before);
                }
                then(&app, Some((path, true)));
            }
            Ended::Deleted => {
                deleted_recording(&app, &before);
                then(&app, None);
            }
        }
    });
}

/// Its file is in the recycle bin already.
fn deleted_recording(app: &App, path: &Path) {
    let name = oddsnap_history::path_key(&path.to_string_lossy());
    app.history.jobs().run(move |history| {
        let entries = history.entries_of(&[Captured::Video, Captured::Gif]);
        let entry: Vec<_> = entries.into_iter().filter(|entry| oddsnap_history::path_key(&entry.path) == name).collect();
        history.delete(&entry);
    });
    let body = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    app.show(Message { title: app.text("Deleted"), body, ..Default::default() });
}

/// With the drawings that belong to it.
pub(super) fn open_picture(app: &Rc<App>, path: PathBuf) {
    let (folder, log, file) = (app.program.history().drawings, app.log.clone(), path.clone());
    let read = move || match drawings::load(&folder, &file, &log) {
        Some(document) => Ok(document),
        None => open::file(&file).map(|picture| Document::new(picture, Vec::new())),
    };
    with_file(read, |app, read| match read {
        Ok(document) => app.windows.editors.open(document, Some(path)),
        Err(why) => cannot_open(app, "Edit failed", &why),
    });
}

/// One that is no file yet.
pub(super) fn open_new(app: &App, picture: Image, document: Option<Document>) {
    app.windows.editors.open(document.unwrap_or_else(|| Document::new(picture, Vec::new())), None);
}

pub(super) fn open_sticker(app: &Rc<App>, path: PathBuf) {
    if app.windows.stickers.bring_forward(&path) {
        return;
    }
    let (folder, log, file) = (app.program.history().drawings, app.log.clone(), path.clone());
    let read = move || match oddsnap_stickers::load(&folder, &file) {
        Ok(Some(sticker)) => Ok(sticker),
        // What it was cut from is not known, but the sticker itself can still be edited.
        other => {
            if let Err(why) = other {
                log.warning(&format!("drawings.load: {why}"));
            }
            open::file(&file).map(Sticker::from_sticker)
        }
    };
    with_file(read, |app, read| match read {
        Ok(sticker) => app.windows.stickers.open(sticker, path),
        Err(why) => cannot_open(app, "Edit failed", &why),
    });
}

pub(super) fn pin(app: &App, picture: Image, path: Option<PathBuf>) {
    app.windows.pins.open(picture, path);
}

/// `is_own`: a capture. Another file is only looked at, because editing the pin would write over it.
pub(super) fn pin_file(path: PathBuf, is_own: bool) {
    let file = path.clone();
    with_file(move || open::file(&file), move |app, read| match read {
        Ok(picture) => pin(app, picture, Some(path).filter(|_| is_own)),
        Err(why) => cannot_open(app, "Pin failed", &why),
    });
}

pub(super) fn pin_last(app: &App) {
    app.history.jobs().run(move |history| {
        let last = history.entries_of(&[Captured::Image]).iter().map(|entry| PathBuf::from(&entry.path)).find(|path| path.is_file());
        run_here(|app| match last {
            Some(path) => pin_file(path, true),
            None => {
                let title = app.text("Nothing to pin yet");
                let body = app.text("Take a screenshot first, then use this shortcut again.");
                let message = Message { kind: Kind::Warning, title, body, action: Some(app.text("Start Region Capture")), ..Default::default() };
                app.sounds.play(Heard::Capture);
                preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(|| later(USUAL))));
            }
        });
    });
}

/// A picture that OddSnap did not take. Saving it makes a new capture, so nobody's own file is written over.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum For {
    Editing,
    Pinning,
}

/// The file, or one that the user chooses.
pub(super) fn open_any(app: &Rc<App>, path: Option<PathBuf>, what: For) {
    if path.is_none() && app.busy.get() {
        // Another dialog of OddSnap is open.
        return;
    }
    let path = path.or_else(|| {
        app.busy.set(true);
        let path = files::ask_to_open(NO_WINDOW, "", &[(&app.text("Images"), &files::PICTURES_AND_GIF)]);
        app.busy.set(false);
        path
    });
    let Some(path) = path else { return };
    let name = oddsnap_history::path_key(&path.to_string_lossy());
    app.history.jobs().read(move |history| {
        let is_own = history.is_some_and(|history| history.entries().iter().any(|entry| oddsnap_history::path_key(&entry.path) == name));
        run_here(move |app| match (what, is_own) {
            (For::Pinning, _) => pin_file(path, is_own),
            (For::Editing, true) => open_file(app, path),
            (For::Editing, false) => with_file(move || open::file(&path), |app, read| match read {
                Ok(picture) => open_new(app, picture, None),
                Err(why) => cannot_open(app, "Edit failed", &why),
            }),
        });
    });
}

pub(super) fn open_copied(app: &App, what: For) {
    let picture = match clipboard::picture() {
        Ok(picture) => picture,
        Err(why) => return app.tell_error("No image copied", &why, ""),
    };
    match picture {
        None => app.tell("No image copied", "Copy an image first, then try again."),
        Some(picture) if what == For::Pinning => pin(app, picture, None),
        Some(picture) => open_new(app, picture, None),
    }
}

pub(super) fn print_file(path: PathBuf) {
    with_file(move || open::file(&path), |app, read| match read {
        Ok(picture) => press::print_it(app, picture),
        Err(why) => app.tell_error("Printing failed", "", &why),
    });
}

/// The texts are in the language of the user. Something is lost by a yes. `then` is what follows it.
pub(super) fn confirm(owner: Handle, [_, text, ..]: [String; 4], then: Box<dyn FnOnce()>) {
    dialogs::confirm(setup(&Desk, owner), ("Delete capture?", &text, "Delete", "Cancel"), move |deletes| {
        if deletes {
            then();
        }
    });
}

/// Before the program ends: what is changed in a window and not saved is lost then. Without that, `answer` is true at once.
pub(super) fn may_quit(app: &App, answer: impl FnOnce(bool) + 'static) {
    if !app.windows.have_changes() {
        return answer(true);
    }
    thread_local!(static ASKS: Cell<bool> = const { Cell::new(false) });
    if ASKS.replace(true) {
        // The question is there already, and is about something else.
        return answer(false);
    }
    let answer = |discards| {
        ASKS.set(false);
        answer(discards);
    };
    let texts = ("Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel");
    dialogs::confirm(setup(&Desk, NO_WINDOW), texts, answer);
}

/// The background that every screenshot gets. The newest one shows best what it will do.
pub(super) fn choose_look(app: &App) {
    app.history.jobs().read(|history| {
        let newest = history.and_then(|history| history.entries_of(&[Captured::Image]).into_iter().find(|entry| Path::new(&entry.path).exists()));
        let picture = newest.and_then(|entry| open::file(Path::new(&entry.path)).ok());
        run_here(move |app| {
            let Some(screenshot) = picture.or_else(|| open::read(include_bytes!("../../../../src/OddSnap/Assets/wallpaper.png")).ok()) else { return };
            let look = Style::from_json(&app.values.borrow().to_json()["Backdrop"]);
            let about = dialogs::About { screenshot, look, action: "Save", can_remove: false, for_every: None };
            let failed = |why: String| {
                if let Some(app) = self::app() {
                    app.tell_error("Edit failed", "OddSnap could not open this image.", &why);
                }
            };
            dialogs::background(setup(&Desk, settings::owner()), about, failed, |answer| {
                if let (dialogs::Background::Look { look, .. }, Some(app)) = (answer, self::app()) {
                    app.keep_choices(vec![("Backdrop", look.to_json())]);
                }
            });
        });
    });
}

/// What the windows need of the app. It is looked up each time, so nothing holds on to it.
struct Desk;

fn app() -> Option<Rc<App>> {
    APP.with(|app| app.try_borrow().ok()?.clone())
}

impl Host for Desk {
    fn settings(&self) -> Value {
        app().map_or(Value::Null, |app| app.values.borrow().to_json())
    }

    fn keep_settings(&self, changed: Vec<(&'static str, Value)>) {
        if let Some(app) = app() {
            app.keep_choices(changed);
        }
    }

    fn words(&self) -> Words {
        // Asked each time, because the language can change while a window is open.
        Rc::new(|text: &str| app().map_or_else(|| text.to_owned(), |app| app.text(text)))
    }

    fn is_right_to_left(&self) -> bool {
        app().is_some_and(|app| app.texts.borrow().language.right_to_left)
    }

    fn ui_scale(&self) -> f32 {
        app().map_or(1.0, |app| app.settings.borrow().ui_scale)
    }

    fn tell(&self, title: &str, body: &str) {
        if let Some(app) = app() {
            app.tell(title, body);
        }
    }

    fn tell_error(&self, title: &str, body: &str, details: &str) {
        if let Some(app) = app() {
            app.tell_error(title, body, details);
        }
    }

    fn warn(&self, what: &str) {
        if let Some(app) = app() {
            app.log.warning(what);
        }
    }

    fn save(&self, edited: Edited, done: keep::Done) {
        let Some(app) = app() else { return done(false) };
        let Edited { picture, document, replace, keeps_background, window } = edited;
        keep::keep(&app, picture, keep::With { document: Some(document), replace, keeps_background, done: Some(done), sticker: None, owner: window });
    }

    fn name_for(&self, picture: &Image) -> PathBuf {
        app().map_or_else(PathBuf::new, |app| files::name_for(picture, &app.settings.borrow(), "", ""))
    }

    fn save_pdf(&self, picture: Image, path: PathBuf) {
        if let Some(app) = app() {
            press::write(&app, picture, path);
        }
    }

    fn restore(&self, path: &Path) {
        let Some(app) = app() else { return };
        let (folder, log, path) = (app.program.history().drawings, app.log.clone(), path.to_owned());
        let jobs = app.settings.borrow().history.then(|| app.history.jobs());
        with_file(
            move || -> Result<PathBuf, String> {
                let (original, _) = drawings::load(&folder, &path, &log).and_then(|document| document.original).ok_or("the original is gone")?;
                // They are found by the content of the file, so before it changes.
                let old = oddsnap_history::drawings::files_for(&folder, &path.to_string_lossy());
                file_name::write(&path, &original).map_err(|why| why.to_string())?;
                drawings::delete(&old, &log);
                let picture = open::file(&path)?;
                if let Some(jobs) = jobs {
                    keep::track(&jobs, &log, &path, (picture.width, picture.height), Captured::Image, None);
                }
                Ok(path)
            },
            |app, done| match done {
                Ok(path) => {
                    app.sounds.play(Heard::Capture);
                    let body = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    app.show_quietly_with(Message { title: app.text("Original restored"), body, ..Default::default() }, &path);
                }
                Err(why) => app.tell_error("Restore failed", "", &why),
            },
        );
    }

    fn is_in_history(&self, path: &Path) -> bool {
        let name = oddsnap_history::path_key(&path.to_string_lossy());
        app().and_then(|app| app.history.jobs().ask(move |history| history.entries_of(&[Captured::Image]).iter().any(|entry| oddsnap_history::path_key(&entry.path) == name))) == Some(true)
    }

    fn delete(&self, path: &Path) -> bool {
        let (name, file) = (oddsnap_history::path_key(&path.to_string_lossy()), path.to_owned());
        let deleted = app().and_then(|app| {
            app.history.jobs().ask(move |history| {
                let picked: Vec<_> = history.entries().into_iter().filter(|entry| oddsnap_history::path_key(&entry.path) == name).collect();
                history.delete(&picked);
                history.clean_up();
                !file.exists()
            })
        });
        deleted == Some(true)
    }

    fn when_printing_fails(&self) -> Box<dyn FnOnce(String) + Send> {
        Box::new(move |why| run_here(move |app| app.tell_error("Printing failed", "", &why)))
    }

    fn edit(&self, picture: Image, path: Option<PathBuf>) {
        let Some(app) = app() else { return };
        match path {
            Some(path) if !app.windows.editors.bring_forward(&path) => open_picture(&app, path),
            Some(_) => {}
            None => open_new(&app, picture, None),
        }
    }

    fn save_sticker(&self, sticker: EditedSticker, done: Box<dyn FnOnce(bool)>) {
        let Some(app) = app() else { return done(false) };
        let EditedSticker { picture, document, from, replaces, window } = sticker;
        let name = oddsnap_history::path_key(&from.to_string_lossy());
        let find = move |history: &oddsnap_history::History| {
            history.entries_of(&[Captured::Sticker]).iter().find(|entry| oddsnap_history::path_key(&entry.path) == name).and_then(|entry| entry.upload_provider.clone())
        };
        let provider = app.history.jobs().ask(find).flatten().unwrap_or_default();
        let with = keep::With {
            sticker: Some(sticker::Extra { document: Some(document), provider }),
            replace: replaces.then_some(from),
            done: Some(done),
            owner: window,
            ..Default::default()
        };
        keep::keep(&app, picture, with);
    }
}

impl RecordingHost for Desk {
    fn ffmpeg(&self) -> Option<PathBuf> {
        app()?.ffmpeg.find()
    }

    fn tell_no_ffmpeg(&self) {
        if let Some(app) = app() {
            extras::tell_no_ffmpeg(&app, "Editing recordings needs FFmpeg", "It is free and only has to be installed once.");
        }
    }

    fn data(&self) -> PathBuf {
        app().map_or_else(PathBuf::new, |app| app.program.places.data.clone())
    }

    fn program(&self) -> PathBuf {
        app().map_or_else(PathBuf::new, |app| app.program.copy.program.with_file_name(""))
    }

    fn decimal(&self) -> char {
        app().map_or('.', |app| app.texts.borrow().language.decimal)
    }

    fn translator(&self) -> Arc<oddsnap_uploads::Translate> {
        let speaker = app().map(|app| app.speaker.clone());
        Arc::new(move |text: &str| speaker.as_ref().map_or_else(|| text.to_owned(), |speaker| speaker.say(text)))
    }

    fn run_here(&self) -> Here {
        Arc::new(|act| run_here(move |_| act()))
    }

    fn work(&self, job: Box<dyn FnOnce() + Send>) {
        if let Some(app) = app() {
            app.work(job);
        }
    }
}

/// For drawing on the capture screen.
pub(super) fn settings_of_app() -> Rc<dyn Fn() -> Value> {
    Rc::new(|| Desk.settings())
}

pub(super) fn words() -> Words {
    Desk.words()
}

pub(super) fn restyle_pins(app: &App) {
    app.windows.pins.restyle_all();
}

/// Before the program ends. What is not saved in them is lost: `have_changes` asks before.
pub(super) fn close_recordings(app: &App) {
    app.windows.recordings.close_all();
}

pub(super) fn close_pins(app: &App) {
    app.windows.pins.close_all();
}
