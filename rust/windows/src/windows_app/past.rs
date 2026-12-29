//! History and the recent captures in the app.

use super::*;
use oddsnap_gallery::{
    after_upload, copied, copy_failed, delete_failed, missing, note_copied, open_failed, Action as Do, Ai, Data, Indexer, Opens, Question, Reads,
    RecentAction, Said, Source, Tab, Upload,
};
use oddsnap_history::{path_key, Entry, Error, Note, NoteKind, SearchIndex};
use oddsnap_recording::ffmpeg;
use crate::settings_window::{self as window, Answer, Delete, Shelf};
use oddsnap_uploads::AiChat;
use std::ffi::OsString;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

pub(super) const REREAD: usize = 7;
/// So that it does not slow down the start.
const REREAD_AFTER: u32 = 20_000;
/// Small pictures that are made before someone looks at History, and the rest after each.
const READY: usize = 24;
const PAUSE: Duration = Duration::from_millis(45);

/// Lets history forget what is too old, as the settings say.
pub(super) fn forgetting(values: &Values) -> impl FnOnce(&history::Jobs) + Send + 'static {
    let (retention, recycle) = (values.int("HistoryRetention"), values.is_on("HistoryRetentionRecyclesFiles"));
    move |jobs| history::forget_old(jobs, retention, recycle)
}

pub(super) fn forget_old(app: &App) {
    forgetting(&app.values.borrow())(&app.history.jobs());
}

/// The search starts over.
pub(super) fn read_again(app: &App) {
    let language = app.values.borrow().text("OcrLanguageTag").to_owned();
    with_index(app, move |app| {
        let told = |app: &App, result: Result<(), String>| match result {
            Ok(()) => app.tell("Image indexes reset", "Screenshot search will rebuild in the background."),
            Err(why) => {
                let body = "OddSnap could not reset the image search index. Existing search data was left in place. Try again from Settings.";
                app.tell_error("Reset index failed", body, &why);
            }
        };
        let Some(indexer) = app.indexer.borrow().clone() else { return told(app, Err(String::new())) };
        app.history.jobs().run(move |history| {
            let result = indexer.read_again(history.entries_of(&[Captured::Image]), &language).map_err(|why| why.to_string());
            run_here(move |app| told(app, result));
        });
    });
}

struct Reading {
    log: Arc<Log>,
    /// The language of the app, for when the one for text is "auto".
    own: String,
}

