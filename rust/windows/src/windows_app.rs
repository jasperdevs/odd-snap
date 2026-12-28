//! Waits for the shortcut or a click on the icon, and starts a capture.

mod edit;
mod extras;
mod idle;
mod keep;
mod past;
mod press;
mod quick;
mod record;
mod scroll;
mod settings;
mod small;
mod sounds;
mod sticker;
mod updates;
mod upload;

use crate::graphics_card::GraphicsCard;
use crate::history::{self, Worker};
use crate::program::Program;
use crate::flash::{self, Shape};
use crate::overlay::{self, Overlay, Start};
use crate::screen::{self, Monitor};
use crate::secrets::ThisUser;
use crate::tray::Tray;
use crate::menu::{self, Item};
use crate::events::{self, Event, Handle, Mouse, NO_WINDOW};
use oddsnap_desktop::caught;
use crate::{clipboard, clipboard_read, files, ocr, preview, recent, recording, scrolling, shortcuts, this_pc, unseen, window_list};
use oddsnap_core::bar::Action;
use oddsnap_core::capture::{Named, Outcome};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::corners;
use oddsnap_core::image::{Format, Image};
use oddsnap_core::key_names;
use oddsnap_core::labels;
use oddsnap_core::log::Log;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::message::{Kind, Message};
use oddsnap_core::read_text::short;
use oddsnap_core::settings::Settings;
use oddsnap_drawing::Document;
use oddsnap_editor::{toolset, CaptureBoard};
use oddsnap_core::tools::{arrange, icon_of, Kind as ToolKind, Tool, ALL};
use oddsnap_history::{Kind as Captured, NoteKind};
use oddsnap_languages::{content_code, Arg, Texts};
use oddsnap_pages::AI_REDIRECT;
use oddsnap_pages::{Usual, Value, Values};
use oddsnap_reading::Code;
use oddsnap_recording::ffmpeg::Finder;
use oddsnap_recording::settings::RecordingSettings;
use oddsnap_recording::windows::screen::can_read_windows;
use oddsnap_setup::{Asked, Command};
use oddsnap_sounds::{Event as Heard, Held, Sounds};
use oddsnap_uploads::Stop;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const COUNTDOWN: usize = 1;
const SAVE_SETTINGS: usize = 2;
const LEAVING: usize = 5;

/// What a shortcut or a menu can start. These have the names from the settings file.
const COMMANDS: [&str; 20] =
    [AI_REDIRECT, "rect", "free", "center", "ocr", "picker", "scan", "sticker", "_fullscreen", "_activeWindow", "_lastRegion", "_copyOnly", "_scrollCapture", RECORD, RECORD_GIF, PIN_LAST, RECENT, USUAL, TOOLBAR, "ruler"];
/// Starts a recording, or ends the one that runs.
const RECORD: &str = "_record";
const RECORD_GIF: &str = "_recordGif";
const PIN_LAST: &str = "_pinLast";
const RECENT: &str = "_recent";
const TOOLBAR: &str = "_toolbar";
/// The tool that captures start with.
const USUAL: &str = "usual";
/// What a click on the icon starts, and what it says about that. In the order of the settings file.
const CLICKS: [(&str, &str); 8] = [
    (USUAL, "OddSnap - Click to capture, right-click for menu"),
    ("history", "OddSnap - Click for history, right-click for menu"),
    ("_fullscreen", "OddSnap - Click for full screen capture, right-click for menu"),
    (RECORD, "OddSnap - Click to record, right-click for menu"),
    ("_scrollCapture", "OddSnap - Click for scroll capture, right-click for menu"),
    ("settings", "OddSnap - Click for settings, right-click for menu"),
    ("menu", "OddSnap - Click for menu"),
    ("", "OddSnap - Right-click for menu"),
];
/// The tools that the settings file remembers, with their numbers there.
const CAPTURE_MODES: [(&str, i32); 3] = [("rect", 0), ("free", 1), ("center", 22)];
const QUIT: usize = 100;
const PAUSE: usize = 101;
const SETTINGS: usize = 102;
const OPEN_PICTURE: usize = 103;
const EDIT_COPIED: usize = 104;
const PIN_COPIED: usize = 105;
const SHOW_RECENT: usize = 106;
const SHOW_HISTORY: usize = 107;

enum Read {
    Text(Result<String, String>),
    /// Its picture is for the message.
    Code(Result<Option<(Code, Option<Image>)>, String>),
}

