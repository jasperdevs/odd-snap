//! Opens recordings in their editor. What is in the window comes from `oddsnap_editor::recording`, `film.rs` reads the
//! recording and saves it, and `sound.rs` plays it. As in `App.RecordingEditor.cs`.
//!
//! `done` of `open` comes once, on the thread of the app, when the window is closed and the file can be used.

mod film;
mod sound;

use crate::dialogs::skin;
use crate::editor_window::{is_same, setup, Host};
use crate::pane_window::Window;
use crate::{files, screen};
use film::{Ears, News, Playing, Reading};
use oddsnap_editor::pane::Pane;
use oddsnap_editor::recording::{RecordingAsk, RecordingEditor, RecordingSetup};
use oddsnap_recording::captions::to_srt;
use oddsnap_recording::export::{self, RecordingInfo};
use oddsnap_recording::settings::RecordingSettings;
use oddsnap_recording::Error;
use oddsnap_uploads::Translate;
use std::cell::{Cell, RefCell};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How long to wait until nothing uses a recording that is to be deleted.
const PATIENCE: Duration = Duration::from_secs(5);

/// Does something on the thread of the app, from any other one.
pub type Here = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// What only the app can do for recordings.
pub trait RecordingHost: Host {
    fn ffmpeg(&self) -> Option<PathBuf>;
    /// Says that editing needs it, with a button that installs it.
    fn tell_no_ffmpeg(&self);
    /// The folder of the settings.
    fn data(&self) -> PathBuf;
    /// The folder that the program is in.
    fn program(&self) -> PathBuf;
    /// Between a number and its decimals, as in `windows_app/small.rs`.
    fn decimal(&self) -> char;
    /// `words` for other threads.
    fn translator(&self) -> Arc<Translate>;
    fn run_here(&self) -> Here;
    /// Does it on a new thread, and waits for it before the program ends.
    fn work(&self, job: Box<dyn FnOnce() + Send>);
}

/// How it ended.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Nothing was saved, or the file could not be opened or deleted. That was told already.
    Unchanged,
    /// The file it went to, which can be the same.
    Saved(PathBuf),
    Deleted,
}

type Done = Box<dyn FnOnce(Outcome)>;

/// A recording whose window is open, or that is read, saved or deleted without one.
struct Open {
    id: u64,
    path: PathBuf,
    host: Rc<dyn RecordingHost>,
    /// None while it is read for the first time.
    window: RefCell<Option<Window<RecordingEditor>>>,
    reading: RefCell<Option<Arc<Reading>>>,
    done: Cell<Option<Done>>,
    is_saving: Cell<bool>,
    is_deleted: Cell<bool>,
    is_leaving: Rc<Cell<bool>>,
}

thread_local! {
    /// Other threads only know the number.
    static OPEN: RefCell<Vec<Rc<Open>>> = const { RefCell::new(Vec::new()) };
}

fn open_one(id: u64) -> Option<Rc<Open>> {
    OPEN.with_borrow(|all| all.iter().find(|open| open.id == id).cloned())
}

pub struct RecordingEditors {
    host: Rc<dyn RecordingHost>,
    next: Cell<u64>,
    is_leaving: Rc<Cell<bool>>,
}

impl RecordingEditors {
    pub fn new(host: Rc<dyn RecordingHost>) -> Rc<Self> {
        Rc::new(Self { host, next: Cell::new(1), is_leaving: Rc::default() })
    }

    /// Whether closing the app would lose something.
    pub fn have_changes(&self) -> bool {
        let has_changes = |open: &Rc<Open>| {
            let window = open.window.borrow().clone();
            open.is_saving.get() || window.is_some_and(|window| !window.handle().is_null() && window.with(RecordingEditor::has_changes).unwrap_or(true))
        };
        OPEN.with_borrow(Clone::clone).iter().any(has_changes)
    }

    /// Without asking. What is not saved completely yet is not saved.
    pub fn close_all(&self) {
        self.is_leaving.set(true);
        for open in OPEN.with_borrow(Clone::clone) {
            let (window, reading) = (open.window.borrow().clone(), open.reading.borrow().clone());
            if let Some(reading) = reading {
                reading.close();
            }
            if let Some(window) = window {
                window.close();
            }
        }
    }