impl Reads for Reading {
    fn read(&self, path: &Path, language: &str) -> Result<String, String> {
        let began = Instant::now();
        let read = read_words(&self.log, reading::read_for_search, &oddsnap_pictures::open::file(path)?, language, &self.own);
        self.log.took("perf.history.index-record", began.elapsed(), 250, &path.file_name().unwrap_or_default().to_string_lossy());
        read
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn changed(&self) {
        run_here(|_| window::index_changed());
    }

    fn failed(&self, why: &Error) {
        self.log.error(&format!("image-search: {why}"));
    }
}

/// Gets the search ready, once. `then` always runs, and then `App::indexer` is there unless it cannot be read.
fn with_index(app: &App, then: impl FnOnce(&Rc<App>) + Send + 'static) {
    if app.indexer.borrow().is_some() {
        return run_here(then);
    }
    // All that ask before it is there wait for the same one.
    WAITING.with_borrow_mut(|waiting| waiting.push(Box::new(then)));
    if app.index_is_asked.replace(true) {
        return;
    }
    let own = content_code(&app.settings.borrow().language, &this_pc::language()).to_owned();
    let (log, earlier) = (app.log.clone(), app.program.history().earlier.first().cloned());
    app.history.jobs().run(move |history| {
        let to = log.clone();
        let index = SearchIndex::new(history.database(), reading::NAME, Box::new(move |what| to.warning(what)));
        let read = index.load(earlier.as_deref()).or_else(|why| {
            if !why.is_damage() {
                return Err(why);
            }
            log.error(&format!("image-search.load: {why}"));
            history.repair()?;
            index.load(earlier.as_deref())
        });
        match read {
            Ok(()) => {
                let indexer = Indexer::new(Arc::new(index), Reading { log, own });
                run_here(move |app| {
                    app.indexer.replace(Some(Arc::new(indexer)));
                    window::history_changed();
                    go_on(app);
                });
            }
            Err(why) => {
                log.error(&format!("image-search.load: {why}"));
                run_here(go_on);
            }
        }
    });
}

type Then = Box<dyn FnOnce(&Rc<App>)>;

thread_local!(static WAITING: RefCell<Vec<Then>> = const { RefCell::new(Vec::new()) });

fn go_on(app: &Rc<App>) {
    // The next one tries again when it could not be read.
    app.index_is_asked.set(false);
    WAITING.take().into_iter().for_each(|then| then(app));
}

/// Something in history is different.
pub(super) fn changed() {
    window::history_changed();
    recent::refresh();
}

/// A capture is saved.
pub(super) fn after_capture(app: &App) {
    let shows = app.values.borrow().is_on("ShowRecentCapturesAfterCapture") && app.settings.borrow().history;
    if shows {
        recent::show(&strip(), false);
    }
    if app.settings.borrow().history && app.values.borrow().is_on("AutoIndexImages") {
        read_pictures(app, true);
    }
}

/// `only_changed` is as in `Indexer::request`.
pub(super) fn read_pictures(app: &App, only_changed: bool) {
    with_index(app, move |app| {
        let Some(indexer) = app.indexer.borrow().clone() else { return };
        let language = app.values.borrow().text("OcrLanguageTag").to_owned();
        app.history.jobs().run(move |history| indexer.request(history.entries_of(&[Captured::Image]), &language, only_changed));
    });
}

/// After the start: what makes History good before it is opened.
pub(super) fn get_ready(app: &App) {
    events::timer(REREAD, REREAD_AFTER);
    if !app.settings.borrow().history || !app.values.borrow().is_on("FastCapture") {
        return;
    }
    let source = pictures(app);
    app.history.jobs().read(move |history| {
        let newest: Vec<_> = history.map(|history| history.entries_of(&[Captured::Image])).unwrap_or_default().into_iter().take(READY).collect();
        std::thread::spawn(move || {
            for entry in newest {
                // It is kept as a file.
                oddsnap_gallery::make(&entry, &*source);
                std::thread::sleep(PAUSE);
            }
        });
    });
}

/// A version that reads text better reads all pictures again, so the search is better before History is opened.
pub(super) fn reread(app: &App) {
    events::stop_timer(REREAD);
    if !app.settings.borrow().history || !app.values.borrow().is_on("AutoIndexImages") {
        return;
    }
    let log = app.log.clone();
    app.history.jobs().run(move |history| match SearchIndex::has_older_readings(&history.database(), reading::NAME) {
        Ok(true) => run_here(|app| read_pictures(app, false)),
        Ok(false) => {}
        Err(why) => log.error(&format!("startup.reread-history: {why}")),
    });
}

/// For the page in the settings.
pub(super) fn prepare(app: &App) {
    window::set_history(Rc::new(Past));
    with_index(app, |_| {});
}

/// The app is looked up each time, so nothing holds on to it.
struct Past;

/// With more, looking at every file takes too long to do it often.
const MANY: usize = 1000;
const LOOK_AGAIN: Duration = Duration::from_millis(2500);
const LOOK_AGAIN_AT_MANY: Duration = Duration::from_secs(20);

/// How the files of history were when they were last looked at.
static FILES: Mutex<Option<u64>> = Mutex::new(None);

fn app() -> Option<Rc<App>> {
    APP.with(|app| app.try_borrow().ok()?.clone())
}

fn say(app: &App, said: Said, path: Option<&Path>) {
    let kind = if said.is_error { Kind::Error } else { Kind::default() };
    let message = Message { kind, title: said.title, body: said.body, ..Default::default() };
    match path.filter(|path| path.exists()) {
        Some(path) => {
            app.sounds.play(if said.is_error { Heard::Error } else { Heard::Capture });
            app.show_quietly_with(message, path);
        }
        None => app.show(message),
    }
}

struct Pictures {
    ffmpeg: Arc<Finder>,
    jobs: history::Jobs,
}

impl Source for Pictures {
    fn place(&self, entry: &Entry) -> Option<PathBuf> {
        let entry = entry.clone();
        self.jobs.ask(move |history| history.thumbnail(&entry)).flatten()
    }