struct App {
    program: Program,
    updates: updates::Updates,
    uploads: upload::Uploads,
    overlay: Overlay,
    settings_file: PathBuf,
    /// Everything in the settings file.
    values: Rc<RefCell<Values>>,
    /// When the file was read or written.
    values_from: Cell<Option<SystemTime>>,
    /// The same, ready for use.
    settings: RefCell<Settings>,
    history: Worker,
    /// Finds screenshots by the text in them. Not there until someone needs it.
    indexer: RefCell<Option<Arc<oddsnap_gallery::Indexer>>>,
    index_is_asked: Cell<bool>,
    /// The editor, stickers and what is pinned.
    windows: edit::Windows,
    /// Editors that wait until their picture is saved.
    finishing: RefCell<HashMap<u64, keep::Done>>,
    log: Arc<Log>,
    texts: RefCell<Rc<Texts>>,
    /// What starts when the countdown ends, and how many seconds that is.
    waiting: Cell<Option<(&'static str, u32)>>,
    /// The next capture goes only to the clipboard.
    copy_only: Cell<bool>,
    /// The next capture is opened in the site for "AI Redirect".
    redirects: Cell<bool>,
    /// A window asks something, so no capture can start.
    busy: Cell<bool>,
    /// What the capture screen covers.
    area: Cell<Rect>,
    /// The app that was in front when the capture started.
    process: RefCell<String>,
    card: RefCell<Option<GraphicsCard>>,
    tray: RefCell<Tray>,
    /// For a test on a hidden desktop, where Windows lets nobody read the screen.
    made_up: bool,
    ffmpeg: Arc<Finder>,
    extras: oddsnap_extras::Extras,
    speaker: extras::Speaker,
    /// The first start is not over, so nothing works yet.
    is_new: Cell<bool>,
    /// While the area for a recording is chosen.
    wanted: RefCell<Option<record::Wanted>>,
    /// What has to be done with the recording that runs when it is over.
    improving: RefCell<Option<(RecordingSettings, Option<PathBuf>)>>,
    /// Recordings that are being written.
    working: RefCell<Vec<std::thread::JoinHandle<()>>>,
    leaving: Cell<bool>,
    /// The user does not want to wait until a recording is written.
    hurries: Cell<bool>,
    /// The same, for what makes a recording better on another thread.
    hurry: Arc<std::sync::atomic::AtomicBool>,
    sounds: Arc<Sounds>,
    wave: RefCell<sounds::Picture>,
    /// None are heard while the sound of the PC is recorded.
    held: RefCell<Option<Held>>,
    /// For what still works on other threads when the program ends.
    stop: Stop,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// What another start was asked, on any thread.
pub type Hear = Box<dyn Fn(&str) + Send>;

/// `asked` is what this start was asked. `is_installed_now`: the first start is shown again. `listen` gets what takes that of later ones.
pub fn run(program: Program, asked: Option<Asked>, is_installed_now: bool, made_up: bool, listen: impl FnOnce(Hear)) -> ExitCode {
    let settings_file = program.places.settings();
    if !events::start(happened) {
        return ExitCode::FAILURE;
    }
    preview::set_press(press::pressed, press::not_dragged, press::text);
    clipboard::when_busy(|| {
        if let Some(app) = APP.with(|app| app.borrow().clone()) {
            app.log.warning("clipboard.set: Windows did not let OddSnap write to the clipboard");
        }
    });
    let Some(overlay) = Overlay::new(finish) else { return ExitCode::FAILURE };
    let log = Arc::new(Log::new(program.places.logs(), files::now));
    let to = log.clone();
    caught::listen(move |mistake| to.error(mistake), |why| {
        run_here(move |app| app.show(Message { kind: Kind::Error, title: app.text("Something went wrong"), body: why, ..Default::default() }));
    });
    match oddsnap_pages::copy_older(&settings_file, &program.older_settings()) {
        Ok(true) => log.warning("settings.migrate: the settings of an older version are used"),
        Ok(false) => {}
        Err(why) => log.error(&format!("settings.migrate: {why}")),
    }
    let is_new = !settings_file.exists();
    let mut values = open_values(&program);
    if is_new && !crate::program::IS_RELEASED {
        // Not the shortcuts of the released OddSnap, so both can run.
        for tool in ["ocr", "picker", "_record"] {
            values.set_shortcut(tool, 0, 0);
        }
        values.set_shortcut("rect", MOD_CONTROL | MOD_ALT | MOD_SHIFT, u32::from(b'S'));
        if let Err(why) = values.save(&settings_file) {
            log.error(&format!("settings.save: {why}"));
        }
    }
    if is_installed_now {
        values.set("HasCompletedSetup", Value::from(false));
    }
    let settings = Settings::from(&values.to_json(), &program.places.captures);
    let ffmpeg = Arc::new(Finder::new(vec![program.places.data.clone()]));
    let speaker = extras::Speaker::new(&settings.language);
    let app = App {
        overlay,
        extras: extras::new(&program, &ffmpeg, &speaker),
        ffmpeg,
        is_new: Cell::default(),
        wanted: RefCell::default(),
        improving: RefCell::default(),
        working: RefCell::default(),
        leaving: Cell::default(),
        hurries: Cell::default(),
        hurry: Arc::default(),
        stop: Stop::default(),
        sounds: sounds::new(&values, &log),
        held: RefCell::default(),
        texts: RefCell::new(Rc::new(Texts::new(&settings.language, &this_pc::language()))),
        waiting: Cell::default(),
        copy_only: Cell::default(),
        redirects: Cell::default(),
        area: Cell::new(Rect::EMPTY),
        busy: Cell::default(),
        values: Rc::new(RefCell::new(values)),
        wave: RefCell::default(),
        values_from: Cell::new(changed(&settings_file)),
        history: Worker::new(program.history(), log.clone(), move || run_here(|_| past::changed())),
        indexer: RefCell::default(),
        index_is_asked: Cell::default(),
        windows: edit::Windows::new(),
        finishing: RefCell::default(),
        updates: updates::Updates::new(&program),
        uploads: upload::Uploads::new(&speaker),
        speaker,
        program,
        log,
        settings: RefCell::new(settings),
        settings_file,
        process: RefCell::default(),
        card: RefCell::new(GraphicsCard::new()),
        made_up,
        tray: RefCell::new(Tray::new("OddSnap")),
    };
    let app = Rc::new(app);
    app.log.turn(app.values.borrow().is_on("WriteDiagnosticLogs"));
    APP.set(Some(app.clone()));
    app.show_state();
    unseen::set(!app.values.borrow().is_on("ShowOddSnapUiInScreenshots"));
    oddsnap_settings_window::when_listening(shortcuts::listen);
    idle::wait();
    past::forget_old(&app);
    std::thread::spawn(oddsnap_recording::gif::delete_abandoned);
    let is_set_up = made_up || app.values.borrow().is_on("HasCompletedSetup");
    if is_set_up || !small::set_up(&app) {
        small::started(&app, !is_set_up);
    }
    if is_set_up {
        app.log.took("perf.startup", this_pc::running_for(), 0, "");
    }
    past::get_ready(&app);
    if !made_up {
        updates::look_soon(&app);
        listen(Box::new(|message| {
            if let Some(asked) = Asked::from_message(message) {
                run_here(move |app| do_asked(app, &asked));
            }
        }));
    }
    if let Some(asked) = asked {
        do_asked(&app, &asked);
    }
    drop(app);
    events::run(oddsnap_settings_window::takes);
    if let Some(app) = APP.with(|app| app.borrow().clone()) {
        // It saves what was typed last.
        oddsnap_settings_window::close();
        small::close_all();
        recent::close();
        crate::quick_bar::close();
        // A recording that is still edited only goes into history.
        app.leaving.set(true);
        edit::close_all(&app);
        app.updates.stop();
        app.stop.cancel();
        scrolling::cancel();
        record::leave(&app);
        app.extras.close(std::time::Duration::from_secs(2));
    }
    if let Some(app) = APP.take() {
        app.sounds.close();
        app.save_settings();
    } // that also takes the icon away and writes history
    ExitCode::SUCCESS
}

fn open_values(program: &Program) -> Values {
    let places = &program.places;
    Values::open(&places.settings(), Usual { folder: places.captures.clone(), portable: places.is_portable })
}

fn changed(file: &Path) -> Option<SystemTime> {
    file.metadata().and_then(|file| file.modified()).ok()
}

/// False when another app has one of them.
fn take_shortcuts(app: &App) -> bool {
    // On a hidden desktop they would still be taken from the user.
    if app.made_up || app.is_new.get() {
        return true;
    }
    let (mut failed, mut own) = (Vec::new(), Vec::new());
    shortcuts::release(COMMANDS.len() as i32);
    for (i, command) in COMMANDS.iter().enumerate() {
        let (modifiers, key) = app.values.borrow().shortcut(command);
        if key == 0 {
            continue;
        }
        if shortcuts::take(i as i32 + 1, modifiers, key, own.contains(&(modifiers, key))) {
            own.push((modifiers, key));
        } else {
            let name = oddsnap_core::tools::ALL.iter().chain(&oddsnap_pages::OTHER_SHORTCUTS).find(|tool| tool.id == *command).map_or(if *command == AI_REDIRECT { "AI redirects" } else { "Capture" }, |tool| tool.label);
            failed.push(format!("{} ({})", app.text(name), app.shortcut(command).unwrap_or_default()));
        }
    }
    if !shortcuts::update() {
        app.log.warning("shortcuts: Windows does not let OddSnap hear shortcuts with the Windows key");
    }
    if !failed.is_empty() {
        let body = app.texts.borrow().format("{0} - already in use by another app", &[Arg::Text(&failed.join(", "))]);
        let message = Message { kind: Kind::Warning, title: app.text("Hotkey conflict"), body, action: Some(app.text("Open Keyboard Shortcuts")), ..Default::default() };
        let open = || {
            if let Some(app) = APP.with(|app| app.borrow().clone()) {
                settings::open(&app, Some("Tools"));
            }
        };
        app.sounds.play(Heard::Capture);
        preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(open)));
    }
    failed.is_empty()
}

