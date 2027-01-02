//! The small windows in the app: text that was read, the first start, what is new, how it works and making smaller.

use super::*;
use oddsnap_desktop::SystemFonts;
use oddsnap_core::file_name;
use oddsnap_extras::{Step, ToTranslate};
use oddsnap_languages::content_code;
use oddsnap_pages::{words, Concern, Setting};
use oddsnap_panels::{
    demo_time, how_it_works, is_due, pressed_step, ready_text, Demo, Event, News, NewsWish, Note, Panel, Reading, ReadingWish, Seen, Setup,
    SetupWish, Smaller, SmallerWish, View, LOOP_STARTS,
};
use oddsnap_recording::captions::LettersOf;
use oddsnap_recording::export;
use oddsnap_recording::timeline::Timeline;
use crate::settings_window as window;
use oddsnap_uploads::client::Internet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const READING: &str = "reading";
const SETUP: &str = "setup";
const NEWS: &str = "news";
const HOW: &str = "how";
const SMALLER: &str = "smaller";

/// A new picture of the demo.
const FRAME: f64 = 1.0 / 30.0;

/// False when Windows cannot show it.
fn open(app: &App, id: &'static str, panel: Rc<dyn Panel>) -> bool {
    let start = window::Small {
        id,
        panel,
        is_right_to_left: app.texts.borrow().language.right_to_left,
        press_keys: app.text(words::PRESS_KEYS),
        scale: f64::from(app.settings.borrow().ui_scale),
        dark: None,
    };
    // Another one of it has something else in it.
    window::close_small(id);
    window::open_panel(start).inspect_err(|why| app.log.error(&format!("{id}.open: {why}"))).is_ok()
}

/// The language or the size for everything is another one.
pub(super) fn restyle(app: &App) {
    window::restyle_all(app.texts.borrow().language.right_to_left, &app.text(words::PRESS_KEYS), f64::from(app.settings.borrow().ui_scale));
    crate::drawn::pane_window::restyle_all(app.settings.borrow().ui_scale);
    edit::restyle_pins(app);
    crate::drawn::recent::follow();
}

/// The windows that are open, for what comes from other threads. With a number, because an older one can be meant.
macro_rules! kept {
    ($name:ident, $type:ty) => {
        thread_local! {
            static $name: RefCell<Option<Rc<$type>>> = const { RefCell::new(None) };
        }
    };
}

fn next_number() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

kept!(OPEN_READING, ReadingWindow);

struct ReadingWindow {
    app: Rc<App>,
    number: u64,
    reading: RefCell<Reading>,
    began: Instant,
    stop: RefCell<Option<Stop>>,
}

pub(super) fn show_text(app: &Rc<App>, text: String) {
    let language = app.settings.borrow().language.clone();
    let reading = Reading::new(text, &app.values.borrow(), content_code(&language, &this_pc::language()));
    let shown = Rc::new(ReadingWindow {
        app: app.clone(),
        number: next_number(),
        reading: RefCell::new(reading),
        began: Instant::now(),
        stop: RefCell::default(),
    });
    OPEN_READING.set(Some(shown.clone()));
    if !open(app, READING, shown) {
        OPEN_READING.take();
    }
}

impl ReadingWindow {
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn stop(&self) {
        if let Some(stop) = self.stop.take() {
            stop.cancel();
        }
    }

    fn progress(&self, run: u64, step: Step) {
        self.reading.borrow_mut().progress(run, step, self.now());
        window::refresh_small(READING);
    }