    /// `is_new` when it was just made. Then nothing is said when it cannot be edited, because it is still a recording.
    pub fn open(&self, path: PathBuf, is_new: bool, done: impl FnOnce(Outcome) + 'static) {
        if self.is_leaving.get() || bring_forward(&path) {
            return done(Outcome::Unchanged);
        }
        let Some(ffmpeg) = self.host.ffmpeg() else {
            if !is_new {
                self.host.tell_no_ffmpeg();
            }
            return done(Outcome::Unchanged);
        };
        let id = self.next.replace(self.next.get() + 1);
        let open = Open {
            id,
            path: path.clone(),
            host: self.host.clone(),
            window: RefCell::default(),
            reading: RefCell::default(),
            done: Cell::new(Some(Box::new(done))),
            is_saving: Cell::default(),
            is_deleted: Cell::default(),
            is_leaving: self.is_leaving.clone(),
        };
        OPEN.with_borrow_mut(|all| all.push(Rc::new(open)));
        let here = self.host.run_here();
        self.host.work(Box::new(move || {
            let info = export::read(&ffmpeg, &path);
            here(Box::new(move || {
                if let Some(open) = open_one(id) {
                    open.was_read(&ffmpeg, info, is_new);
                }
            }));
        }));
    }
}

fn bring_forward(path: &Path) -> bool {
    let window = OPEN.with_borrow(|all| all.iter().filter(|open| is_same(&open.path, path)).find_map(|open| open.window.borrow().clone()));
    let window = window.filter(|window| !window.handle().is_null());
    if let Some(window) = &window {
        window.bring_forward();
    }
    window.is_some()
}

impl Open {
    fn was_read(self: &Rc<Self>, ffmpeg: &Path, info: Option<RecordingInfo>, is_new: bool) {
        // Meanwhile it may have been opened a second time, or the program ends.
        if self.is_leaving.get() || bring_forward(&self.path) {
            return self.end(Outcome::Unchanged);
        }
        let Some(info) = info else {
            if !is_new {
                self.host.tell_error("Edit failed", "OddSnap could not open this recording.", "");
            }
            return self.end(Outcome::Unchanged);
        };
        if let Err(why) = self.show(ffmpeg, info, is_new) {
            self.host.tell_error("Edit failed", "OddSnap could not open the editor. Try again.", &why.to_string());
            self.end(Outcome::Unchanged);
        }
    }

    fn show(self: &Rc<Self>, ffmpeg: &Path, info: RecordingInfo, is_new: bool) -> std::io::Result<()> {
        let bytes = std::fs::metadata(&self.path)?.len();
        let (id, here) = (self.id, self.host.run_here());
        let news = move |news| {
            here(Box::new(move || {
                if let Some(open) = open_one(id) {
                    open.heard(news);
                }
            }));
        };
        let reading = Reading::new(ffmpeg, &self.path, info, news)?;
        *self.reading.borrow_mut() = Some(reading.clone());
        let settings = RecordingSettings::from(&self.host.settings());
        let film = Box::new(Playing::new(reading.clone()));
        let setup = setup(&*self.host, null_mut());
        let (words, right_to_left) = (setup.words.clone(), setup.right_to_left);
        let make = |opening: &crate::pane_window::Opening| {
            let about = RecordingSetup {
                info: reading.info,
                bytes,
                is_new,
                max_bytes: settings.max_bytes,
                model_megabytes: settings.caption_model.megabytes(),
                decimal: self.host.decimal(),
                screen_width: opening.screen.0,
                film,
            };
            RecordingEditor::new(skin(opening, words, right_to_left), about)
        };
        let answer = move |_: &Window<RecordingEditor>, ask| {
            if let Some(open) = open_one(id) {
                open.answer(ask);
            }
        };
        let window = Window::open(setup, make, answer).ok_or_else(std::io::Error::last_os_error)?;
        window.when_closed(move || {
            if let Some(open) = open_one(id) {
                open.was_closed();
            }
        });
        *self.window.borrow_mut() = Some(window);
        for job in reading.jobs() {
            self.host.work(job);
        }
        Ok(())
    }