impl App {
    /// Its shortcut as people read it, if it has one.
    fn shortcut(&self, tool: &str) -> Option<String> {
        let (modifiers, key) = self.values.borrow().shortcut(tool);
        key_names::shortcut(modifiers, key, key_names::HERE)
    }

    /// The file can be changed by hand while this runs.
    fn read_settings(&self) {
        let time = changed(&self.settings_file);
        if time == self.values_from.get() {
            return;
        }
        self.values_from.set(time);
        self.values.replace(open_values(&self.program));
        self.use_values(&self.values.borrow());
        oddsnap_settings_window::refresh();
    }

    fn use_values(&self, values: &Values) {
        let settings = Settings::from(&values.to_json(), &self.program.places.captures);
        if settings.language != self.settings.borrow().language {
            self.texts.replace(Rc::new(Texts::new(&settings.language, &this_pc::language())));
            self.speaker.set_language(&settings.language);
        }
        self.settings.replace(settings);
        sounds::set(&self.sounds, values);
        unseen::set(!values.is_on("ShowOddSnapUiInScreenshots"));
        // Not at once, because `values` can be old here.
        run_here(|app| app.show_state_and_previews());
        self.log.turn(values.is_on("WriteDiagnosticLogs"));
    }

    /// Saves and uses these, which are not in `values` yet. The user is told when that fails.
    fn write_settings(&self, new: &mut Values) -> bool {
        new.protect_old(&ThisUser);
        if let Err(why) = new.save(&self.settings_file) {
            self.tell_error("Settings save failed", "OddSnap could not write settings.", &why.to_string());
            return false;
        }
        events::stop_timer(SAVE_SETTINGS);
        self.values_from.set(changed(&self.settings_file));
        let shortcuts = |values: &Values| COMMANDS.map(|command| values.shortcut(command));
        if shortcuts(new) != shortcuts(&self.values.borrow()) {
            // Not at once, because the window still uses the settings.
            run_here(|app| {
                take_shortcuts(app);
            });
        }
        self.use_values(new);
        true
    }

    /// Written a moment later, so nobody waits for the disk.
    fn set(&self, changes: &[(&str, i32)]) {
        let mut any = false;
        for (name, value) in changes {
            any |= self.values.borrow_mut().set(name, Value::from(*value));
        }
        if any {
            self.settings.replace(Settings::from(&self.values.borrow().to_json(), &self.program.places.captures));
            events::timer(SAVE_SETTINGS, 350);
        }
    }

