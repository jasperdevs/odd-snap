//! All of it together, as the app uses it.

use crate::dependencies::{self, UpdateState};
use crate::jobs::{Job, Jobs, News, DOUBLE_CLICK};
use crate::python::Installer;
use crate::rows::{self, Action, Looked};
use crate::talk::Talks;
use crate::threads::Threads;
use crate::translators::{Argos, Local, ARGOS_MISSING, LOCAL_MISSING};
use crate::winget::{self, What};
use crate::{captions, ffmpeg, google, lock, other, Computer, Engine, Error, Event, Here, Installed, Kind, Log, Message, Progress, Result, Tell};
use oddsnap_pages::ButtonState;
use oddsnap_recording::install::{DOWNLOAD_PAGE, PACKAGE};
use oddsnap_recording::speech::Model;
use oddsnap_uploads::{Client, Stop, Translate};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const LONGEST_CHECK: Duration = Duration::from_secs(60);
const PYTHON_PAGE: &str = if cfg!(windows) { "https://www.python.org/downloads/windows/" } else { "https://www.python.org/downloads/" };
const PYTHON_STORE_PAGE: &str = "https://apps.microsoft.com/detail/9pnrbtzxmb4z";
const RUNS_ALREADY: &str = "That setup is already running in the background.";

pub type FindFfmpeg = dyn Fn() -> Option<PathBuf> + Send + Sync;

/// What this needs from the app.
pub struct Parts {
    /// The folder of the settings.
    pub data: PathBuf,
    /// The one of the system for what is only needed for a while.
    pub temporary: PathBuf,
    /// Where FFmpeg is. From the `Finder` of recordings, which looks again when it is gone. Can wait for the disk.
    pub find_ffmpeg: Arc<FindFfmpeg>,
    /// `System` is the real one.
    pub programs: Arc<dyn Talks>,
    /// `ThisComputer` is the real one.
    pub computer: Arc<dyn Computer>,
    pub client: Arc<dyn Client + Send + Sync>,
    /// Into the language that is set now.
    pub translate: Arc<Translate>,
    /// Called on any thread, also on the one that calls something here.
    pub tell: Tell,
}

/// The page of the settings that is open. Only what it shows is looked up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Also when the settings are closed.
    #[default]
    Other,
    Recording,
    Translation,
    About,
}

pub(crate) struct FfmpegInstall {
    pub progress: Progress,
    is_update: bool,
    started: Instant,
    stop: Stop,
}

impl FfmpegInstall {
    /// Stopping an update while the old version is being replaced could leave none at all.
    pub fn can_cancel(&self) -> bool {
        !(self.is_update && self.progress.is_replacing)
    }
}

#[derive(Default)]
pub(crate) struct About {
    pub ffmpeg: Looked,
    pub python: Looked,
    pub is_checking: bool,
    /// Whether it was looked for updates.
    is_checked: bool,
    /// Only the last lookup counts.
    round: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EngineState {
    /// Nothing until it is known.
    pub is_installed: Option<bool>,
    pub has_failed: bool,
}

#[derive(Default)]
pub(crate) struct Speech {
    pub is_loading: bool,
    /// Once the download has begun.
    pub percent: Option<u32>,
    pub has_failed: bool,
}

#[derive(Default)]
pub(crate) struct State {
    page: Page,
    pub ffmpeg_install: Option<FfmpegInstall>,
    has_ffmpeg: Option<bool>,
    pub about: About,
    local: EngineState,
    argos: EngineState,
    pub speech: Speech,
}

impl State {
    fn engine(&mut self, engine: Engine) -> &mut EngineState {
        if engine == Engine::Argos { &mut self.argos } else { &mut self.local }
    }
}

struct Inner {
    here: Arc<Here>,
    data: PathBuf,
    find_ffmpeg: Arc<FindFfmpeg>,
    client: Arc<dyn Client + Send + Sync>,
    threads: Threads,
    jobs: Jobs,
    python: Arc<Installer>,
    local: Local,
    argos: Argos,
    state: Mutex<State>,
}

#[derive(Clone)]
pub struct Extras(Arc<Inner>);

/// A text to translate.
#[derive(Clone)]
pub struct ToTranslate {
    pub text: String,
    /// From the settings or the lists. See `source_language`.
    pub from: String,
    pub to: String,
    /// The language of the user, for when none was chosen: `oddsnap_languages::content_code`.
    pub reads: String,
    pub engine: Engine,
    pub google_key: String,
}

/// How far a translation is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// "Checking translation setup..." is what the C# app shows.
    Checking,
    /// Now `busy_text` goes on until the end.
    Translating,
    Done(String),
    /// Translated, with "Error: " before it.
    Failed(String),
    /// "Translation canceled." when the user did it.
    Stopped,
}

