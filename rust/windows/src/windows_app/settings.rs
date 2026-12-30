//! The window with the settings, and what its buttons do.

use super::*;
use oddsnap_pages::{ButtonState, Choice, Fact, Here, ImportError, More, Saving, Secrets, System};
use oddsnap_setup::texts::Button;
use oddsnap_setup::here::StoreStart;
use oddsnap_setup::Kind as Installed;
use oddsnap_desktop::recorded;
use crate::settings_window as window;
use serde_json::json;
use std::sync::OnceLock;

#[cfg(windows)]
const SOON: std::time::Duration = std::time::Duration::from_secs(20);

const SYSTEM: System = if cfg!(windows) {
    System::Windows
} else if cfg!(target_os = "macos") {
    System::Mac
} else {
    System::Linux
};

/// Asking for these can take longer than the window should wait.
#[derive(Default)]
struct Devices {
    microphones: Vec<Choice>,
    outputs: Vec<Choice>,
    cameras: Vec<Choice>,
    ffmpeg: bool,
}

struct Pages {
    app: Rc<App>,
    devices: Arc<OnceLock<Devices>>,
    languages: std::cell::OnceCell<Vec<(String, String)>>,
}

pub(super) fn open(app: &Rc<App>, page: Option<&'static str>) {
    let began = Instant::now();
    app.read_settings();
    let is_new = window::handle().is_null();
    let devices = Arc::new(OnceLock::new());
    if is_new {
        let (to, data) = (devices.clone(), app.settings_file.with_file_name(""));
        in_background(|_, ()| window::refresh(), move || {
            let named = |device: recorded::Device| Choice { label: device.name, value: json!(device.id), is_name: true };
            // The pages wait for this, so it has to come even when a driver makes a mess.
            let list = |find: fn() -> Vec<recorded::Device>| caught::attempt(find).unwrap_or_default().into_iter().map(named).collect();
            let _ = to.set(Devices {
                microphones: list(recorded::microphones),
                outputs: list(recorded::speakers),
                cameras: list(|| recorded::cameras().unwrap_or_default()),
                ffmpeg: Finder::new(vec![data]).find().is_some(),
            });
        });
    }
    // The version is always known, and with this also whether it is the newest.
    updates::check(app, false);
    let pages = Rc::new(Pages { app: app.clone(), devices, languages: Default::default() });
    past::prepare(app);
    if is_new {
        past::forget_old(app);
        // A capture can be deleted from its preview or in a folder, and must not stay in the list then.
        app.history.jobs().run(|history| history.prune_missing());
        if app.values.borrow().is_on("AutoIndexImages") {
            past::read_pictures(app, false);
        }
    }
    sounds::show(app);
    read_store_start(app);
    let start = window::Start { app: pages, values: app.values.clone(), page, version: updates::version(&app.program), dark: None };
    // The checks make it fail this way, because nothing else is known that does.
    let fails = std::env::var_os("ODDSNAP_NO_SETTINGS").is_some();
    let opened = if fails { Err("Not now.".to_owned()) } else { window::open(start) };
    if let Err(why) = opened {
        let mut why = why.as_str();
        if let Some((first, more)) = why.split_once('\n') {
            app.log.warning(&format!("settings.open: {more}"));
            why = first;
        }
        if begin_again(app, page) {
            return app.log.error(&format!("Settings failed to open, so OddSnap starts again: {why}"));
        }
        let body = "OddSnap could not open Settings. Try again from the tray menu, or restart OddSnap if it keeps failing.";
        return app.tell_error("Settings failed to open", body, why);
    }
    if is_new {
        app.log.took("perf.settings.construct", began.elapsed(), 0, "");
    }
}

/// Rarely Windows cannot make these controls any more, and never can again until OddSnap ends. A new start helps. It is only
/// done when nobody notices, and not soon after a start, or it could go on for ever.
#[cfg(windows)]
fn begin_again(app: &Rc<App>, page: Option<&'static str>) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible};
    unsafe extern "system" fn look(window: HWND, found: LPARAM) -> i32 {
        let mut process = 0;
        // SAFETY: only asks about a window, and `found` is the one below.
        unsafe {
            GetWindowThreadProcessId(window, &mut process);
            let is_ours = process == std::process::id() && IsWindowVisible(window) != 0;
            *(found as *mut bool) |= is_ours;
            i32::from(!is_ours)
        }
    }
    let mut is_open = false;
    // SAFETY: `is_open` lives until the call is done.
    unsafe { EnumWindows(Some(look), (&raw mut is_open) as LPARAM) };
    let works = record::is_writing(app) || app.uploads.are_running() || app.extras.jobs().are_running();
    if is_open || works || !is_idle(app) || app.made_up || this_pc::running_for() < SOON {
        return false;
    }
    BEGINS_AGAIN.set(Some(if page == Some("History") { "history" } else { "settings" }));
    quit(app);
    true
}