    fn save_settings(&self) {
        // Without the timer everything is saved.
        if !events::stop_timer(SAVE_SETTINGS) {
            return;
        }
        // Someone else wrote it in the meantime, and what they changed counts.
        if changed(&self.settings_file) != self.values_from.get() {
            return;
        }
        self.values.borrow_mut().protect_old(&ThisUser);
        if let Err(why) = self.values.borrow_mut().save(&self.settings_file) {
            self.log.error(&format!("settings.save: {why}"));
        }
        self.values_from.set(changed(&self.settings_file));
    }

    /// The icon by the clock.
    fn show_state(&self) {
        let tip = match recording::is_open() {
            true => "OddSnap recording - click to stop, right-click for menu",
            false => CLICKS.get(self.values.borrow().int("TrayLeftClickAction") as usize).unwrap_or(&CLICKS[0]).1,
        };
        self.tray.borrow_mut().change(&self.text(tip), recording::is_open());
    }

    /// Those that are open look and do what the settings say now.
    fn show_state_and_previews(&self) {
        self.show_state();
        preview::refresh(Some(&self.settings.borrow().clone()));
    }

    /// Keeps text, a color or a code in history.
    fn note(&self, kind: NoteKind, text: &str, format: &str) {
        if self.settings.borrow().history {
            let (text, format) = (text.to_owned(), format.to_owned());
            self.history.jobs().run(move |history| history.add_note(kind, &text, &format));
        }
    }

    /// What the buttons of the capture bar and its menu say.
    fn names(&self) -> Vec<Named> {
        let of_drawing = toolset::shortcuts(&self.values.borrow().to_json());
        let named = |action, tip: String, key: Option<String>| Named { action, tip, key: key.unwrap_or_default() };
        let of_tool = |tool: &Tool| {
            let (action, name) = (Action::Tool(*tool), self.text(tool.label));
            if tool.kind == ToolKind::Drawing {
                return named(action, toolset::tip(tool, &name, &of_drawing, false), toolset::shortcut_of(tool, &of_drawing));
            }
            let key = self.shortcut(tool.id);
            named(action, key.as_ref().map_or_else(|| name.clone(), |key| format!("{name}  ({key})")), key.clone())
        };
        let others = [(Action::More, "More tools"), (Action::Color, "Color"), (Action::Close, "Close (Esc)")];
        ALL.iter().map(of_tool).chain(others.map(|(action, tip)| named(action, self.text(tip), None))).collect()
    }

