//! Waits for the shortcut or a click on the icon, and starts a capture.

use crate::graphics_card::GraphicsCard;
use crate::overlay::Overlay;
use crate::screen::{self, Monitor};
use crate::tray::{self, Tray};
use crate::{clipboard, files, ocr, preview};
use oddsnap_core::capture::Outcome;
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;
use oddsnap_core::labels;
use oddsnap_core::look::Color;
use oddsnap_core::message::{Kind, Message};
use oddsnap_core::read_text::short;
use oddsnap_core::settings::Settings;
use oddsnap_languages::{content_code, Texts};
use oddsnap_reading::Code;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SHORTCUT: i32 = 1;
/// A capture was saved on another thread. It brings the window of the preview and a `Saved`.
const SAVED: u32 = WM_APP + 2;

/// Text or a code was read on another thread. It brings a `Read`.
const READ: u32 = WM_APP + 3;

enum Read {
    Text(Result<String, String>),
    /// Its picture is for the message.
    Code(Option<(Code, Option<Image>)>),
}

/// Where it is, or why not and the picture, which is then nowhere else.
type Saved = Result<PathBuf, (std::io::Error, Image)>;

struct App {
    overlay: Overlay,
    settings_file: PathBuf,
    settings: RefCell<Settings>,
    texts: RefCell<Rc<Texts>>,
    /// The app that was in front when the capture started.
    process: RefCell<String>,
    card: RefCell<Option<GraphicsCard>>,
    tray: Tray,
    /// For a test on a hidden desktop, where Windows lets nobody read the screen.
    made_up: bool,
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

pub fn run(settings_file: PathBuf, made_up: bool) -> ExitCode {
    let window = tray::make_window(Some(on_message));
    TRAY_WINDOW.set(window);
    // Not the shortcut of the released OddSnap, so both can run. A test sends the message for it itself.
    // SAFETY: the window belongs to this thread.
    let ready = made_up || unsafe { RegisterHotKey(window, SHORTCUT, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'S')) } != 0;
    if window.is_null() || !ready {
        eprintln!("Ctrl+Alt+Shift+S is taken, probably by another copy of this program.");
        return ExitCode::FAILURE;
    }
    let Some(overlay) = Overlay::new(finish) else { return ExitCode::FAILURE };
    let settings = Settings::read(&settings_file, &files::pictures());
    let app = App {
        overlay,
        texts: RefCell::new(Rc::new(Texts::new(&settings.language, &system_language()))),
        settings: RefCell::new(settings),
        settings_file,
        process: RefCell::default(),
        card: RefCell::new(GraphicsCard::new()),
        made_up,
        tray: Tray::new(window, "OddSnap in Rust (test): Ctrl+Alt+Shift+S"),
        // SAFETY: the text lives as long as the call.
        explorer_started: unsafe { RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()) },
    };
    APP.set(Some(Rc::new(app)));
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    APP.set(None); // takes the icon away
    ExitCode::SUCCESS
}

impl App {
    fn text(&self, text: &str) -> String {
        self.texts.borrow().translate(text).into_owned()
    }

    /// `title` and `body` are English.
    fn tell(&self, title: &str, body: &str) {
        self.show(Message { title: self.text(title), body: self.text(body), ..Default::default() });
    }

    /// `details` are from the system, in its own language.
    fn tell_error(&self, title: &str, body: &str, details: &str) {
        let body = format!("{}\n{details}", self.text(body));
        self.show(Message { kind: Kind::Error, title: self.text(title), body, ..Default::default() });
    }

    fn show(&self, message: Message) {
        let settings = self.settings.borrow().clone();
        if preview::tell(&message, &settings, None).is_none() {
            self.tray.tell(&message.title, &message.body);
        }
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

fn capture(app: &App) {
    if app.overlay.is_open() {
        return;
    }
    *app.process.borrow_mut() = files::process_in_front();
    let Some(monitor) = Monitor::under_pointer() else { return };
    // Read each time, so what changes in the settings of the app counts at once.
    app.settings.replace(Settings::read(&app.settings_file, &files::pictures()));
    let language = app.settings.borrow().language.clone();
    app.texts.replace(Rc::new(Texts::new(&language, &system_language())));
    let picture = if app.made_up {
        Some((vec![0xFF46_82B4; monitor.area.w as usize * monitor.area.h as usize], monitor.area))
    } else {
        screen::grab_for(&mut app.card.borrow_mut(), &monitor, &app.settings.borrow())
    };
    if let Some((picture, area)) = picture {
        app.overlay.open(&monitor, area, picture, &app.settings.borrow());
    }
}

fn finish(outcome: Outcome, pixels: &[u32], width: i32) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    if let Outcome::Color(at) = outcome {
        let color = labels::hex(pixels[(at.y * width + at.x) as usize]);
        let title = app.text(if app.copy_text(&color) { "Color copied" } else { "Color picked" });
        let [b, g, r, _] = pixels[(at.y * width + at.x) as usize].to_le_bytes();
        app.show(Message { title, body: color, color: Some(Color::rgb(r, g, b)), ..Default::default() });
        return;
    }
    if let Outcome::Use(what @ ("ocr" | "scan"), area) = outcome {
        let Some(image) = Image::cut(pixels, width, &Outcome::Area(area)) else { return };
        if what == "scan" {
            app.tell("Scan", "Reading code...");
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
    let outcome = match outcome {
        Outcome::Start("_fullscreen") => Outcome::Area(Rect::new(0, 0, width, pixels.len() as i32 / width)),
        other => other,
    };
    // Recording and the others are not moved yet.
    let Some(image) = Image::cut(pixels, width, &outcome) else { return };
    let settings = app.settings.borrow().clone();
    if settings.copy && !clipboard::copy(TRAY_WINDOW.get(), &image) {
        app.tell_error("Copy failed", "OddSnap could not copy the capture. The result flow will continue.", "");
    }
    let shown = if settings.preview || !(settings.copy || settings.save) {
        preview::show(Rc::new(image.clone()), &settings, settings.pin_previews)
    } else {
        None
    };
    if settings.save {
        // The preview does not wait for it.
        let process = app.process.borrow().clone();
        in_background(SAVED, shown.unwrap_or(null_mut()) as usize, move || -> Saved {
            files::save(&image, &settings, &process).map_err(|why| (why, image))
        });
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
        Read::Text(Ok(text)) => match app.copy_text(&text) {
            true => app.show(Message { title: app.text("OCR copied"), body: short(&text, 80), ..Default::default() }),
            false => app.tell("OCR ready", "Clipboard copy failed."),
        },
        Read::Code(None) => app.tell("Scan", "No QR/barcode found"),
        Read::Code(Some((code, picture))) => {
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
            (WM_HOTKEY, _) | (tray::MESSAGE, WM_LBUTTONUP) => capture(&app),
            (tray::MESSAGE, WM_RBUTTONUP) => match app.tray.menu() {
                tray::CAPTURE => capture(&app),
                tray::QUIT => PostQuitMessage(0),
                _ => {}
            },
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
            _ if message == app.explorer_started => app.tray.add(),
            _ => return DefWindowProcW(window, message, w, l),
        }
        return 0;
    }
    DefWindowProcW(window, message, w, l)
}
