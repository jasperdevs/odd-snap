//! Looks for a new version, and puts it in place when the user says so.

use super::*;
use oddsnap_setup::texts::{self, Row, Step};
use oddsnap_setup::updates::{apply, Found, Problem, Updater};
use oddsnap_setup::version::{channel, label};
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::Stop;

/// Something is known about an update. It brings a `News`.
pub(super) const UPDATES: u32 = WM_APP + 10;
const SOON: std::time::Duration = std::time::Duration::from_secs(3);

pub(super) enum News {
    Checked { asked: bool, result: Result<Found, String> },
    /// Only told in the corner, once after the start.
    Ready(String),
    Percent(u8),
    Downloaded(Result<PathBuf, Problem>),
}

#[derive(Default)]
enum State {
    #[default]
    Unknown,
    Checking,
    UpToDate,
    CheckFailed(String),
    Available,
    Opened(bool),
    Downloading(u8),
    Leaving,
    Failed(Problem, bool),
}

pub(super) struct Updates {
    updater: Arc<Updater>,
    state: RefCell<State>,
    found: RefCell<Option<Found>>,
    stop: RefCell<Stop>,
}

impl State {
    fn step(&self, can_update_itself: bool) -> Step<'_> {
        match self {
            Self::Unknown => Step::Unknown,
            Self::Checking => Step::Checking,
            Self::UpToDate => Step::UpToDate { asked: true },
            Self::CheckFailed(reason) => Step::CheckFailed { asked: true, reason },
            Self::Available => Step::Available { can_update_itself },
            Self::Opened(worked) => Step::Opened { worked: *worked },
            Self::Downloading(0) => Step::Preparing,
            Self::Downloading(percent) => Step::Downloading { percent: *percent },
            Self::Leaving => Step::Leaving,
            Self::Failed(problem, opened) => Step::Failed { problem, opened: *opened },
        }
    }
}

/// Texts belong to one thread, so another one makes its own.
pub(super) fn translator(setting: &str) -> impl Fn(&str) -> String + Send + Sync {
    let texts = Texts::new(setting, &system_language());
    move |text: &str| texts.translate(text).into_owned()
}

impl Updates {
    pub fn new(program: &Program) -> Self {
        let own = program.copy.package.as_ref();
        let version = own.map_or_else(|| env!("CARGO_PKG_VERSION").parse().expect("cargo checks it"), |own| own.version.clone());
        let channel = own.map(|own| own.channel.as_str()).filter(|name| !name.is_empty()).unwrap_or(channel());
        let updater = Updater::new(Box::new(Internet), program.names.clone(), version, channel);
        Self { updater: Arc::new(updater), state: RefCell::default(), found: RefCell::default(), stop: RefCell::default() }
    }

    /// For the end of the program.
    pub fn stop(&self) {
        self.stop.borrow().cancel();
    }

    /// Whether there is a button for a new version.
    pub fn is_new(&self) -> bool {
        self.found.borrow().as_ref().is_some_and(|found| found.is_update)
    }
}

pub(super) fn version(program: &Program) -> String {
    program.copy.package.as_ref().map_or_else(|| concat!("v", env!("CARGO_PKG_VERSION")).to_owned(), |own| label(&own.version))
}

/// Once after the start, when the setting is on. The Store does its own updates.
pub(super) fn look_soon(app: &App) {
    if !crate::program::IS_RELEASED || !app.values.borrow().is_on("AutoCheckForUpdates") || app.program.copy.kind == oddsnap_setup::Kind::Store {
        return;
    }
    let (updater, language) = (app.updates.updater.clone(), app.settings.borrow().language.clone());
    let window = TRAY_WINDOW.get() as isize;
    std::thread::spawn(move || {
        std::thread::sleep(SOON);
        if let Some(found) = updater.check(false, &translator(&language)).ok().filter(|found| found.is_update) {
            send(window, News::Ready(found.label));
        }
    });
}

fn send(window: isize, news: News) {
    let news = Box::into_raw(Box::new(news));
    // SAFETY: as in `in_background`.
    unsafe {
        if PostMessageW(window as HWND, UPDATES, 0, news as LPARAM) == 0 {
            drop(Box::from_raw(news));
        }
    }
}

fn is_busy(app: &App) -> bool {
    matches!(*app.updates.state.borrow(), State::Checking | State::Downloading(_) | State::Leaving)
}