    /// What was chosen while drawing, like the color. By the names in the settings file.
    fn keep_choices(&self, changed: Vec<(&'static str, Value)>) {
        let mut new = self.values.borrow().clone();
        let mut any = false;
        for (name, value) in changed {
            any |= *new.get(name) != value && new.set(name, value);
        }
        if any {
            settings::replace(self, new);
        }
    }

    fn text(&self, text: &str) -> String {
        self.texts.borrow().translate(text).into_owned()
    }

    /// `title` and `body` are English.
    fn tell(&self, title: &str, body: &str) {
        self.show(Message { title: self.text(title), body: self.text(body), ..Default::default() });
    }

    /// `details` are from the system, in its own language.
    fn tell_error(&self, title: &str, body: &str, details: &str) {
        self.log.error(&format!("{title}: {details}"));
        let body = format!("{}\n{details}", self.text(body));
        self.show(Message { kind: Kind::Error, title: self.text(title), body, ..Default::default() });
    }

    fn show(&self, message: Message) {
        self.sounds.play(if message.kind == Kind::Error { Heard::Error } else { Heard::Capture });
        self.show_quietly(message);
    }

    /// Without a sound. A click shows the file.
    fn show_quietly_with(&self, message: Message, path: &Path) {
        let settings = self.settings.borrow().clone();
        match preview::tell(&message, &settings, None) {
            Some(window) => drop(preview::saved(window, Some(path.to_owned()))),
            None => self.tray.borrow().tell(&message.title, &message.body),
        }
    }

    /// Without a sound.
    fn show_quietly(&self, message: Message) {
        let settings = self.settings.borrow().clone();
        if preview::tell(&message, &settings, None).is_none() {
            self.tray.borrow().tell(&message.title, &message.body);
        }
    }

    fn tell_seconds(&self, left: u32) {
        let title = self.texts.borrow().format("Capturing in {0}...", &[Arg::Text(&left.to_string())]);
        self.show(Message { title, ..Default::default() });
    }

    fn grab(&self, monitor: &Monitor, all_monitors: bool) -> Option<(Vec<u32>, Rect)> {
        if self.made_up {
            return Some((vec![0xFF46_82B4; monitor.area.w as usize * monitor.area.h as usize], monitor.area));
        }
        let mut settings = self.settings.borrow().clone();
        settings.all_monitors = all_monitors;
        screen::grab_for(&mut self.card.borrow_mut(), monitor, &settings)
    }

    /// Only for files that can be see-through.
    fn round_corners(&self, image: &mut Image, window: Handle) {
        if !matches!(self.settings.borrow().format, Format::Png | Format::Webp) || !can_read_windows() {
            return;
        }
        let card = self.card.borrow();
        let Some(card) = card.as_ref() else { return };
        match card.read_window(window) {
            Ok(alone) => {
                corners::round(image, &alone);
            }
            // One of a program with more rights, or one that is closed by now.
            Err(why) => self.log.warning(&format!("capture.window-shape: {why}")),
        }
    }

    fn look(&self) -> Look {
        screen::look(Monitor::under_pointer().map_or(1.0, |monitor| monitor.scale))
    }

    /// Or why not, in the language of the user.
    fn copy_text(&self, text: &str) -> Result<(), String> {
        clipboard::copy_text(events::window(), text).map_err(|why| self.text(why))
    }

    /// What was read or picked. When that fails the user is told, and sees the result all the same.
    fn copy_result(&self, text: &str) -> bool {
        let copied = self.copy_text(text);
        if let Err(why) = &copied {
            let body = "OddSnap could not copy this capture result. The result will still be shown and saved when history is enabled.";
            self.tell_error("Copy failed", body, why);
        }
        copied.is_ok()
    }
}

/// From a shortcut, the tray or the bar.
fn start(app: &App, command: &'static str) {
    // Also when something else is going on.
    if matches!(command, RECORD | RECORD_GIF) && recording::is_open() {
        return record::start(app, None);
    }
    match command {
        PIN_LAST => return edit::pin_last(app),
        RECENT => return past::toggle_recent(app),
        TOOLBAR => return quick::toggle(app),
        _ => {}
    }
    if app.overlay.is_open() {
        // An area for something else is being chosen.
        if app.overlay.has_prompt() {
            return;
        }
        // The shortcut of another tool changes to it.
        let tool = if matches!(command, USUAL | AI_REDIRECT) { app.settings.borrow().first_tool } else { command };
        if !tool.starts_with('_') {
            app.overlay.choose_tool(tool);
        }
        return;
    }
    if !is_idle(app) {
        return;
    }
    menu::close();
    app.read_settings();
    // Where these are is only chosen now.
    let is_later = matches!(command, "_scrollCapture" | RECORD | RECORD_GIF);
    let delay = app.settings.borrow().delay;
    if delay == 0 || is_later {
        return begin(app, command);
    }
    app.waiting.set(Some((command, delay)));
    app.tell_seconds(delay);
    events::timer(COUNTDOWN, 1000);
}

/// Whether something can start.
fn is_idle(app: &App) -> bool {
    !(app.is_new.get() || app.leaving.get() || app.waiting.get().is_some() || app.busy.get() || scrolling::is_open())
}

fn count_down(app: &App) {
    let left = app.waiting.get().map(|(command, seconds)| (command, seconds - 1));
    if let Some((_, seconds @ 1..)) = left {
        app.waiting.set(left);
        return app.tell_seconds(seconds);
    }
    events::stop_timer(COUNTDOWN);
    app.waiting.set(None);
    if let Some((command, _)) = left {
        begin(app, command);
    }
}

fn begin_with(app: &App, command: &str, act: impl FnOnce(&App)) {
    idle::wait();
    preview::close_messages();
    *app.process.borrow_mut() = files::process_in_front();
    app.copy_only.set(command == "_copyOnly");
    app.redirects.set(command == AI_REDIRECT);
    act(app);
}

fn begin(app: &App, command: &'static str) {
    begin_with(app, command, |app| match command {
        "_scrollCapture" => scroll::start(app),
        RECORD => record::start(app, None),
        RECORD_GIF => record::start(app, Some(oddsnap_recording::Format::Gif)),
        "_fullscreen" => fullscreen(app, None),
        "_activeWindow" => match window_list::in_front(app.overlay.window) {
            Ok((window, area)) => region(app, area, Some(window)),
            Err(why) => app.show(Message { kind: Kind::Error, title: app.text("Capture error"), body: app.text(why), ..Default::default() }),
        },
        "_lastRegion" => match app.settings.borrow().last_region.filter(is_on_screen) {
            Some(area) => region(app, area, None),
            None => {
                let title = app.text("No previous region");
                let body = app.text("Take a region screenshot first, then use this hotkey again.");
                let action = Some(app.text("Start Region Capture"));
                let message = Message { kind: Kind::Warning, title, body, action, ..Default::default() };
                preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(|| later(USUAL))));
            }
        },
        _ => choose_area(app, command),
    });
}

/// Screens can be gone.
fn is_on_screen(area: &Rect) -> bool {
    let part = Monitor::all().iter().fold(Rect::EMPTY, |all, monitor| all.union(monitor.area)).intersect(*area);
    part.w > 1 && part.h > 1
}

/// Starts it after what happens now, such as a menu or the capture screen going away.
fn later(command: &str) {
    if let Some(command) = COMMANDS.into_iter().find(|other| *other == command) {
        run_here(move |app| start(app, command));
    }
}

fn choose_area(app: &App, command: &str) {
    let began = Instant::now();
    let Some(monitor) = Monitor::under_pointer() else { return };
    let failed = || app.tell_error("Capture error", "OddSnap could not start the capture overlay. Try again, or check capture settings.", "");
    overlay::was_escape_pressed();
    let Some((picture, area)) = app.grab(&monitor, app.settings.borrow().all_monitors) else { return failed() };
    let tool = if command.starts_with('_') || command == USUAL { app.settings.borrow().first_tool } else { command };
    let adjust = app.settings.borrow().adjust.then(|| [app.text("Capture"), app.text("Cancel")]);
    let detail = format!("{}x{} mode={tool}", area.w, area.h);
    app.log.took("perf.capture.overlay-screenshot", began.elapsed(), 80, &detail);
    app.area.set(area);
    let right_to_left = app.texts.borrow().language.right_to_left;
    let start = Start { tool, names: app.names(), right_to_left, adjust, prompt: None, settings: edit::settings_of_app(), words: edit::words() };
    let is_open = app.overlay.open(&monitor, area, picture, &app.settings.borrow(), start);
    if !is_open {
        return failed();
    }
    app.log.took("perf.capture.overlay-shown", began.elapsed(), 0, &detail);
}