#[cfg(not(windows))]
fn begin_again(_: &Rc<App>, _: Option<&'static str>) -> bool {
    false
}

fn open_web(app: &App, address: &str) {
    if address.starts_with("https://") && !files::open(address) {
        app.tell_error("Open failed", "Windows did not open the support link. Copy the link from Settings -> About and open it manually.", "");
    }
}

/// Windows Settings can turn it off for the Store copy, and what it says there counts.
fn read_store_start(app: &App) {
    if app.program.copy.kind != Installed::Store {
        return;
    }
    let task = app.program.names.startup_task.clone();
    std::thread::spawn(move || match (StoreStart { task }).is_on() {
        Ok(is_on) => run_here(move |app| {
            if app.values.borrow_mut().set("StartWithWindows", is_on.into()) {
                window::refresh();
            }
        }),
        Err(why) => run_here(move |app| app.log.warning(&format!("settings.store-start: {why}"))),
    });
}

impl oddsnap_pages::App for Pages {
    fn texts(&self) -> Rc<Texts> {
        self.app.texts.borrow().clone()
    }

    fn is_ready(&self) -> bool {
        self.devices.get().is_some()
    }

    fn here(&self) -> Here {
        let mut facts = Vec::new();
        if let Some(devices) = self.devices.get() {
            let has_ffmpeg = self.app.extras.has_ffmpeg().unwrap_or(devices.ffmpeg);
            facts.extend((!has_ffmpeg).then_some(Fact::NoFfmpeg));
            facts.extend((!devices.microphones.is_empty()).then_some(Fact::HasMicrophone));
            // A Mac gives all of its sound together, and lists nothing to choose from.
            facts.extend((cfg!(target_os = "macos") || !devices.outputs.is_empty()).then_some(Fact::HasAudioOutput));
            facts.extend((!devices.cameras.is_empty()).then_some(Fact::HasCamera));
        }
        facts.extend((self.app.program.copy.kind == Installed::Store).then_some(Fact::StoreVersion));
        facts.extend(self.app.extras.is_loading_speech_model().then_some(Fact::LoadsSpeechModel));
        facts.extend(self.app.updates.is_new().then_some(Fact::NewVersion));
        facts.extend(sticker::facts(&self.app));
        Here { system: SYSTEM, facts }
    }

    fn secrets(&self) -> &dyn Secrets {
        &ThisUser
    }

    fn save(&self, values: &mut Values) -> Saving {
        let is_other = sounds::are_other(&self.app.values.borrow(), values);
        if is_other && oddsnap_sounds::own::needs_file(sounds::pack(values), values.text(sounds::OWN)) {
            // Without a file the pack stays as it is.
            self.act("choose-capture-sound");
            return Saving::Asks;
        }
        if starting::switched(&self.app, values) && write(&self.app, values) { Saving::Done } else { Saving::Failed }
    }

    fn wave(&self) -> Option<(Vec<(f64, f64)>, bool)> {
        Some(self.app.wave.borrow().bars(!self.app.values.borrow().is_on("DisableAnimations")))
    }

    fn more(&self, more: More) -> Vec<Choice> {
        // The pages with these are only made when someone looks at them, or once it is there.
        let devices = self.devices.wait();
        let copy = |list: &[Choice]| list.iter().map(|c| Choice { label: c.label.clone(), value: c.value.clone(), is_name: true }).collect();
        match more {
            More::Microphones => copy(&devices.microphones),
            More::AudioOutputs => copy(&devices.outputs),
            More::Cameras => copy(&devices.cameras),
            More::ReadingLanguages => {
                let languages = self.languages.get_or_init(reading::languages);
                languages.iter().map(|(tag, name)| Choice { label: format!("{name} ({tag})"), value: json!(tag), is_name: true }).collect()
            }
        }
    }