    fn act(&self, wish: ReadingWish) {
        let app = &self.app;
        match wish {
            ReadingWish::Copy { text, is_translation } => {
                match app.copy_text(&text) {
                    Ok(()) => {
                        app.sounds.play(Heard::Text);
                        let title = app.text(if is_translation { "Copied translation" } else { "Copied" });
                        app.show_quietly(Message { title, body: short(&text, 80), ..Default::default() });
                    }
                    Err(why) => app.show(Message { kind: Kind::Error, title: app.text("Copy failed"), body: why, ..Default::default() }),
                }
            }
            ReadingWish::Tell(title, text) => app.show_quietly(Message { title: app.text(title), body: app.text(text), ..Default::default() }),
            ReadingWish::Translate { run, text, from, to, engine } => {
                self.stop();
                let google_key = app.values.borrow().secret("GoogleTranslateApiKey", &ThisUser).unwrap_or_default();
                let what = ToTranslate { text, from: from.into(), to: to.into(), reads: to.into(), engine, google_key };
                let number = self.number;
                let started = app.extras.translate(what, move |step| {
                    run_here(move |_| {
                        let shown = OPEN_READING.with_borrow(Clone::clone).filter(|shown| shown.number == number);
                        if let Some(shown) = shown {
                            shown.progress(run, step);
                        }
                    });
                });
                match started {
                    Ok(stop) => drop(self.stop.replace(Some(stop))),
                    Err(why) => self.progress(run, Step::Failed(app.text(why))),
                }
            }
            ReadingWish::Stop => self.stop(),
            ReadingWish::Set(key, value) => {
                if !set(app, key, value) {
                    self.reading.borrow_mut().not_saved(key, &app.values.borrow(), &app.texts.borrow());
                }
            }
            ReadingWish::Close => {
                self.stop();
                OPEN_READING.take();
                window::close_small(READING);
            }
        }
    }
}

impl Panel for ReadingWindow {
    fn view(&self) -> View {
        self.reading.borrow().view(&self.app.texts.borrow(), self.now())
    }

    fn event(&self, id: &str, event: Event) {
        let wishes = self.reading.borrow_mut().event(id, event, &self.app.texts.borrow());
        wishes.into_iter().for_each(|wish| self.act(wish));
    }

    fn changes_in(&self, _: f64) -> Option<f64> {
        self.reading.borrow().changes_in()
    }
}

/// One setting, at once and everywhere. False when it could not be saved.
fn set(app: &App, key: &str, value: Value) -> bool {
    let mut new = app.values.borrow().clone();
    !new.set(key, value) || settings::replace(app, new)
}

/// The pictures of the demo.
struct Moving {
    app: Rc<App>,
    wallpaper: Option<Image>,
    demo: RefCell<Demo>,
    fonts: RefCell<SystemFonts>,
}

impl Moving {
    fn new(app: &Rc<App>) -> Self {
        let wallpaper = oddsnap_pictures::open::read(include_bytes!("../../../../src/OddSnap/Assets/wallpaper.png")).ok();
        Self { app: app.clone(), wallpaper, demo: RefCell::default(), fonts: RefCell::default() }
    }

    fn moves(&self) -> bool {
        self.app.settings.borrow().animations && !screen::reduces_motion()
    }

    fn draw(&self, width: i32, time: f64) -> Option<Image> {
        let keys = self.app.shortcut("rect").unwrap_or_else(|| "Alt+`".into());
        let keys: Vec<&str> = keys.split('+').filter(|key| !key.is_empty()).collect();
        let (look, texts) = (screen::look(1.0), self.app.texts.borrow().clone());
        Some(self.demo.borrow_mut().draw(width, time, &keys, &look, &texts, self.wallpaper.as_ref()?, &mut *self.fonts.borrow_mut()))
    }
}

struct SetupWindow {
    app: Rc<App>,
    setup: RefCell<Setup>,
    moving: Moving,
    began: Instant,
    /// That the end of it could not be saved.
    was_told: Cell<bool>,
}

/// Before anything else works, so the shortcuts are the ones that the user wants. False when it cannot be shown.
pub(super) fn set_up(app: &Rc<App>) -> bool {
    let shown = SetupWindow { app: app.clone(), setup: RefCell::default(), moving: Moving::new(app), began: Instant::now(), was_told: Cell::new(false) };
    app.is_new.set(open(app, SETUP, Rc::new(shown)));
    app.is_new.get()
}