/// `asked` is when the user pressed the button.
pub(super) fn check(app: &App, asked: bool) {
    if app.program.copy.kind == oddsnap_setup::Kind::Store {
        if asked {
            files::open(texts::STORE_UPDATES);
        }
        return;
    }
    if is_busy(app) {
        return;
    }
    app.updates.state.replace(State::Checking);
    let (updater, language) = (app.updates.updater.clone(), app.settings.borrow().language.clone());
    in_background(UPDATES, 0, move || News::Checked { asked, result: updater.check(asked, &translator(&language)) });
}

/// The other button: update, open the page, or stop.
pub(super) fn press(app: &App) {
    if let State::Downloading(_) = *app.updates.state.borrow() {
        return app.updates.stop();
    }
    if is_busy(app) {
        return;
    }
    let Some(found) = app.updates.found.borrow().clone() else { return };
    if !app.program.copy.can_update_itself() {
        app.updates.state.replace(State::Opened(files::open(&found.installer)));
        return;
    }
    app.updates.state.replace(State::Downloading(0));
    let stop = Stop::default();
    app.updates.stop.replace(stop.clone());
    let (updater, copy) = (app.updates.updater.clone(), app.program.copy.clone());
    let window = TRAY_WINDOW.get() as isize;
    std::thread::spawn(move || {
        let result = updater.download(&copy, &found, &stop, &mut |percent| send(window, News::Percent(percent)));
        send(window, News::Downloaded(result));
    });
}

fn install(app: &App, package: &Path) {
    // It waits for this program to end, and ends it after a minute.
    oddsnap_settings_window::close();
    app.save_settings();
    match apply(&app.program.copy, package, Some(&[])) {
        // SAFETY: takes only a number.
        Ok(()) => unsafe { PostQuitMessage(0) },
        Err(why) => {
            let opened = app.updates.found.borrow().as_ref().is_some_and(|found| files::open(&found.installer));
            app.updates.state.replace(State::Failed(Problem::Failed(why.to_string()), opened));
        }
    }
    let translate = translator(&app.settings.borrow().language);
    let message = texts::news(app.updates.state.borrow().step(true), &version(&app.program), &translate);
    if let Some(message) = message {
        tell(app, message);
    }
}

pub(super) fn news(app: &Rc<App>, news: News) {
    let translate = translator(&app.settings.borrow().language);
    let mut tells = false;
    match news {
        News::Ready(label) => return tell(app, texts::update_available(&label, &translate)),
        News::Percent(percent) => {
            let is_downloading = matches!(*app.updates.state.borrow(), State::Downloading(_));
            if is_downloading {
                app.updates.state.replace(State::Downloading(percent.max(1)));
            }
        }
        News::Checked { asked, result } => {
            tells = asked;
            let (state, found) = match result {
                Ok(found) if found.is_update => (State::Available, Some(found)),
                Ok(_) => (State::UpToDate, None),
                Err(reason) => (State::CheckFailed(reason), None),
            };
            app.updates.state.replace(state);
            app.updates.found.replace(found);
        }
        News::Downloaded(Err(Problem::Canceled)) => drop(app.updates.state.replace(State::Available)),
        News::Downloaded(Err(problem)) => {
            tells = true;
            let opened = app.updates.found.borrow().as_ref().is_some_and(|found| files::open(&found.installer));
            app.updates.state.replace(State::Failed(problem, opened));
        }
        News::Downloaded(Ok(package)) => {
            // Nothing else starts while the user is asked.
            app.updates.state.replace(State::Leaving);
            let app = app.clone();
            return edit::may_quit(&app.clone(), move |quits| {
                if quits {
                    install(&app, &package);
                } else {
                    app.updates.state.replace(State::Available);
                    oddsnap_settings_window::refresh();
                }
            });
        }
    }
    if tells {
        let message = texts::news(app.updates.state.borrow().step(true), &version(&app.program), &translate);
        if let Some(message) = message {
            tell(app, message);
        }
    }
    oddsnap_settings_window::refresh();
}

fn tell(app: &App, message: texts::Message) {
    if message.is_error {
        app.log.error(&format!("updates: {}", message.text));
    }
    let kind = if message.is_error { Kind::Error } else { Kind::default() };
    app.show(Message { kind, title: message.title, body: message.text, ..Default::default() });
}

pub(super) fn row(app: &App) -> Row {
    let translate = translator(&app.settings.borrow().language);
    let row = texts::row(app.updates.state.borrow().step(app.program.copy.can_update_itself()), &version(&app.program), &translate);
    row
}