    fn ffmpeg(&self, args: &[OsString], patience: Duration) -> bool {
        self.ffmpeg.find().is_some_and(|ffmpeg| ffmpeg::succeeds(&ffmpeg, args, patience))
    }
}

fn pictures(app: &App) -> Arc<dyn Source> {
    Arc::new(Pictures { ffmpeg: app.ffmpeg.clone(), jobs: app.history.jobs() })
}

impl Shelf for Past {
    fn load(&self, tab: Tab, answer: Answer<Option<Data>>) {
        let Some(app) = app() else { return };
        app.history.jobs().read(move |history| {
            answer(history.map(|history| match tab.note_kind() {
                Some(kind) => Data::Notes(history.notes(kind)),
                None => {
                    let entries = history.entries_of(tab.kinds());
                    let elsewhere = history.has_files_in_other_folders(&entries);
                    Data::Files { entries, elsewhere }
                }
            }));
        });
    }

    fn look_at_files(&self, is_first: bool) {
        let Some(app) = app() else { return };
        app.history.jobs().read(move |history| {
            let Some(history) = history else { return };
            let now = Some(history.disk_fingerprint());
            let before = std::mem::replace(&mut *FILES.lock().unwrap_or_else(PoisonError::into_inner), now);
            if !is_first && before != now {
                history.prune_missing();
                run_here(|_| changed());
            }
        });
    }

    fn look_again_after(&self, count: usize) -> Duration {
        if count > MANY { LOOK_AGAIN_AT_MANY } else { LOOK_AGAIN }
    }

    fn indexer(&self) -> Option<Arc<Indexer>> {
        app()?.indexer.borrow().clone()
    }

    fn pictures(&self) -> Arc<dyn Source> {
        // The page only asks while the app runs.
        app().map_or_else(|| Arc::new(Nothing) as Arc<dyn Source>, |app| pictures(&app))
    }

    fn is_uploading(&self, entry: &Entry) -> bool {
        app().is_some_and(|app| app.uploads.is_running(Path::new(&entry.path)))
    }

    fn act(&self, action: Do, entry: &Arc<Entry>) {
        let Some(app) = app() else { return };
        let (texts, path) = (app.texts.borrow().clone(), PathBuf::from(&entry.path));
        let link = entry.upload_url.as_deref().filter(|link| !link.trim().is_empty());
        if let (Do::Copy, Some(link)) = (action, link) {
            let said = match app.copy_text(link) {
                Ok(()) => copied(entry, true, &texts),
                Err(why) => copy_failed(entry, &why, &texts),
            };
            return say(&app, said, None);
        }
        if action == Do::Copy {
            // Reading a large picture takes a moment.
            return copy_capture(&app, entry);
        }
        if let Err(said) = run(&app, action, entry) {
            say(&app, said, Some(&path));
        }
    }

    fn open(&self, entry: &Arc<Entry>) {
        let action = app().map_or(Do::Edit, |app| opens_with(&app, entry));
        Shelf::act(self, action, entry);
    }

    fn copy_note(&self, kind: NoteKind, text: &str) {
        let Some(app) = app() else { return };
        let done = app.copy_text(text);
        let said = note_copied(kind, text, done.as_ref().copied().map_err(String::as_str), &app.texts.borrow());
        say(&app, said, None);
    }

    fn open_link(&self, link: &str) {
        let Some(app) = app() else { return };
        if !(link.starts_with("https://") || link.starts_with("http://")) || !files::open(link) {
            app.tell_error("Open failed", "", "");
        }
    }

    fn drag(&self, entry: &Arc<Entry>) {
        let path = Path::new(&entry.path);
        let from = settings::owner();
        let result = if path.exists() { surface::drag(from, path, None).map(drop) } else { Err("The saved file is no longer on disk.".into()) };
        if let Err(why) = result {
            press::not_dragged(&why, Some(path.to_owned()));
        }
    }