    fn live(&self, name: &str) -> Option<String> {
        match name {
            "sound-file" => {
                let values = self.app.values.borrow();
                oddsnap_sounds::own::shown_name(sounds::pack(&values), values.text(sounds::OWN)).map(str::to_owned)
            }
            // The title of the row says OddSnap.
            "version" => Some(format!("{} \u{b7} {}", updates::version(&self.app.program), self.app.text("Free and open source screenshot tool"))),
            "update" => {
                let row = updates::row(&self.app);
                // The title of the row always says OddSnap.
                Some(if row.title == "OddSnap" { row.detail } else { format!("{} {}", row.title, row.detail) })
            }
            "reading-languages" => Some(match self.languages.get_or_init(reading::languages).len() {
                1 => self.app.text("1 language available from Windows"),
                count => self.app.texts.borrow().format("{0} languages available from Windows", &[Arg::Text(&count.to_string())]),
            }),
            "sticker-model" => Some(sticker::row(&self.app).0),
            _ => self.app.extras.live(name),
        }
    }

    fn button(&self, action: &str) -> ButtonState {
        let row = || updates::row(&self.app);
        match action {
            "check-for-updates" => return ButtonState { label: usize::from(!row().can_press), enabled: row().can_press && row().button != Button::Cancel, ..Default::default() },
            "update" => {
                let row = row();
                let label = match row.button {
                    Button::Cancel => 2,
                    Button::Update if !row.can_press => 3,
                    Button::Update => 1,
                    _ => 0,
                };
                return ButtonState { label, enabled: row.can_press, ..Default::default() };
            }
            "download-sticker-model" => return sticker::row(&self.app).1,
            "open-sticker-engine" | "copy-sticker-error" => return ButtonState::default(),
            "remove-sticker-models" | "uninstall-sticker-runtime" => return sticker::removal(&self.app),
            "test-upload" | "test-ai-redirect" => {
                let is_running = self.app.uploads.is_testing();
                return ButtonState { label: is_running.into(), enabled: !is_running, ..Default::default() };
            }
            "reset-search-index" => return ButtonState::default(),
            "uninstall" => return ButtonState { enabled: starting::can_remove(), ..Default::default() },
            _ => {}
        }
        if let Some(state) = self.app.extras.button(action) {
            return state;
        }
        // The others wait for parts that are not in the app yet. A button that does nothing must not look like one that does.
        ButtonState { enabled: matches!(action, "how-it-works" | "export-settings" | "import-settings" | "reset-settings" | "reset-toolbar" | "reset-preview-buttons" | "play-capture-sound" | "choose-capture-sound" | "choose-background"), ..Default::default() }
    }

    fn act(&self, action: &str) {
        // After the window is done with the button.
        let action = action.to_owned();
        run_here(move |app| act(app, &action));
    }

    fn opened(&self, page: Option<&'static str>) {
        self.app.extras.opened(extras::page(page));
        if page.is_none() {
            upload::stop_test(&self.app);
        }
    }

    fn open_web(&self, address: &str) {
        // It depends on the one that is installed.
        let python = address.starts_with("https://www.python.org/").then(|| self.app.extras.page("python")).flatten();
        open_web(&self.app, python.unwrap_or(address));
    }

    fn tell(&self, title: &str, text: &str) {
        self.app.show(Message { kind: Kind::Warning, title: self.app.text(title), body: self.app.text(text), ..Default::default() });
    }
}

fn act(app: &Rc<App>, action: &str) {
    match action {
        _ if app.extras.act(action) => {}
        "how-it-works" => small::show_how(app),
        "test-upload" => upload::test(app, false),
        "test-ai-redirect" => upload::test(app, true),
        "reset-search-index" => past::read_again(app),
        _ if sticker::act(app, action) => {}
        "export-settings" => export(app),
        "import-settings" => import(app),
        "check-for-updates" => updates::check(app, true),
        "play-capture-sound" => sounds::preview(app),
        "choose-capture-sound" => sounds::choose(app),
        "update" => updates::press(app),
        "uninstall" => starting::remove(app),
        "choose-background" => edit::choose_look(app),
        "reset-settings" => {
            let mut new = app.values.borrow().clone();
            new.reset();
            if replace(app, new) {
                app.tell("Settings reset", "Defaults have been applied.");
            }
        }
        _ => {}
    }
    window::refresh();
    idle::wait();
}