    fn window(&self) -> Option<Window<RecordingEditor>> {
        self.window.borrow().clone().filter(|window| !window.handle().is_null())
    }

    fn answer(self: &Rc<Self>, ask: RecordingAsk) {
        let (Some(window), Some(reading)) = (self.window(), self.reading.borrow().clone()) else { return };
        match ask {
            RecordingAsk::Captions { are_open: false } => {}
            RecordingAsk::Captions { are_open: true } => {
                make_wide_enough(&window);
                let is_ready = self.ears().model.is_ready(&oddsnap_extras::captions::folder(&self.host.data()));
                window.tell(|pane| pane.start_captions(is_ready));
            }
            RecordingAsk::WriteCaptions => {
                let ears = self.ears();
                self.host.work(Box::new(move || reading.write_captions(&ears)));
            }
            RecordingAsk::SaveCaptions => self.save_captions(&window),
            RecordingAsk::Save { as_new } => {
                let Some(plan) = window.with(RecordingEditor::plan) else { return };
                self.is_saving.set(true);
                self.host.work(Box::new(move || reading.save(&plan, as_new)));
            }
            RecordingAsk::Delete => {
                self.is_deleted.set(true);
                window.close();
            }
            RecordingAsk::Close => window.close(),
        }
    }

    fn ears(&self) -> Ears {
        let model = RecordingSettings::from(&self.host.settings()).caption_model;
        Ears { model, data: self.host.data(), program: self.host.program(), translate: self.host.translator() }
    }

    fn save_captions(&self, window: &Window<RecordingEditor>) {
        let name = self.path.with_extension("srt");
        let Some(path) = files::ask_to_save(window.handle(), &name.to_string_lossy(), "SubRip (*.srt)\0*.srt\0", "srt", 1) else { return };
        let Some(captions) = window.with(RecordingEditor::captions_for_result) else { return };
        if let Err(why) = oddsnap_core::file_name::write(&path, to_srt(&captions).as_bytes()) {
            self.host.tell_error("Save failed", "", &why.to_string());
        }
    }

    /// Something came from another thread.
    fn heard(self: &Rc<Self>, news: News) {
        let window = self.window();
        if let News::Saved(result) = news {
            return self.was_saved(window, result);
        }
        let Some(window) = window else { return };
        window.tell(|pane| match news {
            News::Small(number, picture) => pane.small(number, picture),
            News::Sharp(number, frame) => pane.sharp(number, frame),
            News::Strip(index, picture) => pane.strip_picture(index, picture),
            News::CannotShow => pane.cannot_show(),
            News::CaptionsProgress(is_download, done) => pane.captions_progress(is_download, done),
            News::CaptionsWritten(captions) => pane.captions_written(captions),
            News::CaptionsFailed(why) => pane.captions_failed(&why),
            News::Saving(done) => pane.progress(done),
            News::Saved(_) => Default::default(),
        });
    }

    fn was_saved(self: &Rc<Self>, window: Option<Window<RecordingEditor>>, result: Result<PathBuf, Error>) {
        match (result, window) {
            (Ok(path), window) => {
                // The window may be closed already: then it was too late to stop.
                if let Some(window) = window {
                    window.close();
                }
                self.end(Outcome::Saved(path));
            }
            (Err(why), Some(window)) => {
                self.is_saving.set(false);
                if let Error::Other(why) = &why {
                    self.host.warn(&format!("recording-editor.save: {why}"));
                }
                window.tell(|pane| pane.failed(&why));
            }
            (Err(_), None) => self.end(Outcome::Unchanged),
        }
    }

    fn was_closed(self: &Rc<Self>) {
        let reading = self.reading.borrow().clone();
        if let Some(reading) = &reading {
            reading.close();
        }
        // It ends when that has ended too.
        if self.is_saving.get() {
            return;
        }
        let (Some(reading), true) = (reading, self.is_deleted.get()) else { return self.end(Outcome::Unchanged) };
        let (id, here, path) = (self.id, self.host.run_here(), self.path.clone());
        self.host.work(Box::new(move || {
            drop(reading.let_go());
            let result = delete(&path);
            here(Box::new(move || {
                if let Some(open) = open_one(id) {
                    open.was_deleted(result);
                }
            }));
        }));
    }