impl Extras {
    /// Reads how the last jobs ended, and starts nothing.
    pub fn new(parts: Parts) -> Self {
        let Parts { data, temporary, find_ffmpeg, programs, computer, client, translate, tell } = parts;
        let here = Arc::new(Here { programs, computer, translate: translate.clone(), temporary, tell: tell.clone() });
        let python = Arc::new(Installer::default());
        let threads = Threads::default();
        Self(Arc::new_cyclic(|this: &Weak<Inner>| {
            let this = this.clone();
            let jobs = Jobs::new(&data, translate, threads.clone(), move |news| match news {
                News::Changed(_) => tell(Event::Changed),
                News::Message(message) => tell(Event::Message(message)),
                News::Log(log) => tell(Event::Log(log)),
                News::Ended(_) => {
                    if let Some(this) = this.upgrade() {
                        // Also after others, because stickers and translation can install Python.
                        Extras(this).look_again(true);
                    }
                }
            });
            Inner {
                local: Local::new(here.clone(), python.clone(), &data),
                argos: Argos::new(here.clone(), python.clone(), &data),
                here, data, find_ffmpeg, client, threads, jobs, python,
                state: Mutex::default(),
            }
        }))
    }

    /// For installs of others, such as the parts of stickers. They end with the app too.
    pub fn jobs(&self) -> &Jobs {
        &self.0.jobs
    }

    /// Stops everything, and waits for it no longer than this. Then the app can end.
    pub fn close(&self, longest: Duration) {
        let end = Instant::now() + longest;
        let (done, all_done) = channel::<()>();
        for engine in [Engine::Local, Engine::Argos] {
            let (this, done) = (self.clone(), done.clone());
            std::thread::spawn(move || {
                match engine {
                    Engine::Argos => this.0.argos.close(),
                    _ => this.0.local.close(),
                }
                drop(done);
            });
        }
        drop(done);
        self.0.threads.close(longest);
        let _ = all_done.recv_timeout(end.saturating_duration_since(Instant::now()));
    }

    /// The text for `Row::live`. Nothing leaves the description, also for names that are not from here.
    pub fn live(&self, name: &str) -> Option<String> {
        let translate = &*self.0.here.translate;
        let state = lock(&self.0.state);
        match name {
            "ffmpeg-install" => state.ffmpeg_install.as_ref().map(|install| install.progress.describe(translate)),
            "speech-model" => rows::speech(&state, translate),
            "ffmpeg" => Some(rows::ffmpeg(&state, translate).text),
            "python" => Some(self.python_row(&state).text),
            "local-translation" => Some(self.translator_row(&state.local, Engine::Local).0),
            "argos" => Some(self.translator_row(&state.argos, Engine::Argos).0),
            _ => None,
        }
    }