    fn delete(&self, what: Delete) {
        let Some(app) = app() else { return };
        let recycle = app.values.borrow().is_on("HistoryRetentionRecyclesFiles");
        app.history.jobs().run(move |history| {
            let (tab, count) = match what {
                Delete::All(tab) => {
                    match tab.note_kind() {
                        Some(kind) => history.clear_notes(kind),
                        None => history.clear(tab.kinds(), recycle),
                    }
                    (tab, None)
                }
                Delete::Notes(kind, notes) => {
                    let notes: Vec<Note> = notes.iter().map(|note| Note::clone(note)).collect();
                    history.delete_notes(kind, &notes);
                    (Tab::ALL.into_iter().find(|tab| tab.note_kind() == Some(kind)).unwrap_or_default(), Some(notes.len()))
                }
                Delete::Entries(entries) => {
                    history.delete(&entries);
                    let kind = entries.first().map(|entry| entry.kind);
                    (Tab::ALL.into_iter().find(|tab| kind.is_some_and(|kind| tab.kinds().contains(&kind))).unwrap_or_default(), Some(entries.len()))
                }
            };
            // What is not written is there again the next time.
            if let Err(why) = history.flush() {
                let why = why.to_string();
                run_here(move |app| {
                    app.log.error(&format!("history.delete: {why}"));
                    say(app, delete_failed(tab, count, &why, &app.texts.borrow()), None);
                });
            }
        });
    }
}

struct Nothing;

impl Source for Nothing {
    fn place(&self, _: &Entry) -> Option<PathBuf> {
        None
    }

    fn ffmpeg(&self, _: &[OsString], _: Duration) -> bool {
        false
    }
}

fn is_moving(entry: &Entry) -> bool {
    matches!(entry.kind, Captured::Video | Captured::Gif)
}

/// Says how it went.
fn copy_capture(app: &App, entry: &Arc<Entry>) {
    let (entry, path) = (entry.clone(), PathBuf::from(&entry.path));
    if !path.exists() {
        return say(app, missing(&entry, &app.texts.borrow()), None);
    }
    std::thread::spawn(move || {
        let picture = if is_moving(&entry) { Ok(None) } else { oddsnap_pictures::open::file(&path).map(Some) };
        run_here(move |app| {
            let texts = app.texts.borrow().clone();
            let said = match picture.and_then(|picture| put(app, picture.as_ref(), &path)) {
                Ok(()) => copied(&entry, false, &texts),
                Err(why) => copy_failed(&entry, &why, &texts),
            };
            say(app, said, None);
        });
    });
}

fn put(app: &App, picture: Option<&Image>, path: &Path) -> Result<(), String> {
    let copied = match picture {
        Some(picture) => clipboard::copy(picture, Some(path)),
        None => clipboard::copy_file(path),
    };
    copied.map_err(|why| app.text(why))
}

/// What a click on a capture does. A recording cannot be edited without FFmpeg, but another program can show it.
fn opens_with(app: &App, entry: &Entry) -> Do {
    if is_moving(entry) && app.ffmpeg.find().is_none() { Do::OpenFile } else { Do::Edit }
}

/// Everything that can be done with a capture but copying and deleting it.
fn run(app: &Rc<App>, action: Do, entry: &Arc<Entry>) -> Result<(), Said> {
    let (texts, path) = (app.texts.borrow().clone(), PathBuf::from(&entry.path));
    match action {
        Do::CopyPath => {
            return app.copy_text(&entry.path).map_err(|why| copy_failed(entry, &why, &texts));
        }
        Do::OpenLink => {
            let link = entry.upload_url.as_deref().filter(|link| link.starts_with("https://") || link.starts_with("http://"));
            return if link.is_some_and(files::open) { Ok(()) } else { Err(open_failed(Opens::Link, "", &texts)) };
        }
        Do::Upload => {
            upload::send_again(app, entry);
            return Ok(());
        }
        _ => {}
    }
    if !path.exists() {
        return Err(missing(entry, &texts));
    }
    match action {
        Do::OpenIn(ai) => {
            let site = match ai {
                Ai::ChatGpt => AiChat::ChatGpt,
                Ai::Claude => AiChat::Claude,
                Ai::Gemini => AiChat::Gemini,
                Ai::GoogleLens => AiChat::GoogleLens,
            };
            upload::open_in(app, path, None, site);
        }
        Do::Edit if entry.kind == Captured::Sticker => edit::open_sticker(app, path),
        Do::Edit => edit::open_file(app, path),
        Do::Pin => edit::pin_file(path, true),
        Do::Print => edit::print_file(path),
        Do::MakeSmaller => small::make_smaller(app, path),
        Do::OpenFile if !files::open(&entry.path) => return Err(open_failed(Opens::File, "", &texts)),
        Do::ShowInFolder => files::show_in_folder(&path),
        _ => {}
    }
    Ok(())
}

fn strip() -> Rc<dyn recent::App> {
    Rc::new(Past)
}

/// The shortcut opens the recent captures, and puts them away again.
pub(super) fn toggle_recent(app: &App) {
    if !app.overlay.is_open() && !scrolling::is_open() {
        recent::toggle(&strip());
    }
}

pub(super) fn show_recent() {
    recent::show(&strip(), true);
}

impl recent::App for Past {
    fn texts(&self) -> Rc<Texts> {
        app().map_or_else(|| Rc::new(Texts::new("en", "en-US")), |app| app.texts.borrow().clone())
    }