/// All screens. `frozen` is what the capture screen covered, which stays as it was then.
fn fullscreen(app: &App, frozen: Option<(&[u32], Rect)>) {
    let everything = Monitor::all().iter().fold(Rect::EMPTY, |all, m| all.union(m.area));
    if let Some((pixels, area)) = frozen.filter(|(_, area)| *area == everything) {
        return keep(app, Image { pixels: pixels.to_vec(), width: area.w, height: area.h });
    }
    let Some((mut pixels, all)) = Monitor::under_pointer().and_then(|monitor| app.grab(&monitor, true)) else {
        return app.tell_error("Capture error", "OddSnap could not capture the screen. Try again, or choose another capture mode.", "");
    };
    if let Some((frozen, area)) = frozen.filter(|(_, area)| area.intersect(all) == *area) {
        for (y, row) in frozen.chunks_exact(area.w as usize).enumerate() {
            let start = (area.y - all.y) as usize + y;
            pixels[start * all.w as usize + (area.x - all.x) as usize..][..row.len()].copy_from_slice(row);
        }
    }
    keep(app, Image { pixels, width: all.w, height: all.h });
}

/// A part of the screen that is known already.
fn region(app: &App, area: Rect, window: Option<Handle>) {
    let taken = Monitor::under_pointer().and_then(|monitor| app.grab(&monitor, true)).and_then(|(pixels, all)| {
        let area = area.intersect(all);
        let part = Rect::new(area.x - all.x, area.y - all.y, area.w, area.h);
        Image::cut(&pixels, all.w, &Outcome::Area(part))
    });
    match taken {
        Some(mut image) if image.width > 1 && image.height > 1 => {
            // Only a window that is on the screen completely has all of its corners in the picture.
            if let Some(window) = window.filter(|_| (image.width, image.height) == (area.w, area.h)) {
                app.round_corners(&mut image, window);
            }
            keep(app, image)
        }
        _ => app.tell("Capture error", "Active window is out of bounds. Use region capture or move the window onscreen."),
    }
}

fn click(app: &Rc<App>) {
    if recording::is_open() {
        return start(app, RECORD);
    }
    match CLICKS.get(app.values.borrow().int("TrayLeftClickAction") as usize).unwrap_or(&CLICKS[0]).0 {
        "settings" => settings::open(app, None),
        "menu" => tray_menu(app),
        "history" => settings::open(app, Some("History")),
        "" => {}
        command => start(app, command),
    }
}

/// From the command line, of this start or a later one.
fn do_asked(app: &Rc<App>, asked: &Asked) {
    let command = match asked.command {
        Command::OpenSettings => return settings::open(app, None),
        Command::Capture => USUAL,
        Command::Fullscreen => "_fullscreen",
        Command::ActiveWindow => "_activeWindow",
        Command::LastRegion => "_lastRegion",
        Command::CopyOnly => "_copyOnly",
        Command::Text => "ocr",
        Command::Color => "picker",
        Command::Scan => "scan",
        Command::Sticker => "sticker",
        Command::Scroll => "_scrollCapture",
        Command::Record => RECORD,
        Command::RecordGif => RECORD_GIF,
        Command::History => return settings::open(app, Some("History")),
        Command::RecentCaptures => return past::show_recent(),
        Command::PinLast => return match &asked.picture {
            Some(picture) => edit::open_any(app, Some(picture.clone()), edit::For::Pinning),
            None => edit::pin_last(app),
        },
        Command::OpenPicture => return edit::open_any(app, asked.picture.clone(), edit::For::Editing),
        Command::EditCopied => return edit::open_copied(app, edit::For::Editing),
        Command::PinCopied => return edit::open_copied(app, edit::For::Pinning),
        Command::Toolbar => TOOLBAR,
    };
    // The others are read when they start.
    start(app, command);
}

/// What starts a capture, in the order of the user.
fn capture_tools(app: &App) -> Vec<Tool> {
    let settings = app.settings.borrow();
    let tools = arrange(settings.tool_order.as_deref(), settings.enabled_tools.as_deref());
    tools.into_iter().filter(|tool| tool.kind != ToolKind::Drawing && COMMANDS.contains(&tool.id)).collect()
}

fn tray_menu(app: &Rc<App>) {
    let mut items: Vec<Item> = capture_tools(app).iter().map(|tool| Item {
        id: COMMANDS.iter().position(|c| *c == tool.id).unwrap_or(0) + 1, text: app.text(tool.label), shortcut: app.shortcut(tool.id).unwrap_or_default(), icon: icon_of(tool.id), ..Default::default()
    }).collect();
    if let Some(paused) = recording::is_paused() {
        let stop = COMMANDS.iter().position(|command| *command == RECORD).unwrap_or(0) + 1;
        items.retain(|item| item.id != stop);
        let (text, icon) = if paused { ("Resume", "play") } else { ("Pause", "pause") };
        items.splice(0..0, [
            Item { id: stop, text: app.text("Stop recording"), icon: "stopSquare", ..Default::default() },
            Item { id: PAUSE, text: app.text(text), icon, ..Default::default() },
            Item::default(),
        ]);
    }
    let mut add = |id, text: &str, icon| items.push(Item { id, text: app.text(text), icon, ..Default::default() });
    add(0, "", "");
    add(OPEN_PICTURE, "Open image...", "addImage");
    if clipboard_read::has_picture() {
        add(EDIT_COPIED, "Edit copied image", "edit");
        add(PIN_COPIED, "Pin copied image", "pin");
    }
    add(0, "", "");
    add(SETTINGS, "Settings", "gear");
    add(SHOW_RECENT, "Recent captures", "folder");
    add(SHOW_HISTORY, "History", "folder");
    add(0, "", "");
    items.push(Item { id: QUIT, text: app.text("Quit"), icon: "close", ..Default::default() });
    match menu::show(events::window(), &items, menu::pointer(), TPM_LEFTALIGN, &app.look()) {
        Some(QUIT) => quit(app),
        Some(OPEN_PICTURE) => edit::open_any(app, None, edit::For::Editing),
        Some(EDIT_COPIED) => edit::open_copied(app, edit::For::Editing),
        Some(PIN_COPIED) => edit::open_copied(app, edit::For::Pinning),
        Some(SHOW_RECENT) => past::show_recent(),
        Some(SHOW_HISTORY) => settings::open(app, Some("History")),
        Some(PAUSE) => recording::toggle_pause(),
        Some(SETTINGS) => settings::open(app, None),
        Some(id) => later(COMMANDS[id - 1]),
        None => {}
    }
}