    /// Nothing for buttons that are not from here.
    pub fn button(&self, action: &str) -> Option<ButtonState> {
        let state = lock(&self.0.state);
        let of = |row: rows::Row| ButtonState { label: row.action as usize, enabled: row.enabled, about: String::new() };
        Some(match action {
            "install-ffmpeg" => match &state.ffmpeg_install {
                Some(install) => ButtonState { label: 1, enabled: install.can_cancel(), about: String::new() },
                None => ButtonState::default(),
            },
            "ffmpeg" => of(rows::ffmpeg(&state, &*self.0.here.translate)),
            "python" => of(self.python_row(&state)),
            "install-local-translation" => self.translator_row(&state.local, Engine::Local).1,
            "install-argos" => self.translator_row(&state.argos, Engine::Argos).1,
            _ => return None,
        })
    }

    fn python_row(&self, state: &State) -> rows::Row {
        rows::python(state, &self.0.jobs, self.0.python.can_cancel(), &*self.0.here.translate)
    }

    fn translator_row(&self, state: &EngineState, engine: Engine) -> (String, ButtonState) {
        let (jobs, key) = (&self.0.jobs, rows::key(engine));
        rows::translator(state, jobs.snapshot(key).as_ref(), jobs.can_cancel(key), &*self.0.here.translate)
    }

    /// Does what the button says now, after its questions. False for buttons that are not from here.
    pub fn act(&self, action: &str) -> bool {
        match action {
            "install-ffmpeg" => {
                if !self.cancel_ffmpeg() {
                    self.install_ffmpeg();
                }
            }
            "ffmpeg" => {
                let row = rows::ffmpeg(&lock(&self.0.state), &*self.0.here.translate);
                let looked = lock(&self.0.state).about.ffmpeg.clone();
                match (row.action, looked) {
                    _ if !row.enabled => {}
                    (Action::Checking, _) => {}
                    (Action::Update, Looked::Found(Some(Installed { package: Some(package), .. }), _)) => self.change_ffmpeg(Some(package)),
                    // A copy that was put there by hand can only be replaced by hand.
                    (Action::Update, _) => self.tell(Event::OpenWeb(DOWNLOAD_PAGE)),
                    (Action::Install, _) => self.install_ffmpeg(),
                    (Action::Check, _) => self.look_again(true),
                    (Action::Cancel, _) => {
                        self.cancel_ffmpeg();
                    }
                }
            }
            "python" => {
                let row = self.python_row(&lock(&self.0.state));
                let looked = lock(&self.0.state).about.python.clone();
                match (row.action, looked) {
                    _ if !row.enabled => {}
                    (Action::Checking, _) => {}
                    (Action::Update, Looked::Found(Some(python), _)) if python.package.is_some() => self.change_python(Some(python)),
                    (Action::Update, looked) => self.tell(Event::OpenWeb(python_page(&looked))),
                    (Action::Install, _) => self.change_python(None),
                    (Action::Check, _) => self.look_again(true),
                    (Action::Cancel, _) => {
                        self.0.jobs.cancel(rows::PYTHON);
                        self.changed();
                    }
                }
            }
            "install-local-translation" => self.change_translator(Engine::Local),
            "install-argos" => self.change_translator(Engine::Argos),
            _ => return false,
        }
        true
    }