    fn was_deleted(self: &Rc<Self>, result: Deletion) {
        let words = self.host.words();
        let why = match result {
            Deletion::Gone => return self.end(Outcome::Deleted),
            // It stays, in history too.
            Deletion::Kept => return self.end(Outcome::Unchanged),
            Deletion::InUse => words("Another app is still using this recording."),
            Deletion::Failed(code) => {
                let name = self.path.file_name().unwrap_or_default().to_string_lossy();
                words("Windows could not move {0} to the Recycle Bin (error 0x{1:X}).").replace("{0}", &name).replace("{1:X}", &format!("{code:X}"))
            }
        };
        self.host.tell_error("Delete failed", "", &why);
        self.end(Outcome::Unchanged);
    }

    /// Nothing more comes for it.
    fn end(&self, outcome: Outcome) {
        OPEN.with_borrow_mut(|all| all.retain(|open| open.id != self.id));
        if let Some(done) = self.done.take() {
            done(outcome);
        }
    }
}

/// The captions need room beside the picture.
fn make_wide_enough(window: &Window<RecordingEditor>) {
    let Some((needed, _)) = window.with(|pane| pane.smallest()).flatten() else { return };
    let handle = window.handle();
    // SAFETY: the window belongs to this thread, and Windows fills in the rectangles.
    unsafe {
        let (mut inside, mut outside) = (RECT::default(), RECT::default());
        GetClientRect(handle, &mut inside);
        GetWindowRect(handle, &mut outside);
        let missing = needed - inside.right;
        if missing <= 0 || IsZoomed(handle) != 0 {
            return;
        }
        let on = MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST);
        let monitor = screen::Monitor::all().into_iter().find(|one| one.handle == on);
        let width = outside.right - outside.left + missing;
        // To the left when there is no room on the right.
        let x = monitor.map_or(outside.left, |monitor| outside.left.min((monitor.work.right() - width).max(monitor.work.x)));
        SetWindowPos(handle, null_mut(), x, outside.top, width, outside.bottom - outside.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

#[derive(Debug, PartialEq)]
enum Deletion {
    Gone,
    /// Windows asked before it deletes for good, and the answer was no.
    Kept,
    InUse,
    Failed(i32),
}

fn is_in_use(path: &Path) -> bool {
    let nobody_else = std::fs::OpenOptions::new().read(true).share_mode(0).open(path);
    nobody_else.is_err_and(|error| error.kind() != std::io::ErrorKind::NotFound)
}

/// Waits until the file is free. False when that takes too long.
fn wait_until_free(path: &Path, patience: Duration) -> bool {
    let start = Instant::now();
    while is_in_use(path) {
        if start.elapsed() >= patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Windows can report success after a no, so the file itself is what counts.
fn how_it_went(code: i32, is_still_there: bool) -> Deletion {
    const NO: i32 = 0x75;
    const NO_FROM_THE_USER: i32 = 0x4C7;
    match (code, is_still_there) {
        (NO | NO_FROM_THE_USER, _) | (0, true) => Deletion::Kept,
        (0, false) => Deletion::Gone,
        (code, _) => Deletion::Failed(code),
    }
}

/// Into the recycle bin. Where there is none, Windows asks before the file is gone for good.
fn delete(path: &Path) -> Deletion {
    // Another program may still look at it.
    if !wait_until_free(path, PATIENCE) {
        return Deletion::InUse;
    }
    if !path.exists() {
        return Deletion::Gone;
    }
    // A list of files, which ends with an empty one.
    let mut from = crate::wide(&path.to_string_lossy());
    from.push(0);
    // SAFETY: the list lives as long as the call.
    let code = unsafe {
        SHFileOperationW(&mut SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING) as u16,
            ..std::mem::zeroed()
        })
    };
    how_it_went(code, path.exists())
}

#[cfg(test)]
mod tests;