impl SetupWindow {
    fn seconds(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn act(&self, wish: SetupWish) {
        let app = &self.app;
        match wish {
            SetupWish::Set(key, value) => {
                set(app, key, value);
            }
            SetupWish::Shortcut(tool, modifiers, key) => ask_shortcut(app, tool, modifiers, key),
            SetupWish::ChooseFolder => {
                let old = app.values.borrow().text("SaveDirectory").to_owned();
                match window::choose_folder(SETUP, &old) {
                    Ok(Some(folder)) => {
                        set(app, "SaveDirectory", folder.into());
                    }
                    Ok(None) => {}
                    Err(why) => app.log.error(&format!("setup.folder: {why}")),
                }
            }
            SetupWish::Finish(opens_settings) => {
                // Without that it would come back at the next start. The user was told why, and can still close it.
                if !set(app, "HasCompletedSetup", true.into()) && !self.was_told.replace(true) {
                    return;
                }
                window::close_small(SETUP);
                app.is_new.set(false);
                started(app, true);
                let asked = app.asked_first.take();
                if opens_settings {
                    settings::open(app, None);
                } else if let Some(asked) = asked {
                    super::do_asked(app, &asked);
                }
            }
        }
    }
}

/// With the questions that it needs, in the window of the setup.
fn ask_shortcut(app: &Rc<App>, tool: &'static str, modifiers: u32, key: u32) {
    let concerns = app.values.borrow().concerns(tool, modifiers, key);
    let texts = app.texts.borrow().clone();
    let questions: Result<Vec<_>, _> = concerns.iter().map(|concern| concern.question(modifiers, key, &texts)).collect();
    match questions {
        Err((title, text)) => app.show(Message { kind: Kind::Warning, title: app.text(title), body: app.text(text), ..Default::default() }),
        Ok(questions) => {
            let app = app.clone();
            window::ask_in(SETUP, questions, false, move || {
                let mut new = app.values.borrow().clone();
                for concern in &concerns {
                    if let Concern::UsedBy(other, _) = concern {
                        new.set_shortcut(other, 0, 0);
                    }
                }
                if new.write(Setting::Shortcut(tool), Value::from(vec![modifiers, key])) {
                    settings::replace(&app, new);
                }
                window::refresh_small(SETUP);
            });
        }
    }
}

impl Panel for SetupWindow {
    fn view(&self) -> View {
        self.setup.borrow().view(&self.app.values.borrow(), &self.app.texts.borrow(), self.seconds(), self.moving.moves())
    }

    fn event(&self, id: &str, event: Event) {
        let wish = self.setup.borrow_mut().event(id, event, self.seconds());
        if let Some(wish) = wish {
            self.act(wish);
        }
    }

    fn picture(&self, width: i32, _: f64) -> Option<Image> {
        self.moving.draw(width, self.setup.borrow().demo_time(self.seconds(), self.moving.moves()))
    }

    fn changes_in(&self, _: f64) -> Option<f64> {
        (self.setup.borrow().shows_demo() && self.moving.moves()).then_some(FRAME)
    }
}

struct HowWindow {
    moving: Moving,
    began: Instant,
    /// The seconds at which the demo started.
    start: Cell<f64>,
}

pub(super) fn show_how(app: &Rc<App>) {
    open(app, HOW, Rc::new(HowWindow { moving: Moving::new(app), began: Instant::now(), start: Cell::default() }));
}

impl HowWindow {
    fn time(&self) -> f64 {
        demo_time(self.began.elapsed().as_secs_f64() - self.start.get(), self.moving.moves())
    }
}

impl Panel for HowWindow {
    fn view(&self) -> View {
        how_it_works(&self.moving.app.texts.borrow(), self.time())
    }

    fn event(&self, id: &str, event: Event) {
        if let Some(step) = pressed_step(id) {
            self.start.set(self.began.elapsed().as_secs_f64() - LOOP_STARTS[step]);
        } else if event == Event::Closing || (id, &event) == ("done", &Event::Pressed) {
            window::close_small(HOW);
        }
    }

    fn picture(&self, width: i32, _: f64) -> Option<Image> {
        self.moving.draw(width, self.time())
    }