    /// Where the title of "ffmpeg" or "python" leads.
    pub fn page(&self, name: &str) -> Option<&'static str> {
        match name {
            "ffmpeg" => Some(DOWNLOAD_PAGE),
            "python" => Some(python_page(&lock(&self.0.state).about.python)),
            _ => None,
        }
    }

    /// Tell it whenever another page of the settings opens, and when they close.
    pub fn opened(&self, page: Page) {
        lock(&self.0.state).page = page;
        match page {
            Page::Other => {}
            Page::Recording => self.look_for_ffmpeg(),
            Page::Translation => self.look_for_translators(),
            Page::About => self.look_again(false),
        }
    }

    /// For the row "FFmpeg is not installed". Nothing until `opened(Page::Recording)` has looked.
    pub fn has_ffmpeg(&self) -> Option<bool> {
        lock(&self.0.state).has_ffmpeg
    }

    pub fn is_installing_ffmpeg(&self) -> bool {
        lock(&self.0.state).ffmpeg_install.is_some()
    }

    fn tell(&self, event: Event) {
        (self.0.here.tell)(event);
    }

    fn changed(&self) {
        self.tell(Event::Changed);
    }

    fn log(&self, about: &'static str, error: &Error) {
        self.tell(Event::Log(Log { is_error: true, about, text: error.to_string() }));
    }

    fn start(&self, stop: &Stop, work: impl FnOnce(&Self) + Send + 'static) -> bool {
        let this = self.clone();
        self.0.threads.start(stop, move || work(&this))
    }

    fn look_for_ffmpeg(&self) {
        self.start(&Stop::default(), |this| {
            let found = Some((this.0.find_ffmpeg)().is_some());
            if std::mem::replace(&mut lock(&this.0.state).has_ffmpeg, found) != found {
                this.changed();
            }
        });
    }

    /// Looks for FFmpeg and Python, if they are shown.
    fn look_again(&self, for_updates: bool) {
        let mut state = lock(&self.0.state);
        if for_updates {
            state.about.is_checked = false;
        }
        if state.page != Page::About {
            return;
        }
        let for_updates = !state.about.is_checked;
        state.about.round += 1;
        state.about.is_checking = for_updates;
        let round = state.about.round;
        drop(state);
        self.changed();
        self.start(&Stop::default(), move |this| this.look(round, for_updates));
    }

    fn look(&self, round: u64, for_updates: bool) {
        let here = &*self.0.here;
        let stop = Stop::default().until(Instant::now() + LONGEST_CHECK);
        // False when someone looks again already.
        let set = |change: &dyn Fn(&mut About)| {
            let mut state = lock(&self.0.state);
            let is_last = state.about.round == round;
            if is_last {
                change(&mut state.about);
            }
            drop(state);
            if is_last {
                self.changed();
            }
            is_last
        };
        let (ffmpeg, python) = both(|| dependencies::ffmpeg(here, &*self.0.find_ffmpeg, &stop), || dependencies::python(here, &stop));
        let (ffmpeg, python) = match (ffmpeg, python) {
            (Ok(ffmpeg), Ok(python)) => (ffmpeg, python),
            (ffmpeg, python) => {
                for error in [ffmpeg.err(), python.err()].into_iter().flatten() {
                    self.log("settings.dependencies", &error);
                }
                set(&|about| (about.ffmpeg, about.python, about.is_checking) = (Looked::Failed, Looked::Failed, false));
                return;
            }
        };
        let show = |about: &mut About| {
            // What is known about updates stays until it is looked up again.
            let before = |looked: &Looked| if let Looked::Found(_, state) = looked { *state } else { UpdateState::Unknown };
            about.ffmpeg = Looked::Found(ffmpeg.clone(), before(&about.ffmpeg));
            about.python = Looked::Found(python.clone(), before(&about.python));
        };
        if !set(&show) || !for_updates {
            return;
        }
        let (of_ffmpeg, of_python) = both(
            || ffmpeg.as_ref().map_or(UpdateState::Unknown, |found| dependencies::check_ffmpeg(here, found, &stop)),
            || python.as_ref().map_or(UpdateState::Unknown, |found| dependencies::check_python(here, found, &stop)),
        );
        set(&|about| {
            about.ffmpeg = Looked::Found(ffmpeg.clone(), of_ffmpeg);
            about.python = Looked::Found(python.clone(), of_python);
            (about.is_checking, about.is_checked) = (false, true);
        });
    }

    /// Installs it and tells how it went. Does nothing when it is busy with that.
    pub fn install_ffmpeg(&self) {
        self.change_ffmpeg(None);
    }

    /// False when there is nothing to stop.
    fn cancel_ffmpeg(&self) -> bool {
        let state = lock(&self.0.state);
        let Some(install) = &state.ffmpeg_install else { return false };
        // Cancel takes the place of Install, so the second half of a double-click lands on it.
        let stop = (install.can_cancel() && install.started.elapsed() >= DOUBLE_CLICK).then(|| install.stop.clone());
        drop(state);
        if let Some(stop) = stop {
            stop.cancel();
        }
        true
    }

    /// `update` is the package it was installed as, which is not always the one OddSnap installs.
    fn change_ffmpeg(&self, update: Option<String>) {
        let stop = Stop::default();
        let mut state = lock(&self.0.state);
        if state.ffmpeg_install.is_some() {
            return;
        }
        state.ffmpeg_install = Some(FfmpegInstall { progress: Progress::default(), is_update: update.is_some(), started: Instant::now(), stop: stop.clone() });
        drop(state);
        self.changed();
        if !self.start(&stop.clone(), move |this| this.run_ffmpeg(update.as_deref(), &stop)) {
            lock(&self.0.state).ffmpeg_install = None;
        }
    }

    fn run_ffmpeg(&self, update: Option<&str>, stop: &Stop) {
        let here = &*self.0.here;
        let is_in_use = || update.is_some() && dependencies::is_ffmpeg_in_use(here, &*self.0.find_ffmpeg);
        let in_use = || self.tell(Event::Message(Message::new("FFmpeg is in use", "Another app is using it right now. Update it when that is done.")));
        if is_in_use() {
            lock(&self.0.state).ffmpeg_install = None;
            self.changed();
            in_use();
            return;
        }
        let title = if update.is_none() { "Installing FFmpeg" } else { "Updating FFmpeg" };
        self.tell(Event::Message(Message::new(title, "This can take a minute. You can keep working.")));
        let mut report = |progress| {
            if let Some(install) = &mut lock(&self.0.state).ffmpeg_install {
                install.progress = progress;
            }
            self.changed();
        };
        let is_windows = here.computer.kind() == Kind::Windows;
        let ran = if is_windows {
            winget::run(here, update.map_or(What::Install(PACKAGE, None), What::Update), &mut report, stop)
        } else {
            ffmpeg::run(here, &*self.0.client, &self.0.data, &mut report, stop)
        };
        // winget can fail although FFmpeg is there afterwards.
        let is_done = ran.as_ref().is_ok_and(|ran| update.is_none() || ran.code == 0) && (self.0.find_ffmpeg)().is_some();
        lock(&self.0.state).ffmpeg_install = None;
        self.changed();
        self.look_for_ffmpeg();
        self.look_again(true);
        let ran = match ran {
            _ if is_done => {
                let text = if update.is_none() { "You can record MP4, WebM and MKV now." } else { "It is up to date." };
                self.tell(Event::Message(Message::new("FFmpeg is ready", text)));
                return;
            }
            Err(_) => return,
            Ok(_) if stop.is_over() => return,
            Ok(ran) => ran,
        };
        here.warn("ffmpeg.install", format!("{} exit={} {} {}", if is_windows { "winget" } else { "download" }, ran.code, ran.errors, ran.output));
        // It may have been started during the download.
        if is_in_use() {
            in_use();
            return;
        }
        let (title, text) = if update.is_none() {
            ("FFmpeg was not installed", "Windows could not install it. You can download it yourself instead.")
        } else {
            ("FFmpeg was not updated", "Windows could not update it. You can download it yourself instead.")
        };
        self.tell(Event::Message(Message { button: Some(("Open download page", DOWNLOAD_PAGE)), ..Message::new(title, text) }));
    }

    /// Without an `update` it installs one.
    fn change_python(&self, update: Option<Installed>) {
        let text = |install: &str, change: &str| if update.is_none() { install.to_owned() } else { change.to_owned() };
        let job = Job {
            key: rows::PYTHON.into(),
            label: "Python".into(),
            starting: text("Installing Python...", "Updating Python..."),
            success_title: "Python is ready".into(),
            success_text: text("You can install stickers and offline translation now.", "It is up to date."),
            failure_title: text("Python was not installed", "Python was not updated"),
            can_cancel: true,
            ..Job::default()
        };
        let this = self.clone();
        self.0.jobs.start(job, move |progress, stop| match &update {
            None => this.0.python.ensure(&this.0.here, progress, stop).map(|_| ()),
            Some(python) => this.0.python.update(&this.0.here, python, progress, stop),
        });
    }

    fn look_for_translators(&self) {
        self.start(&Stop::default(), |this| {
            this.look_for_translator(Engine::Local);
            this.look_for_translator(Engine::Argos);
        });
    }

    /// Waits.
    fn look_for_translator(&self, engine: Engine) {
        let found = match engine {
            Engine::Argos => self.0.argos.is_ready(&Stop::default().until(Instant::now() + LONGEST_CHECK)),
            _ => Ok(self.0.local.is_ready()),
        };
        if let Err(error) = &found {
            self.log("settings.ocr.check-translator", error);
        }
        {
            let mut all = lock(&self.0.state);
            let state = all.engine(engine);
            state.has_failed = found.is_err();
            state.is_installed = found.ok().or(state.is_installed);
        }
        self.changed();
    }

    /// Installs it, removes it when it is there, or stops the install.
    fn change_translator(&self, engine: Engine) {
        if self.0.jobs.cancel(rows::key(engine)) {
            self.changed();
            return;
        }
        let is_removal = lock(&self.0.state).engine(engine).is_installed == Some(true);
        let (label, name) = if engine == Engine::Argos { ("Argos Translate", "Argos Translate") } else { ("Open-source local translation", "Open-source local") };
        let texts = match (engine, is_removal) {
            (Engine::Argos, false) => ["Installing Argos Translate...", "Argos ready", "Installed Argos Translate.", "Argos install failed"],
            (Engine::Argos, true) => ["Uninstalling Argos Translate...", "Argos removed", "Removed Argos Translate.", "Argos uninstall failed"],
            (_, false) => ["Installing open-source local translation...", "Open-source local ready", "Installed the local translator.", "Open-source local install failed"],
            (_, true) => ["Uninstalling open-source local translation...", "Open-source local removed", "Removed the local translator.", "Open-source local uninstall failed"],
        };
        let [starting, success_title, success_text, failure_title] = texts.map(str::to_owned);
        let success_status = if is_removal { "Not installed" } else { "Installed" }.to_owned();
        let key = rows::key(engine).to_owned();
        let job = Job { key, label: label.to_owned(), starting, success_title, success_text, failure_title, success_status, can_cancel: !is_removal, short_error: true };
        let this = self.clone();
        let started = self.0.jobs.start(job, move |progress, stop| {
            let Inner { local, argos, .. } = &*this.0;
            let done = match (engine, is_removal) {
                (Engine::Argos, false) => argos.install(progress, stop),
                (Engine::Argos, true) => argos.remove(progress, stop),
                (_, false) => local.install(progress, stop),
                (_, true) => local.remove(progress, stop),
            };
            // Before the job ends, so the button never says the old thing in between.
            this.look_for_translator(engine);
            if done.is_ok() && !is_removal {
                this.tell(Event::UseTranslator(engine));
            }
            done
        });
        if !started {
            self.tell(Event::Message(Message::new(name, RUNS_ALREADY)));
        }
    }

    /// Call it when captions are turned on or off and when another model is chosen. Gets the model when it is needed.
    pub fn want_speech_model(&self, is_wanted: bool, model: Model) {
        let mut state = lock(&self.0.state);
        if !is_wanted || state.speech.is_loading {
            return;
        }
        state.speech.is_loading = true;
        state.speech.percent = None;
        drop(state);
        let stop = Stop::default();
        let started = self.start(&stop.clone(), move |this| {
            let is_ready = model.is_ready(&captions::folder(&this.0.data));
            if !is_ready {
                this.changed();
            }
            let done = if is_ready { Ok(()) } else { this.load_speech_model(model, &stop) };
            if let Err(error) = &done {
                this.log("settings.caption-model", error);
            }
            let mut state = lock(&this.0.state);
            state.speech = Speech { has_failed: done.is_err(), ..Speech::default() };
            drop(state);
            this.changed();
        });
        if !started {
            lock(&self.0.state).speech.is_loading = false;
        }
    }

    fn load_speech_model(&self, model: Model, stop: &Stop) -> Result<()> {
        let mut progress = |done: f64| {
            let percent = Some(oddsnap_recording::percent(done));
            if std::mem::replace(&mut lock(&self.0.state).speech.percent, percent) != percent {
                self.changed();
            }
        };
        captions::download(&*self.0.client, &*self.0.here.translate, model, &self.0.data, &mut progress, stop)
    }

    /// The list with the models is off for as long.
    pub fn is_loading_speech_model(&self) -> bool {
        lock(&self.0.state).speech.is_loading
    }

    /// Checks if everything is there, and translates. `report` is called on another thread. Canceling what this gives
    /// ends it. An error is said in place of the translation, in English.
    pub fn translate(&self, what: ToTranslate, report: impl Fn(Step) + Send + 'static) -> std::result::Result<Stop, &'static str> {
        if what.text.trim().is_empty() {
            return Err("No text to translate.");
        }
        let stop = Stop::default();
        let running = stop.clone();
        let started = self.start(&stop, move |this| {
            report(Step::Checking);
            let done = this.check_translator(&what, &running).and_then(|()| {
                report(Step::Translating);
                this.translate_now(&what, &running)
            });
            report(match done {
                _ if running.is_over() => Step::Stopped,
                Ok(text) => Step::Done(text),
                Err(error) => {
                    let here = &this.0.here;
                    Step::Failed(here.fill("Error: {0}", &here.say(&error.to_string())))
                }
            });
        });
        if started { Ok(stop) } else { Err("Translation canceled.") }
    }

    fn check_translator(&self, what: &ToTranslate, stop: &Stop) -> Result<()> {
        let missing = match what.engine {
            Engine::Google => what.google_key.trim().is_empty().then_some("Google Translate API key not set. Add it in Settings -> OCR."),
            Engine::Local => (!self.0.local.is_ready()).then_some(LOCAL_MISSING),
            Engine::Argos if crate::source_language(&what.from) == "auto" => {
                Some("Argos Translate does not support auto-detect. Pick a source language or use Google Translate.")
            }
            Engine::Argos => (!self.0.argos.is_ready(stop)?).then_some(ARGOS_MISSING),
        };
        missing.map_or(Ok(()), |text| Err(other(text)))
    }

    fn translate_now(&self, what: &ToTranslate, stop: &Stop) -> Result<String> {
        let (from, to) = (crate::source_language(&what.from), crate::target_language(&what.to, &what.reads));
        match what.engine {
            Engine::Argos => self.0.argos.translate(&what.text, from, to, stop),
            Engine::Local => self.0.local.translate(&what.text, from, to, stop),
            Engine::Google => {
                let done = google::translate(&*self.0.client, &what.text, from, to, what.google_key.trim(), stop);
                done.inspect_err(|error| self.log("translation.google.translate", error))
            }
        }
    }

    /// Before the folders of the translators are deleted. Waits.
    pub fn stop_translators(&self) {
        self.0.local.close();
        self.0.argos.close();
    }

    /// The folders that hold the translators, for removing OddSnap.
    pub fn translator_folders(data: &Path) -> [PathBuf; 2] {
        ["translate-local", "argos"].map(|name| data.join(name))
    }
}

/// The Store has a page for each version.
fn python_page(looked: &Looked) -> &'static str {
    match looked {
        Looked::Found(Some(python), _) if python.from_store && python.version.starts_with("3.13.") => PYTHON_STORE_PAGE,
        _ => PYTHON_PAGE,
    }
}

fn both<A: Send, B>(one: impl FnOnce() -> A + Send, two: impl FnOnce() -> B) -> (A, B) {
    std::thread::scope(|scope| {
        let one = scope.spawn(one);
        let two = two();
        (one.join().expect("it does not panic"), two)
    })
}
