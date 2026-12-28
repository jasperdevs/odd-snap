//! Waits for the shortcut or a click on the icon, and starts a capture.

mod record;
mod scroll;
mod settings;
mod sounds;
mod sticker;
mod updates;

use crate::graphics_card::GraphicsCard;
use crate::history::{self, Worker};
use crate::program::Program;
use crate::flash::{self, Shape};
use crate::overlay::{Overlay, Start};
use crate::screen::{self, Monitor};
use crate::tray::{self, Tray};
use crate::menu::{self, Item};
use crate::{clipboard, files, ocr, preview, recording, scrolling, window_list};
use oddsnap_core::bar::Action;
use oddsnap_core::capture::Outcome;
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
use oddsnap_core::tools::{arrange, icon_of, Kind as ToolKind, Tool};
use oddsnap_history::{Kind as Captured, NoteKind};
use oddsnap_languages::{content_code, Arg, Texts};
use oddsnap_pages::{Usual, Value, Values};
use oddsnap_reading::Code;
use oddsnap_recording::ffmpeg::Finder;
use oddsnap_recording::settings::RecordingSettings;
use oddsnap_recording::windows::screen::can_read_windows;
use oddsnap_setup::{Asked, Command};
use oddsnap_sounds::{Event as Heard, Held, Sounds};
use oddsnap_uploads::Stop;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A capture was saved on another thread. It brings the window of the preview and a `Saved`.
const SAVED: u32 = WM_APP + 2;

/// Text or a code was read on another thread. It brings a `Read`.
const READ: u32 = WM_APP + 3;

/// To do something a bit later, when the capture screen is gone. It brings a place in `COMMANDS`.
const START: u32 = WM_APP + 4;
const COUNTDOWN: usize = 1;
const SAVE_SETTINGS: usize = 2;

/// What a shortcut or a menu can start. These have the names from the settings file.
const COMMANDS: [&str; 15] =
    ["rect", "free", "center", "ocr", "picker", "scan", "sticker", "_fullscreen", "_activeWindow", "_lastRegion", "_copyOnly", "_scrollCapture", RECORD, RECORD_GIF, USUAL];
/// Starts a recording, or ends the one that runs.
const RECORD: &str = "_record";
const RECORD_GIF: &str = "_recordGif";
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
/// Another start of the program passed something on. It brings a `String`.
const ASKED: u32 = WM_APP + 11;
const QUIT: usize = 100;
const PAUSE: usize = 101;
const SETTINGS: usize = 102;

enum Read {
    Text(Result<String, String>),
    /// Its picture is for the message.
    Code(Option<(Code, Option<Image>)>),
}

/// Where it is, or why not and the picture, which is then nowhere else.
type Saved = Result<PathBuf, (std::io::Error, Image)>;