    fn ui_scale(&self) -> f32 {
        app().map_or(1.0, |app| app.settings.borrow().ui_scale)
    }

    fn load(&self, answer: Box<dyn FnOnce(Result<Vec<Arc<Entry>>, String>) + Send>) {
        if let Some(app) = app() {
            app.history.jobs().read(move |history| answer(history.map(|history| history.entries()).ok_or_else(String::new)));
        }
    }

    fn dates(&self) -> Rc<dyn oddsnap_gallery::Dates> {
        Rc::new(window::SystemDates)
    }

    fn pictures(&self) -> Arc<dyn Source> {
        Shelf::pictures(self)
    }

    fn act(&self, action: RecentAction) {
        let Some(app) = app() else { return };
        match action {
            RecentAction::Capture(tool) => later(tool),
            RecentAction::OpenSettings => settings::open(&app, None),
            RecentAction::OpenHistory => settings::open(&app, Some("History")),
            RecentAction::OpenFolder => {
                let folder = app.settings.borrow().folder.clone();
                let made = std::fs::create_dir_all(&folder).map_err(|why| why.to_string());
                let opened = made.and_then(|()| if files::open(&folder.to_string_lossy()) { Ok(()) } else { Err(folder.display().to_string()) });
                if let Err(why) = opened {
                    app.tell_error("Could not open folder", "", &why);
                }
            }
            // The window does these itself.
            RecentAction::AskCapture(_) | RecentAction::Do(..) | RecentAction::AskMore(..) | RecentAction::Close => {}
        }
    }

    fn run(&self, action: Do, entry: &Arc<Entry>) -> Result<(), String> {
        let Some(app) = app() else { return Ok(()) };
        let path = Path::new(&entry.path);
        match action {
            Do::Delete => {
                Shelf::delete(self, Delete::Entries(vec![entry.clone()]));
                Ok(())
            }
            Do::Copy | Do::CopyCapture => {
                if !path.exists() {
                    return Err(missing(entry, &app.texts.borrow()).title);
                }
                // The window says that it is copied, so it has to know.
                let picture = if is_moving(entry) { None } else { Some(oddsnap_pictures::open::file(path)?) };
                put(&app, picture.as_ref(), path)
            }
            Do::Edit => run(&app, opens_with(&app, entry), entry).map_err(|said| said.title),
            _ => run(&app, action, entry).map_err(|said| said.title),
        }
    }

    fn confirm(&self, owner: Handle, question: Question, then: Box<dyn FnOnce()>) {
        edit::confirm(owner, question, then);
    }
}

/// Changes what history knows about an entry, if it is still there.
pub(super) fn update(app: &App, new: Entry) {
    app.history.jobs().run(move |history| {
        let key = path_key(&new.path);
        if let Some(old) = history.entries().into_iter().find(|entry| path_key(&entry.path) == key) {
            let Entry { upload_url, upload_provider, upload_error, .. } = new;
            history.update(Entry { upload_url, upload_provider, upload_error, ..Entry::clone(&old) });
        }
    });
}

/// `after_upload` as a message and in history.
pub(super) fn tell_upload(app: &App, entry: &Entry, how: Upload) {
    let (said, new) = after_upload(entry, how, &app.texts.borrow());
    if let Some(new) = new {
        update(app, new);
    }
    say(app, said, Some(Path::new(&entry.path)));
}