    fn changes_in(&self, _: f64) -> Option<f64> {
        self.moving.moves().then_some(FRAME)
    }
}

/// After the setup, or at once when that is done already.
pub(super) fn started(app: &Rc<App>, is_new_here: bool) {
    if !app.made_up {
        updates::look_soon(app);
    }
    app.tray.borrow().add();
    let all_shortcuts_work = take_shortcuts(app);
    let version = updates::version(&app.program);
    let due = {
        let values = app.values.borrow();
        match crate::program::IS_RELEASED {
            true => is_due(values.text("LastNewsSeen"), &version, values.is_on("ShowNewsAfterUpdate"), is_new_here, this_pc::has_game()),
            false => Seen::Yes,
        }
    };
    match due {
        Seen::Remember => {
            set(app, "LastNewsSeen", version.into());
        }
        Seen::No => {
            let (names, log) = (app.program.names.clone(), app.log.clone());
            std::thread::spawn(move || match oddsnap_setup::load_notes(&Internet, &names, &version) {
                Ok(notes) => run_here(move |app| show_news(app, version, notes)),
                // No internet, or GitHub is busy. The next start tries again.
                Err(why) => log.warning(&format!("whats-new.load: {why:?}")),
            });
            // Windows would put the other one in the same corner.
            return;
        }
        Seen::Yes | Seen::Later => {}
    }
    if all_shortcuts_work && app.values.borrow().is_on("ShowReadyNotification") {
        let text = ready_text(&app.values.borrow(), &app.texts.borrow());
        app.tray.borrow().tell(&app.text("OddSnap ready"), &text);
    }
}

struct NewsWindow {
    app: Rc<App>,
    news: News,
}

fn show_news(app: &Rc<App>, version: String, notes: Vec<oddsnap_setup::Note>) {
    if this_pc::has_game() {
        return;
    }
    set(app, "LastNewsSeen", version.into());
    let notes: Vec<Note> = notes.into_iter().map(|note| Note { text: note.text, label: note.label, is_heading: note.is_heading }).collect();
    if !notes.is_empty() {
        open(app, NEWS, Rc::new(NewsWindow { app: app.clone(), news: News(notes) }));
    }
}

impl Panel for NewsWindow {
    fn view(&self) -> View {
        self.news.view(&self.app.texts.borrow())
    }

    fn event(&self, id: &str, event: Event) {
        let Some(wish) = self.news.event(id, event) else { return };
        match wish {
            NewsWish::Open(page) => {
                upload::open_site(&self.app, page);
                return;
            }
            NewsWish::OpenAndClose(page) => {
                upload::open_site(&self.app, page);
            }
            NewsWish::Never => {
                set(&self.app, "ShowNewsAfterUpdate", false.into());
            }
            NewsWish::Close => {}
        }
        window::close_small(NEWS);
    }
}

kept!(OPEN_SMALLER, SmallerWindow);

struct SmallerWindow {
    app: Rc<App>,
    number: u64,
    path: PathBuf,
    is_recording: bool,
    smaller: RefCell<Smaller>,
    cancel: Arc<AtomicBool>,
}

/// Asks how large it may be, and saves a smaller copy.
pub(super) fn make_smaller(app: &Rc<App>, path: PathBuf) {
    let is_recording = oddsnap_pictures::save::format_of(&path).is_none();
    if is_recording && app.ffmpeg.find().is_none() {
        return extras::tell_no_ffmpeg(app, "Editing recordings needs FFmpeg", "It is free and only has to be installed once.");
    }
    let Ok(file) = path.metadata() else { return };
    let shown = Rc::new(SmallerWindow {
        app: app.clone(),
        number: next_number(),
        path,
        is_recording,
        smaller: RefCell::new(Smaller::new(file.len(), is_recording, app.texts.borrow().language.decimal)),
        cancel: Arc::default(),
    });
    if let Some(old) = OPEN_SMALLER.replace(Some(shown.clone())) {
        old.cancel.store(true, Ordering::Relaxed);
    }
    if !open(app, SMALLER, shown) {
        OPEN_SMALLER.take();
    }
}

impl SmallerWindow {
    fn save(&self, limit: u64) {
        let (path, is_recording, cancel, ffmpeg) = (self.path.clone(), self.is_recording, self.cancel.clone(), self.app.ffmpeg.clone());
        let number = self.number;
        let tell = move |news: Result<f64, Result<PathBuf, String>>| {
            run_here(move |_| {
                if let Some(shown) = OPEN_SMALLER.with_borrow(Clone::clone).filter(|shown| shown.number == number) {
                    shown.news(news);
                }
            });
        };
        self.app.work(move || {
            let mut percent = 0;
            let made = if is_recording {
                shrink_recording(&ffmpeg, &path, limit, &cancel, &mut |done| {
                    if std::mem::replace(&mut percent, (done * 100.0) as u32) != (done * 100.0) as u32 {
                        tell(Ok(done));
                    }
                })
            } else {
                shrink_picture(&path, limit, &cancel)
            };
            if !cancel.load(Ordering::Relaxed) {
                tell(Err(made));
            }
        });
    }

    fn news(&self, news: Result<f64, Result<PathBuf, String>>) {
        match news {
            Ok(done) => self.smaller.borrow_mut().progress(done, &self.app.texts.borrow()),
            Err(Err(why)) => {
                self.app.log.warning(&format!("shrink: {why}"));
                self.smaller.borrow_mut().failed(self.app.text(&why));
            }
            Err(Ok(path)) => {
                self.close();
                return if self.is_recording { added_recording(&self.app, &path) } else { added_picture(&self.app, path) };
            }
        }
        window::refresh_small(SMALLER);
    }