fn quit(app: &Rc<App>) {
    if app.leaving.get() {
        // Asking a second time does not wait for the recording any longer.
        app.hurries.set(true);
        return events::quit();
    }
    let app = app.clone();
    edit::may_quit(&app.clone(), move |quits| {
        if quits {
            record::end(&app);
            is_ready_to_leave(&app);
        }
    });
}

/// The icon stays until a recording is written, so the user can still say not to wait.
fn is_ready_to_leave(app: &App) {
    if record::is_writing(app) {
        return events::timer(LEAVING, 100);
    }
    events::stop_timer(LEAVING);
    events::quit();
}

fn finish(outcome: Outcome, capture: &CaptureBoard) {
    idle::wait();
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    app.keep_choices(capture.settings());
    let mode = CAPTURE_MODES.iter().find(|(tool, _)| *tool == capture.screen().tool());
    if let Some((_, mode)) = mode.filter(|_| !capture.screen().has_prompt()) {
        app.set(&[("LastCaptureMode", *mode)]);
    }
    let (Image { pixels, width, .. }, frozen) = (capture.picture(), capture.frozen());
    let width = *width;
    if let Outcome::Color(at) = outcome {
        let pixels = &frozen.pixels;
        let color = labels::hex(pixels[(at.y * width + at.x) as usize]);
        app.sounds.play(Heard::Color);
        app.note(NoteKind::Color, &color, "");
        let title = app.text(if app.copy_result(&color) { "Color copied" } else { "Color picked" });
        let [b, g, r, _] = pixels[(at.y * width + at.x) as usize].to_le_bytes();
        app.show_quietly(Message { title, body: color, color: Some(Color::rgb(r, g, b)), ..Default::default() });
        return;
    }
    if let Outcome::Use(what @ ("ocr" | "scan"), area) = outcome {
        let Some(image) = Image::cut(pixels, width, &Outcome::Area(area)) else { return };
        if what == "scan" {
            app.sounds.play(Heard::Scan);
            app.show_quietly(Message { title: app.text("Scan"), body: app.text("Reading code..."), ..Default::default() });
        }
        if what == "ocr" {
            return read_text(&app, image);
        }
        in_background(was_read, move || {
            Read::Code(caught::attempt(|| oddsnap_reading::find(&image).map(|code| {
                let picture = oddsnap_reading::draw(&code);
                (code, picture)
            })))
        });
        return;
    }
    if let Outcome::Use("sticker", area) = outcome {
        if let Some(image) = Image::cut(pixels, width, &Outcome::Area(area)) {
            sticker::make(&app, image);
        }
        return;
    }
    if outcome == Outcome::Cancelled {
        app.wanted.take();
        return;
    }
    if let Outcome::Prepared(area, format, put) = outcome {
        let all = app.area.get();
        let on_screen = |r: Rect| Rect::new(r.x + all.x, r.y + all.y, r.w, r.h);
        if app.wanted.borrow().is_none() {
            return scroll::chosen(&app, on_screen(area));
        }
        return record::chosen(&app, on_screen(area), format, put.map(on_screen));
    }
    let all = app.area.get();
    let on_screen = |area: &Rect| Rect::new(area.x + all.x, area.y + all.y, area.w, area.h);
    if app.settings.borrow().animations && preview::animations_are_on() && !recording::is_open() {
        match &outcome {
            Outcome::Area(area) => flash::show(on_screen(area), Shape::Plain),
            Outcome::Window(area) => flash::show(on_screen(area), Shape::Round),
            Outcome::Shape(points) => {
                if let Some(area) = oddsnap_core::shape::bounds(points) {
                    let points = points.iter().map(|p| Point { x: p.x - area.x, y: p.y - area.y }).collect();
                    flash::show(on_screen(&area), Shape::Drawn(points));
                }
            }
            _ => {}
        }
    }
    match &outcome {
        Outcome::Start("_fullscreen") => return fullscreen(&app, Some((pixels, app.area.get()))),
        Outcome::Start(command) => return later(command),
        Outcome::Area(area) | Outcome::Window(area) => {
            app.set(&[
                ("LastCaptureRegionX", area.x + all.x),
                ("LastCaptureRegionY", area.y + all.y),
                ("LastCaptureRegionWidth", area.w),
                ("LastCaptureRegionHeight", area.h),
            ]);
        }
        _ => {}
    }
    let Some(mut image) = Image::cut(pixels, width, &outcome) else { return };
    let mut document = match &outcome {
        Outcome::Area(area) | Outcome::Window(area) => capture.document(*area),
        _ => None,
    };
    if let Outcome::Window(area) = &outcome {
        if let Some(window) = window_list::at(on_screen(area)) {
            app.round_corners(&mut image, window);
            if let Some(document) = &mut document {
                app.round_corners(&mut document.picture.image, window);
            }
        }
    }
    keep_with(&app, image, document);
}