struct App {
    program: Program,
    updates: updates::Updates,
    overlay: Overlay,
    settings_file: PathBuf,
    /// Everything in the settings file.
    values: Rc<RefCell<Values>>,
    /// When the file was read or written.
    values_from: Cell<Option<SystemTime>>,
    /// The same, ready for use.
    settings: RefCell<Settings>,
    history: Worker,
    log: Arc<Log>,
    texts: RefCell<Rc<Texts>>,
    /// What starts when the countdown ends, and how many seconds that is.
    waiting: Cell<Option<(&'static str, u32)>>,
    /// The next capture goes only to the clipboard.
    copy_only: Cell<bool>,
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
    ffmpeg: Finder,
    /// While the area for a recording is chosen.
    wanted: RefCell<Option<record::Wanted>>,
    /// What has to be done with the recording that runs when it is over.
    improving: RefCell<Option<(RecordingSettings, Option<PathBuf>)>>,
    /// Recordings that are being written.
    working: RefCell<Vec<std::thread::JoinHandle<()>>>,
    leaving: Cell<bool>,
    sounds: Arc<Sounds>,
    /// None are heard while the sound of the PC is recorded.
    held: RefCell<Option<Held>>,
    /// For what still works on other threads when the program ends.
    stop: Stop,
    /// What Explorer sends to all windows when it started again.
    explorer_started: u32,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    static TRAY_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub fn use_real_pixels() {
    // SAFETY: called before there are any windows.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// What another start was asked, on any thread.
pub type Hear = Box<dyn Fn(&str) + Send>;

/// `asked` is what this start was asked. `listen` gets what takes that of later ones.
pub fn run(program: Program, asked: Option<Asked>, made_up: bool, listen: impl FnOnce(Hear)) -> ExitCode {
    let settings_file = program.places.settings();
    let window = tray::make_window(Some(on_message));
    TRAY_WINDOW.set(window);
    if window.is_null() {
        return ExitCode::FAILURE;
    }
    let Some(overlay) = Overlay::new(finish, more_tools) else { return ExitCode::FAILURE };
    let log = Arc::new(Log::new(program.places.logs(), files::now));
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
    let settings = Settings::from(&values.to_json(), &program.places.captures);
    let ffmpeg = Finder::new(vec![program.places.data.clone()]);
    let app = App {
        overlay,
        ffmpeg,
        wanted: RefCell::default(),
        improving: RefCell::default(),
        working: RefCell::default(),
        leaving: Cell::default(),
        stop: Stop::default(),
        sounds: sounds::new(&values, &log),
        held: RefCell::default(),
        texts: RefCell::new(Rc::new(Texts::new(&settings.language, &system_language()))),
        waiting: Cell::default(),
        copy_only: Cell::default(),
        area: Cell::new(Rect::EMPTY),
        busy: Cell::default(),
        values: Rc::new(RefCell::new(values)),
        values_from: Cell::new(changed(&settings_file)),
        history: Worker::new(program.history(), log.clone()),
        updates: updates::Updates::new(&program),
        program,
        log,
        settings: RefCell::new(settings),
        settings_file,
        process: RefCell::default(),
        card: RefCell::new(GraphicsCard::new()),
        made_up,
        tray: RefCell::new(Tray::new(window, "OddSnap")),
        // SAFETY: the text lives as long as the call.
        explorer_started: unsafe { RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()) },
    };
    let app = Rc::new(app);
    app.log.turn(app.values.borrow().is_on("WriteDiagnosticLogs"));
    APP.set(Some(app.clone()));
    app.show_state();
    take_shortcuts(&app);
    if !made_up {
        updates::look_soon(&app);
        let window = window as isize;
        listen(Box::new(move |message| {
            let message = Box::into_raw(Box::new(message.to_owned()));
            // SAFETY: as in `in_background`.
            unsafe {
                if PostMessageW(window as HWND, ASKED, 0, message as LPARAM) == 0 {
                    drop(Box::from_raw(message));
                }
            }
        }));
    }
    if let Some(asked) = asked {
        do_asked(&app, &asked);
    }
    drop(app);
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if !oddsnap_settings_window::takes(&message) {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    if let Some(app) = APP.with(|app| app.borrow().clone()) {
        // It saves what was typed last.
        oddsnap_settings_window::close();
        app.updates.stop();
        app.stop.cancel();
        scrolling::cancel();
        record::leave(&app);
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

fn take_shortcuts(app: &App) {
    // On a hidden desktop they would still be taken from the user.
    if app.made_up {
        return;
    }
    let mut failed = Vec::new();
    for (i, command) in COMMANDS.iter().enumerate() {
        let (modifiers, key) = app.values.borrow().shortcut(command);
        // SAFETY: the window belongs to this thread. The first one can be from before a change.
        unsafe { UnregisterHotKey(TRAY_WINDOW.get(), i as i32 + 1) };
        // SAFETY: as above.
        if key != 0 && unsafe { RegisterHotKey(TRAY_WINDOW.get(), i as i32 + 1, modifiers | MOD_NOREPEAT, key) } == 0 {
            let name = oddsnap_core::tools::ALL.iter().find(|tool| tool.id == *command).map_or("Capture", |tool| tool.label);
            failed.push(format!("{} ({})", app.text(name), app.shortcut(command).unwrap_or_default()));
        }
    }
    if !failed.is_empty() {
        let body = app.texts.borrow().format("{0} - already in use by another app", &[Arg::Text(&failed.join(", "))]);
        app.show(Message { kind: Kind::Warning, title: app.text("Hotkey conflict"), body, ..Default::default() });
    }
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
            self.texts.replace(Rc::new(Texts::new(&settings.language, &system_language())));
        }
        self.settings.replace(settings);
        sounds::set(&self.sounds, values);
        // SAFETY: a message with only numbers. Not at once, because `values` can be old here.
        unsafe { PostMessageW(TRAY_WINDOW.get(), WM_THEMECHANGED, 0, 0) };
        self.log.turn(values.is_on("WriteDiagnosticLogs"));
    }

    /// Saves and uses these, which are not in `values` yet. The user is told when that fails.
    fn write_settings(&self, new: &mut Values) -> bool {
        if let Err(why) = new.save(&self.settings_file) {
            self.tell_error("Settings save failed", "OddSnap could not write settings.", &why.to_string());
            return false;
        }
        // SAFETY: the window belongs to this thread. What waited to be saved is in these too.
        unsafe { KillTimer(TRAY_WINDOW.get(), SAVE_SETTINGS) };
        self.values_from.set(changed(&self.settings_file));
        let shortcuts = |values: &Values| COMMANDS.map(|command| values.shortcut(command));
        if shortcuts(new) != shortcuts(&self.values.borrow()) {
            // SAFETY: a message with only numbers.
            unsafe { PostMessageW(TRAY_WINDOW.get(), settings::CHANGED, 0, 0) };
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
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(TRAY_WINDOW.get(), SAVE_SETTINGS, 350, None) };
        }
    }

    fn save_settings(&self) {
        // SAFETY: as above. Without the timer everything is saved.
        if unsafe { KillTimer(TRAY_WINDOW.get(), SAVE_SETTINGS) } == 0 {
            return;
        }
        // Someone else wrote it in the meantime, and what they changed counts.
        if changed(&self.settings_file) != self.values_from.get() {
            return;
        }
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

    /// Keeps text, a color or a code in history.
    fn note(&self, kind: NoteKind, text: &str, format: &str) {
        if self.settings.borrow().history {
            let (text, format) = (text.to_owned(), format.to_owned());
            self.history.jobs().run(move |history| history.add_note(kind, &text, &format));
        }
    }

    fn tip(&self, action: &Action) -> String {
        match action {
            Action::Tool(tool) => match self.shortcut(tool.id) {
                Some(shortcut) => format!("{}  ({shortcut})", self.text(tool.label)),
                None => self.text(tool.label),
            },
            Action::More => self.text("More tools"),
            Action::Color => self.text("Color"),
            Action::Close => self.text("Close (Esc)"),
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
    fn round_corners(&self, image: &mut Image, window: HWND) {
        if !matches!(self.settings.borrow().format, Format::Png) || !can_read_windows() {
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

    fn copy_text(&self, text: &str) -> bool {
        clipboard::copy_text(TRAY_WINDOW.get(), text)
    }
}

/// The language of Windows, such as "fr-FR".
fn system_language() -> String {
    let mut name = [0u16; 85];
    // SAFETY: Windows writes at most this many characters.
    let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..(length - 1).max(0) as usize])
}

/// From a shortcut, the tray or the bar.
fn start(app: &App, command: &'static str) {
    // Also when something else is going on.
    if matches!(command, RECORD | RECORD_GIF) && recording::is_open() {
        return record::start(app, None);
    }
    if app.overlay.is_open() {
        // An area for something else is being chosen.
        if app.overlay.has_prompt() {
            return;
        }
        // The shortcut of another tool changes to it.
        let tool = if command == USUAL { app.settings.borrow().first_tool } else { command };
        if !tool.starts_with('_') {
            app.overlay.choose_tool(tool);
        }
        return;
    }
    if app.waiting.get().is_some() || app.busy.get() || scrolling::is_open() {
        return;
    }
    menu::close();
    app.read_settings();
    let delay = app.settings.borrow().delay;
    if delay == 0 {
        return begin(app, command);
    }
    app.waiting.set(Some((command, delay)));
    app.tell_seconds(delay);
    // SAFETY: the window belongs to this thread.
    unsafe { SetTimer(TRAY_WINDOW.get(), COUNTDOWN, 1000, None) };
}

fn count_down(app: &App) {
    let left = app.waiting.get().map(|(command, seconds)| (command, seconds - 1));
    if let Some((_, seconds @ 1..)) = left {
        app.waiting.set(left);
        return app.tell_seconds(seconds);
    }
    // SAFETY: the window belongs to this thread.
    unsafe { KillTimer(TRAY_WINDOW.get(), COUNTDOWN) };
    app.waiting.set(None);
    if let Some((command, _)) = left {
        begin(app, command);
    }
}

fn begin(app: &App, command: &'static str) {
    preview::close_messages();
    *app.process.borrow_mut() = files::process_in_front();
    app.copy_only.set(command == "_copyOnly");
    match command {
        "_scrollCapture" => scroll::start(app),
        RECORD => record::start(app, None),
        RECORD_GIF => record::start(app, Some(oddsnap_recording::Format::Gif)),
        "_fullscreen" => fullscreen(app, None),
        "_activeWindow" => match window_list::in_front(app.overlay.window) {
            Ok((window, area)) => region(app, area, Some(window)),
            Err(why) => app.show(Message { kind: Kind::Error, title: app.text("Capture error"), body: app.text(why), ..Default::default() }),
        },
        "_lastRegion" => match app.settings.borrow().last_region {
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
    }
}

/// Starts it after what happens now, such as a menu or the capture screen going away.
fn later(command: &str) {
    if let Some(i) = COMMANDS.iter().position(|c| *c == command) {
        // SAFETY: a message with only a number.
        unsafe { PostMessageW(TRAY_WINDOW.get(), START, i, 0) };
    }
}

fn choose_area(app: &App, command: &str) {
    let Some(monitor) = Monitor::under_pointer() else { return };
    let Some((picture, area)) = app.grab(&monitor, app.settings.borrow().all_monitors) else {
        return app.tell_error("Capture error", "OddSnap could not start the capture overlay. Try again, or check capture settings.", "");
    };
    let tool = if command.starts_with('_') || command == USUAL { app.settings.borrow().first_tool } else { command };
    let adjust = app.settings.borrow().adjust.then(|| [app.text("Capture"), app.text("Cancel")]);
    app.area.set(area);
    app.overlay.open(&monitor, area, picture, &app.settings.borrow(), Start { tool, tip: &|action| app.tip(action), adjust, prompt: None });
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
fn region(app: &App, area: Rect, window: Option<HWND>) {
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
        // Not moved yet.
        "" | "history" => {}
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
        other => return app.log.warning(&format!("commands: {other:?} is not moved yet")),
    };
    // The others are read when they start.
    start(app, command);
}

/// The menu with what is not on the bar.
fn more_tools(tools: &[Tool], chosen: &str, at: Point) -> Option<&'static str> {
    let app = APP.with(|a| a.borrow().clone())?;
    let item = |(i, tool): (usize, &Tool)| Item { id: i + 1, text: app.text(tool.label), shortcut: app.shortcut(tool.id).unwrap_or_default(), icon: icon_of(tool.id), chosen: tool.id == chosen };
    let items: Vec<Item> = tools.iter().enumerate().map(item).collect();
    let look = app.look();
    menu::show(app.overlay.window, &items, at, true, &look).map(|id| tools[id - 1].id)
}

fn tray_menu(app: &Rc<App>) {
    let settings = app.settings.borrow().clone();
    let tools = arrange(settings.tool_order.as_deref(), settings.enabled_tools.as_deref());
    let works = |tool: &&Tool| tool.kind != ToolKind::Drawing && COMMANDS.contains(&tool.id);
    let mut items: Vec<Item> = tools.iter().filter(works).map(|tool| Item {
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
    items.push(Item::default());
    items.push(Item { id: SETTINGS, text: app.text("Settings"), icon: "gear", ..Default::default() });
    items.push(Item { id: QUIT, text: app.text("Quit"), icon: "close", ..Default::default() });
    match menu::show(TRAY_WINDOW.get(), &items, menu::pointer(), false, &app.look()) {
        // SAFETY: takes only a number.
        Some(QUIT) => unsafe { PostQuitMessage(0) },
        Some(PAUSE) => recording::toggle_pause(),
        Some(SETTINGS) => settings::open(app, None),
        Some(id) => later(COMMANDS[id - 1]),
        None => {}
    }
}

fn finish(outcome: Outcome, pixels: &[u32], width: i32) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    if let Outcome::Color(at) = outcome {
        let color = labels::hex(pixels[(at.y * width + at.x) as usize]);
        app.sounds.play(Heard::Color);
        app.note(NoteKind::Color, &color, "");
        let title = app.text(if app.copy_text(&color) { "Color copied" } else { "Color picked" });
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
        let settings = app.settings.borrow().clone();
        let system = system_language();
        in_background(READ, 0, move || match what {
            "ocr" => Read::Text(ocr::read(&image, &settings.ocr_language, content_code(&settings.language, &system))),
            _ => Read::Code(oddsnap_reading::find(&image).map(|code| {
                let picture = oddsnap_reading::draw(&code);
                (code, picture)
            })),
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
    if let Outcome::Window(area) = &outcome {
        if let Some(window) = window_list::at(on_screen(area)) {
            app.round_corners(&mut image, window);
        }
    }
    keep(&app, image);
}

/// Copies, saves and shows it, as the settings say.
fn keep(app: &App, image: Image) {
    keep_as(app, image, None);
}

/// `sticker` is for one.
fn keep_as(app: &App, image: Image, sticker: Option<sticker::Extra>) {
    let mut settings = app.settings.borrow().clone();
    if sticker.is_some() {
        // Only this one can be see-through everywhere.
        settings.format = Format::Png;
    }
    if app.copy_only.take() {
        (settings.copy, settings.save, settings.history, settings.show_in_folder) = (true, false, false, false);
    }
    let mut path = settings.save.then(|| files::name_for(&image, &settings, &app.process.borrow(), if sticker.is_some() { "_sticker" } else { "" }));
    if settings.save && settings.ask_name {
        app.busy.set(true);
        path = files::ask_where_to_save(TRAY_WINDOW.get(), path.as_deref());
        app.busy.set(false);
        // The capture is not wanted after all.
        if path.is_none() {
            return;
        }
    }
    let is_copied = settings.copy && clipboard::copy(TRAY_WINDOW.get(), &image);
    if settings.copy && !is_copied {
        app.tell_error("Copy failed", "OddSnap could not copy the capture. The result flow will continue.", "");
    }
    let shown = if settings.preview || !(is_copied || settings.save || settings.history) {
        app.sounds.play(Heard::Capture);
        preview::show(Rc::new(image.clone()), &settings, settings.pin_previews)
    } else {
        if sticker.is_some() {
            app.tell(if is_copied { "Sticker copied" } else { "Sticker ready" }, "");
        }
        None
    };
    if settings.save || settings.history {
        // The preview does not wait for it.
        let (jobs, log) = (app.history.jobs(), app.log.clone());
        let (retention, recycle) = (app.values.borrow().int("HistoryRetention"), app.values.borrow().is_on("HistoryRetentionRecyclesFiles"));
        in_background(SAVED, shown.unwrap_or(null_mut()) as usize, move || -> Saved {
            let saved = store(&image, path, &settings, sticker, &jobs, &log).map_err(|why| (why, image));
            history::forget_old(&jobs, retention, recycle);
            saved
        });
    }
}

/// Saves it as a file and in history. Without a file it is only in history.
fn store(image: &Image, path: Option<PathBuf>, settings: &Settings, sticker: Option<sticker::Extra>, jobs: &history::Jobs, log: &Arc<Log>) -> std::io::Result<PathBuf> {
    let (width, height) = (image.width, image.height);
    if let Some(path) = path {
        files::save_to(image, &path, settings.jpeg_quality)?;
        if settings.history {
            let name = path.to_string_lossy().into_owned();
            let log = log.clone();
            let provider = sticker.as_ref().map(|sticker| sticker.provider.clone());
            jobs.run(move |history| {
                let kind = if provider.is_some() { Captured::Sticker } else { Captured::Image };
                if let Err(why) = history.track(&name, width, height, kind, provider.as_deref()) {
                    log.error(&format!("history.track: {why}"));
                }
            });
        }
        keep_document(sticker, &path, log);
        return Ok(path);
    }
    let (bytes, ending) = image
        .file(settings.format, settings.jpeg_quality)
        .map(|bytes| (bytes, settings.format.ending()))
        .ok_or_else(|| std::io::Error::other("this picture cannot be saved in the chosen format"))?;
    let provider = sticker.as_ref().map(|sticker| sticker.provider.clone());
    let entry = jobs.ask(move |history| match provider {
        Some(provider) => history.save_sticker(&bytes, width, height, Some(&provider)),
        None => history.save_capture(&bytes, ending, width, height),
    });
    let entry = entry.ok_or_else(|| std::io::Error::other("history could not be read"))??;
    let path = PathBuf::from(&entry.path);
    keep_document(sticker, &path, log);
    Ok(path)
}

/// So the sticker can be changed later. Without it that is only less good.
fn keep_document(sticker: Option<sticker::Extra>, path: &Path, log: &Log) {
    let Some(sticker::Extra { document: Some(document), folder, .. }) = sticker else { return };
    if let Err(why) = oddsnap_stickers::save(&folder, path, &document) {
        log.warning(&format!("stickers.keep: {why}"));
    }
}

/// Does something slow on another thread. `on_message` gets this message with what it gave.
fn in_background<T: 'static>(message: u32, w: WPARAM, act: impl FnOnce() -> T + Send + 'static) {
    let window = TRAY_WINDOW.get() as isize;
    std::thread::spawn(move || {
        let result = Box::into_raw(Box::new(act()));
        // SAFETY: a window can get messages from every thread. If it is gone, the result comes back here.
        unsafe {
            if PostMessageW(window as HWND, message, w, result as LPARAM) == 0 {
                drop(Box::from_raw(result));
            }
        }
    });
}

fn was_read(app: &App, read: Read) {
    match read {
        Read::Text(Err(why)) => {
            app.tell_error("OCR error", "OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR.", &why)
        }
        Read::Text(Ok(text)) if text.trim().is_empty() => app.tell("OCR", "No text found"),
        // The window with the text is not moved yet, so it is always copied.
        Read::Text(Ok(text)) => {
            app.sounds.play(Heard::Text);
            app.note(NoteKind::Text, &text, "");
            match app.copy_text(&text) {
                true => app.show_quietly(Message { title: app.text("OCR copied"), body: short(&text, 80), ..Default::default() }),
                false => app.tell("OCR ready", "Clipboard copy failed."),
            }
        }
        Read::Code(None) => app.tell("Scan", "No QR/barcode found"),
        Read::Code(Some((code, picture))) => {
            app.note(NoteKind::Code, &code.text, code.format);
            let title = app.text(match (code.format == "QR_CODE", app.copy_text(&code.text)) {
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

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Not borrowed any more when a menu or a capture sends more messages here.
    let app = APP.with(|a| a.try_borrow().ok().and_then(|a| a.clone()));
    if let Some(app) = app {
        match (message, l as u32) {
            // The first is the usual capture, whatever tool that is.
            // Someone chooses a new shortcut, and this is one that is used already.
            (WM_HOTKEY, keys) if oddsnap_settings_window::takes_shortcut(keys & 0xF, keys >> 16) => {}
            (WM_HOTKEY, _) if (2..=COMMANDS.len()).contains(&w) => start(&app, COMMANDS[w - 1]),
            (WM_HOTKEY, _) => start(&app, USUAL),
            (tray::MESSAGE, WM_LBUTTONUP) => click(&app),
            (ASKED, _) => {
                if let Some(asked) = Asked::from_message(&Box::from_raw(l as *mut String)) {
                    do_asked(&app, &asked);
                }
            }
            // Also when only the taskbar changed between dark and light.
            (WM_THEMECHANGED | WM_SETTINGCHANGE, _) => app.show_state(),
            (tray::MESSAGE, WM_RBUTTONUP) => tray_menu(&app),
            (START, _) if w < COMMANDS.len() => start(&app, COMMANDS[w]),
            (WM_TIMER, _) if w == SAVE_SETTINGS => app.save_settings(),
            (WM_TIMER, _) if w == sounds::RESTS => sounds::preview(&app),
            (WM_TIMER, _) if w == record::ENCODING => record::is_encoding(&app),
            (WM_TIMER, _) => count_down(&app),
            (settings::CHANGED, _) => take_shortcuts(&app),
            (sounds::CHECKED, _) => sounds::checked(&app, *Box::from_raw(l as *mut sounds::Checked)),
            (settings::ACT, _) => settings::act(&app, &Box::from_raw(l as *mut String)),
            (settings::DEVICES, _) => {
                drop(Box::from_raw(l as *mut ()));
                oddsnap_settings_window::refresh();
            }
            (sticker::STICKER, _) => sticker::done(&app, *Box::from_raw(l as *mut sticker::Made)),
            (updates::UPDATES, _) => updates::news(&app, *Box::from_raw(l as *mut updates::News)),
            (record::NEWS, _) => record::news(&app, *Box::from_raw(l as *mut record::News)),
            (scroll::PAGE, _) => scroll::done(&app, *Box::from_raw(l as *mut Result<Image, String>)),
            // Windows ends the program after this, whatever it is doing.
            (WM_ENDSESSION, _) if w != 0 => {
                oddsnap_settings_window::close();
                record::leave(&app);
                app.save_settings();
            }
            (READ, _) => was_read(&app, *Box::from_raw(l as *mut Read)),
            (SAVED, _) => {
                // From `finish`, which gave it away.
                match *Box::from_raw(l as *mut Saved) {
                    Ok(path) => {
                        if app.settings.borrow().show_in_folder {
                            files::show_in_folder(&path);
                        }
                        preview::saved(w as HWND, Some(path));
                    }
                    Err((why, image)) => {
                        if !preview::saved(w as HWND, None) {
                            let settings = app.settings.borrow().clone();
                            if let Some(window) = preview::show(Rc::new(image), &settings, true) {
                                preview::saved(window, None);
                            }
                        }
                        let details = format!("{}: {why}", app.settings.borrow().folder.display());
                        app.tell_error("Save failed", "OddSnap could not save the preview. Choose another folder or check write permissions.", &details);
                    }
                }
            }
            _ if message == app.explorer_started => app.tray.borrow().add(),
            _ => return DefWindowProcW(window, message, w, l),
        }
        return 0;
    }
    DefWindowProcW(window, message, w, l)
}