    fn close(&self) {
        OPEN_SMALLER.take();
        window::close_small(SMALLER);
    }
}

impl Panel for SmallerWindow {
    fn view(&self) -> View {
        self.smaller.borrow().view(&self.app.texts.borrow())
    }

    fn event(&self, id: &str, event: Event) {
        let wish = self.smaller.borrow_mut().event(id, event, &self.app.texts.borrow());
        match wish {
            Some(SmallerWish::Save(limit)) => self.save(limit),
            Some(SmallerWish::Close) => {
                self.cancel.store(true, Ordering::Relaxed);
                self.close();
            }
            None => {}
        }
    }
}

fn shrink_picture(path: &Path, limit: u64, cancel: &AtomicBool) -> Result<PathBuf, String> {
    let picture = oddsnap_pictures::open::file(path).map_err(|why| why.to_string())?;
    let (bytes, format) = oddsnap_pictures::smaller::fit(&picture, limit).ok_or("this picture cannot be saved in the chosen format")?;
    let to = export::small_name(&path.with_extension(format.ending()));
    if !cancel.load(Ordering::Relaxed) {
        file_name::write(&to, &bytes).map_err(|why| why.to_string())?;
    }
    Ok(to)
}

fn shrink_recording(ffmpeg: &Finder, path: &Path, limit: u64, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<PathBuf, String> {
    let ffmpeg = ffmpeg.find().ok_or("Editing recordings needs FFmpeg")?;
    let info = export::read(&ffmpeg, path).ok_or("OddSnap could not open this recording.")?;
    let plan = export::Plan { timeline: Timeline::whole(info.duration), captions: Vec::new(), max_bytes: Some(limit) };
    let to = export::small_name(path);
    export::export(&ffmpeg, path, &to, &plan, &mut LettersOf(&mut SystemFonts::default()), progress, cancel).map_err(|why| why.to_string())?;
    Ok(to)
}

fn added_picture(app: &Rc<App>, path: PathBuf) {
    let Ok(picture) = oddsnap_pictures::open::file(&path) else { return };
    if app.settings.borrow().history {
        keep::track(&app.history.jobs(), &app.log, &path, (picture.width, picture.height), Captured::Image, None);
    }
    let settings = app.settings.borrow().clone();
    app.sounds.play(Heard::Capture);
    if let Some(window) = preview::show(Rc::new(picture), &settings, false) {
        preview::saved(window, Some(path));
    }
}

pub(super) fn added_recording(app: &App, path: &Path) {
    if app.settings.borrow().history {
        record::track(app, path);
    }
    let size = path.metadata().map_or(0, |file| file.len());
    let body = format!("{} \u{b7} {}", path.file_name().unwrap_or_default().to_string_lossy(), oddsnap_panels::size_text(size, app.texts.borrow().language.decimal));
    app.sounds.play(Heard::Capture);
    app.show_quietly_with(Message { title: app.text("Recording saved"), body, ..Default::default() }, path);
}

/// Before the program ends.
pub(super) fn close_all() {
    if let Some(open) = OPEN_SMALLER.take() {
        open.cancel.store(true, Ordering::Relaxed);
    }
    if let Some(open) = OPEN_READING.take() {
        open.stop();
    }
    [READING, SETUP, NEWS, HOW, SMALLER].into_iter().for_each(window::close_small);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_gets_a_smaller_copy_beside_it() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-smaller-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut n = 1u32;
        let mut noise = || {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            n | 0xFF00_0000
        };
        let image = Image { pixels: (0..300 * 200).map(|_| noise()).collect(), width: 300, height: 200 };
        let path = folder.join("a.png");
        std::fs::write(&path, image.png().unwrap()).unwrap();
        let made = shrink_picture(&path, 30_000, &AtomicBool::new(false)).unwrap();
        assert_eq!(made.file_name().unwrap(), "a-small.jpg");
        assert!(made.metadata().unwrap().len() <= 30_000 && path.exists());
        // One that is not wanted any more is not written.
        let other = shrink_picture(&path, 20_000, &AtomicBool::new(true)).unwrap();
        assert!(!other.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