fn read_text(app: &App, image: Image) {
    let settings = app.settings.borrow().clone();
    let system = this_pc::language();
    let log = app.log.clone();
    in_background(was_read, move || Read::Text(read_words(&log, ocr::read, &image, &settings.ocr_language, content_code(&settings.language, &system))));
}

/// Slow. `chosen` and `own` are as in `ocr::read`.
fn read_words(log: &Log, read: fn(&Image, &str, &str) -> Result<String, String>, image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    let began = Instant::now();
    let read = read(image, chosen, own);
    log.took("perf.ocr.recognize", began.elapsed(), 250, &format!("{}x{}", image.width, image.height));
    read
}

/// Copies, saves and shows it, as the settings say, or opens it in the editor first.
fn keep(app: &App, image: Image) {
    keep_with(app, image, None);
}

/// `document` is the same with its drawings apart.
fn keep_with(app: &App, image: Image, document: Option<Document>) {
    // An AI gets it at once, and the editor would save one that is only copied.
    if app.values.borrow().is_on("OpenEditorAfterCapture") && !app.copy_only.get() && !app.redirects.get() {
        return edit::open_new(app, image, document);
    }
    keep::keep(app, image, keep::With { document, ..Default::default() });
}

/// Does something slow on another thread, and then the rest here with what it gave.
fn in_background<T: Send + 'static>(then: impl FnOnce(&Rc<App>, T) + Send + 'static, act: impl FnOnce() -> T + Send + 'static) {
    std::thread::spawn(move || {
        let result = act();
        run_here(move |app| then(app, result));
    });
}

/// From any thread.
fn run_here(act: impl FnOnce(&Rc<App>) + Send + 'static) {
    events::post(move || {
        // Not borrowed any more when a menu or a capture lets more of these run.
        let app = APP.with(|app| app.borrow().clone());
        if let Some(app) = app {
            act(&app);
        }
    });
}

fn was_read(app: &Rc<App>, read: Read) {
    match read {
        Read::Text(Err(why)) => {
            app.tell_error("OCR error", "OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR.", &why)
        }
        Read::Text(Ok(text)) if text.trim().is_empty() => app.tell("OCR", "No text found"),
        Read::Text(Ok(text)) => {
            app.sounds.play(Heard::Text);
            app.note(NoteKind::Text, &text, "");
            if !app.values.borrow().is_on("OcrAutoCopyToClipboard") {
                return small::show_text(app, text);
            }
            match app.copy_result(&text) {
                true => app.show_quietly(Message { title: app.text("OCR copied"), body: short(&text, 80), ..Default::default() }),
                false => {
                    app.tell("OCR ready", "Clipboard copy failed.");
                    small::show_text(app, text);
                }
            }
        }
        Read::Code(Err(why)) => app.tell_error("Scan failed", "OddSnap could not scan this region. Try a clearer QR/barcode region.", &why),
        Read::Code(Ok(None)) => app.tell("Scan", "No QR/barcode found"),
        Read::Code(Ok(Some((code, picture)))) => {
            app.note(NoteKind::Code, &code.text, code.format);
            let title = app.text(match (code.format == "QR_CODE", app.copy_result(&code.text)) {
                (true, true) => "QR Code copied",
                (true, false) => "QR Code found",
                (false, true) => "Barcode copied",
                (false, false) => "Barcode found",
            });
            let end = code.text.char_indices().nth(100).map(|(end, _)| end);
            let body = end.map_or(code.text.clone(), |end| format!("{}...", &code.text[..end]));
            app.show(Message { title, body, picture, ..Default::default() });
        }
    }
}

/// The first one from before there were tools is the usual capture, whatever tool that is.
fn of_shortcut(id: i32) -> &'static str {
    let command = usize::try_from(id - 1).ok().and_then(|i| COMMANDS.get(i)).copied();
    command.filter(|command| *command != "rect").unwrap_or(USUAL)
}

fn happened(event: Event) {
    // Not borrowed any more when a menu or a capture lets more of these come.
    let Some(app) = APP.with(|app| app.try_borrow().ok().and_then(|app| app.clone())) else { return };
    match event {
        // Someone chooses a new shortcut, and this can be one that is used already.
        Event::Keys(modifiers, key) => drop(oddsnap_settings_window::takes_shortcut(modifiers, key)),
        Event::Shortcut { modifiers, key, .. } if oddsnap_settings_window::takes_shortcut(modifiers, key) => {}
        Event::Shortcut { id, .. } => start(&app, of_shortcut(id)),
        Event::Click(Mouse::Left) => click(&app),
        Event::Click(Mouse::Middle) => settings::open(&app, Some("History")),
        Event::Click(Mouse::Right) => tray_menu(&app),
        Event::IconGone => app.tray.borrow().add(),
        Event::LooksChanged => app.show_state_and_previews(),
        Event::Timer(idle::REST) => {
            if idle::rest(&app) {
                events::stop_timer(idle::REST);
            }
        }
        Event::Timer(SAVE_SETTINGS) => app.save_settings(),
        Event::Timer(sounds::RESTS) => sounds::preview(&app),
        Event::Timer(record::ENCODING) => record::is_encoding(&app),
        Event::Timer(LEAVING) => is_ready_to_leave(&app),
        Event::Timer(past::REREAD) => past::reread(&app),
        Event::Timer(_) => count_down(&app),
        Event::Ends => {
            oddsnap_settings_window::close();
            record::leave(&app);
            app.save_settings();
        }
    }
}