const JSON: files::Types = &[("JSON", &["json"])];

pub(super) fn owner() -> Handle {
    window::handle()
}

fn export(app: &App) {
    app.busy.set(true);
    let path = files::ask_to_save(owner(), "oddsnap-settings.json", JSON, "json");
    app.busy.set(false);
    let Some(path) = path else { return };
    let result = app.values.borrow().export(&path);
    match result {
        Ok(()) => app.show(Message { title: app.text("Settings exported"), body: path.display().to_string(), ..Default::default() }),
        Err(why) => app.tell_error("Export failed", "OddSnap could not write the settings export. Choose another folder and try again.", &why.to_string()),
    }
}

fn import(app: &App) {
    app.busy.set(true);
    let path = files::ask_to_open(owner(), "", JSON);
    app.busy.set(false);
    let Some(path) = path else { return };
    let mut new = app.values.borrow().clone();
    let result = match read_import(&path) {
        Ok(text) => new.import(&text, &ThisUser),
        Err(Some(why)) => return app.tell_error("Import failed", "OddSnap could not import settings. Check the file and try again.", &why.to_string()),
        Err(None) => Err(ImportError::TooLarge),
    };
    let body = match result {
        Ok(()) => {
            if replace(app, new) {
                app.tell("Settings imported", "Settings have been applied.");
            }
            return;
        }
        Err(ImportError::NotSettings) => "Invalid settings file.",
        Err(ImportError::TooLarge) => "That settings file is too large. Choose a normal OddSnap settings JSON file.",
        Err(ImportError::CannotProtect) => "OddSnap could not import settings. Check the file and try again.",
    };
    app.show(Message { kind: Kind::Error, title: app.text("Import failed"), body: app.text(body), ..Default::default() });
}

/// None is one that is far too large to be settings.
fn read_import(path: &Path) -> Result<String, Option<std::io::Error>> {
    if path.metadata().map_err(Some)?.len() > oddsnap_pages::MAX_IMPORT_BYTES as u64 {
        return Err(None);
    }
    std::fs::read_to_string(path).map_err(Some)
}

/// Saves these, and does what follows from what is different. False when it could not be saved.
fn write(app: &App, values: &mut Values) -> bool {
    let captions = |values: &Values| {
        let settings = RecordingSettings::from(&values.to_json());
        (settings.captions, settings.caption_model)
    };
    let forgetting = |values: &Values| (values.int("HistoryRetention"), values.is_on("HistoryRetentionRecyclesFiles"));
    let look = |values: &Values| (values.text("InterfaceLanguage").to_owned(), values.number("UiScale"));
    values.follow_language(&this_pc::language());
    let (new_captions, is_other, forgets, forgets_drawings, looks_different, starts_reading) = {
        let old = app.values.borrow();
        let new = captions(values);
        (
            (captions(&old) != new).then_some(new),
            sounds::are_other(&old, values),
            forgetting(&old) != forgetting(values),
            old.is_on("KeepDrawingsChangeable") && !values.is_on("KeepDrawingsChangeable"),
            look(&old) != look(values),
            !old.is_on("AutoIndexImages") && values.is_on("AutoIndexImages"),
        )
    };
    if !app.write_settings(values) {
        return false;
    }
    if forgets {
        // The setting is only read again after this.
        run_here(|app| past::forget_old(app));
    }
    if starts_reading {
        run_here(|app| past::read_pictures(app, false));
    }
    if forgets_drawings {
        let (folder, log) = (app.program.history().drawings, app.log.clone());
        std::thread::spawn(move || crate::drawings::clear(&folder, &log));
    }
    if let Some((captions, model)) = new_captions {
        app.extras.want_speech_model(captions, model);
    }
    if is_other {
        sounds::preview_soon();
    }
    if looks_different {
        run_here(|app| small::restyle(app));
    }
    true
}

/// Everything at once. False when it could not be saved, and then nothing is different.
pub(super) fn replace(app: &App, mut new: Values) -> bool {
    let is_saved = write(app, &mut new);
    if is_saved {
        app.values.replace(new);
        starting::follow(app, false);
        window::refresh();
    }
    is_saved
}
