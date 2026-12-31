//! Opens pictures in the editor, does what it asks, and brings back the answers. What is in the window comes from
//! `oddsnap_editor`, and the window itself is a [`Window`] of `pane_window.rs`.
//!
//! The app implements [`Host`] once, for this, for `sticker_window.rs` and for `pin.rs`. It makes one [`Editors`] and
//! keeps it. [`Editors::open`] opens a picture, and several can be open. Everything is on the thread of the app and
//! needs its message loop. Nothing is borrowed while a `Host` is called, so it may open windows and ask things.
//!
//! What the app has to do by itself: load the drawings that belong to a file, and in `save` keep them again.

use crate::dialogs::{self, About, Background};
use crate::drawn::{fonts, now};
use crate::drawn::pane_window::{Opening, Setup, Window};
use crate::drawn::pin::Pins;
use crate::files;
use oddsnap_core::image::Image;
use oddsnap_core::tools::{Tool, ALL};
use oddsnap_desktop::{clipboard, open_with, Handle, NO_WINDOW};
use oddsnap_drawing::Document;
use oddsnap_editor::background::around;
use oddsnap_editor::board::Words;
use oddsnap_editor::editor::{opening_size, BackgroundQuestion, Saved, Settings};
use oddsnap_editor::{toolset, Ask, Choices, Editor, Options};
use oddsnap_pictures::backdrop::{remember, Style};
use oddsnap_pictures::open;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What only the app can do. Texts for `tell` and `tell_error` are in English, and the app translates them.
pub trait Host {
    /// Everything in the settings file.
    fn settings(&self) -> Value;
    /// Settings that were changed in a window, with their names in the file.
    fn keep_settings(&self, changed: Vec<(&'static str, Value)>);
    /// Translates a text of the app.
    fn words(&self) -> Words;
    fn is_right_to_left(&self) -> bool;
    /// The size that the user chose for everything of OddSnap.
    fn ui_scale(&self) -> f32;

    fn tell(&self, title: &str, body: &str);
    /// `details` are not translated.
    fn tell_error(&self, title: &str, body: &str, details: &str);
    /// Only for the log.
    fn warn(&self, what: &str);

    /// Saves an edited picture like a capture. Then call `done` with whether it went well, on this thread. After that
    /// the editor closes, or can try again.
    fn save(&self, edited: Edited, done: Box<dyn FnOnce(bool)>);
    /// A name with its folder for a picture that is no file yet. Its ending does not matter.
    fn name_for(&self, picture: &Image) -> PathBuf;
    /// Writes a PDF with the text that is in the picture, and tells when that is done.
    fn save_pdf(&self, picture: Image, path: PathBuf);
    /// Puts the file back as it was before it was first edited.
    fn restore(&self, path: &Path);
    /// It is a capture that can be deleted.
    fn is_in_history(&self, path: &Path) -> bool;
    /// False if it is still there.
    fn delete(&self, path: &Path) -> bool;
    /// What to do when printing failed later. It is called on another thread.
    fn when_printing_fails(&self) -> Box<dyn FnOnce(String) + Send>;

    /// Opens it in the editor: the file with its drawings if it is still there, or else the picture.
    fn edit(&self, picture: Image, path: Option<PathBuf>);
    /// Saves an edited sticker. `done` is as for `save`.
    fn save_sticker(&self, sticker: EditedSticker, done: Box<dyn FnOnce(bool)>);
}

pub struct Edited {
    pub picture: Image,
    /// The same with the drawings apart. When `replace` is there it also has the file as it was before it was first
    /// edited, unless something was blacked out.
    pub document: Document,
    /// The file to write again. Otherwise it is a new one.
    pub replace: Option<PathBuf>,
    /// A picture that is no file yet gets a background if every capture gets one. This one has or does not want one.
    pub keeps_background: bool,
    /// The editor.
    pub window: Handle,
}

pub struct EditedSticker {
    pub picture: Image,
    pub document: oddsnap_stickers::Document,
    pub from: PathBuf,
    /// Write that file again. Otherwise it is a new one.
    pub replaces: bool,
    /// The editor.
    pub window: Handle,
}

pub fn setup(host: &dyn Host, owner: Handle) -> Setup {
    Setup { owner, words: host.words(), right_to_left: host.is_right_to_left(), ui_scale: host.ui_scale() }
}

/// Windows writes the same file with large and small letters.
pub fn is_same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

struct Open {
    path: Option<PathBuf>,
    window: Window<Editor>,
}

pub struct Editors {
    host: Rc<dyn Host>,
    pins: Rc<Pins>,
    open: RefCell<Vec<Open>>,
}

/// The tools that are on in the settings. Nothing there means all.
fn tools(settings: &Value) -> Vec<Tool> {
    let ids: Vec<&str> = settings["EnabledTools"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    ALL.iter().filter(|tool| ids.is_empty() || ids.contains(&tool.id)).copied().collect()
}

/// The look that a background starts with, and whether every capture gets it.
fn background_now(settings: &Value, now: Option<&Value>) -> (Style, bool) {
    let usual = Style::from_json(&settings["Backdrop"]);
    let now = now.map(Style::from_json);
    let for_every = settings["AddBackdrop"].as_bool() == Some(true) && now.as_ref().is_none_or(|now| *now == usual);
    (now.unwrap_or(usual), for_every)
}

/// What changes in the settings after a background was chosen.
fn background_kept(settings: &Value, look: &Style, for_every: bool, was_for_every: bool) -> Vec<(&'static str, Value)> {
    let (mut on, mut usual) = (settings["AddBackdrop"].as_bool() == Some(true), Style::from_json(&settings["Backdrop"]));
    remember(&mut on, &mut usual, look.clone(), for_every, was_for_every);
    vec![("AddBackdrop", json!(on)), ("Backdrop", usual.to_json())]
}

fn edited(saved: Saved, from: Option<PathBuf>) -> (Edited, bool) {
    let Saved { picture, mut document, blacked_out, as_new } = saved;
    let replace = from.clone().filter(|path| !as_new && open::can_replace(path));
    match &replace {
        // What was blacked out would still be in it.
        Some(path) if !blacked_out => {
            let ending = path.extension().map_or(String::new(), |ending| format!(".{}", ending.to_string_lossy()));
            document.original = document.original.or_else(|| Some((oddsnap_core::patient::read(path).ok()?, ending)));
        }
        _ => document.original = None,
    }
    let keeps_background = from.is_some() || document.backdrop.is_some();
    // The original is not part of the new file, so it still shows everything.
    let shows_more = blacked_out && replace.is_none() && from.is_some();
    (Edited { picture, document, replace, keeps_background, window: NO_WINDOW }, shows_more)
}

impl Editors {
    pub fn new(host: Rc<dyn Host>, pins: Rc<Pins>) -> Rc<Self> {
        Rc::new(Self { host, pins, open: RefCell::default() })
    }

    /// Goes to the editor of a file if it is open already.
    pub fn bring_forward(&self, path: &Path) -> bool {
        let window = self.open.borrow().iter().find(|open| open.path.as_ref().is_some_and(|open| is_same(open, path))).map(|open| open.window.clone());
        if let Some(window) = &window {
            window.bring_forward();
        }
        window.is_some()
    }

    /// Whether closing the app would lose something.
    pub fn have_changes(&self) -> bool {
        self.open.borrow().iter().any(|open| open.window.with(Editor::has_changes).unwrap_or(true))
    }

    /// `path` is the file it comes from. A picture without drawings is `Document::new(picture, Vec::new())`.
    pub fn open(self: &Rc<Self>, document: Document, path: Option<PathBuf>) {
        if path.as_ref().is_some_and(|path| self.bring_forward(path)) {
            return;
        }
        let (settings, words, ui_scale) = (self.host.settings(), self.host.words(), self.host.ui_scale());
        let can_save_as_new = path.as_ref().is_some_and(|path| open::can_replace(path));
        let can_restore = path.is_some() && document.original.is_some();
        let make = |opening: &Opening| {
            let fonts = fonts();
            let families = fonts.borrow_mut().families();
            let picture = &document.picture.image;
            let size = opening_size((picture.width, picture.height), opening.screen, opening.title, &opening.look, &fonts, &words);
            let options = Options {
                tools: tools(&settings),
                shortcuts: toolset::shortcuts(&settings),
                choices: Choices::read(&settings, &families),
                in_editor: true,
                ui_scale,
                fonts,
                words,
            };
            let settings = Settings { options, look: opening.look, has_contrast: opening.has_contrast, can_save_as_new, can_restore };
            Editor::new(document, size, settings, now() as i32)
        };
        let (me, from) = (self.clone(), path.clone());
        let window = Window::open(setup(&*self.host, NO_WINDOW), make, move |window, ask| me.answer(window, ask, from.as_deref()));
        let Some(window) = window else {
            let why = std::io::Error::last_os_error().to_string();
            self.host.tell_error("Edit failed", "OddSnap could not open the editor. Try again.", &why);
            return;
        };
        self.open.borrow_mut().push(Open { path, window: window.clone() });
        let (me, closing) = (self.clone(), window.clone());
        window.when_closed(move || {
            me.open.borrow_mut().retain(|open| !open.window.is(&closing));
            if let Some(changed) = closing.with(Editor::settings) {
                me.host.keep_settings(changed);
            }
        });
        let me = self.clone();
        window.when_dropped(move |window, files| {
            if let Some(picture) = files.first().and_then(|file| me.picture(file)) {
                window.tell(|editor| editor.add_on_top(picture).into());
            }
        });
    }

    fn picture(&self, path: &Path) -> Option<Image> {
        // The log has its name, or nobody could find out which one it was.
        let named = |why: String| format!("{why} ({})", path.file_name().unwrap_or_default().to_string_lossy());
        open::file(path).map_err(|why| self.host.tell_error("Edit failed", "OddSnap could not open this image.", &named(why))).ok()
    }

    fn pasted(&self) -> Option<Image> {
        clipboard::picture().unwrap_or_else(|why| {
            self.host.tell_error("No image copied", &why, "");
            None
        })
    }

    fn picked(&self, window: &Window<Editor>) -> Option<Image> {
        let types = self.host.words()("Pictures");
        self.picture(&files::ask_to_open(window.handle(), "", &[(&types, &files::PICTURES_AND_GIF)])?)
    }

    fn answer(self: &Rc<Self>, window: &Window<Editor>, ask: Ask, from: Option<&Path>) {
        let (host, handle) = (&self.host, window.handle());
        let later = window.clone();
        match ask {
            Ask::Copy(picture) => {
                match clipboard::copy(&picture, None) {
                    Ok(()) => host.tell("Copied", ""),
                    Err(why) => host.tell_error("Copy failed", why, ""),
                }
            }
            Ask::Print(picture) => print_from(&**host, handle, picture),
            Ask::Pdf(picture) => {
                let name = from.map_or_else(|| host.name_for(&picture), Path::to_path_buf).with_extension("pdf");
                // With its folder, which is where the dialog starts.
                if let Some(path) = files::ask_to_save(handle, &name.to_string_lossy(), &[("PDF", &["pdf"])], "pdf") {
                    host.save_pdf(picture, path);
                }
            }
            Ask::Pin(picture) => self.pins.open(picture, None),
            Ask::Save(saved) => {
                let (mut edited, shows_more) = edited(*saved, from.map(Path::to_path_buf));
                edited.window = handle;
                let (me, from) = (self.clone(), from.map(Path::to_path_buf));
                let done = move |is_saved: bool| {
                    later.tell(|editor| editor.saved(is_saved).into());
                    if let Some(from) = from.filter(|_| is_saved && shows_more) {
                        me.offer_to_delete(from);
                    }
                };
                host.save(edited, Box::new(done));
            }
            Ask::Size(width, height) => {
                dialogs::size(setup(&**host, handle), (width, height), move |size| later.tell(|editor| editor.size_chosen(size).into()));
            }
            Ask::Background(question) => self.ask_background(window, *question),
            Ask::PasteOnTop | Ask::FileOnTop => {
                let picture = if ask == Ask::PasteOnTop { self.pasted() } else { self.picked(window) };
                if let Some(picture) = picture {
                    window.tell(|editor| editor.add_on_top(picture).into());
                }
            }
            Ask::PasteBeside | Ask::FileBeside => {
                let picture = if ask == Ask::PasteBeside { self.pasted() } else { self.picked(window) };
                if let Some(picture) = picture {
                    window.tell(|editor| editor.add_beside(picture).into());
                }
            }
            Ask::Discard => dialogs::discard(setup(&**host, handle), move |discards| later.tell(|editor| editor.discard_chosen(discards).into())),
            Ask::Close => window.close(),
            Ask::Restore => {
                window.close();
                if let Some(from) = from {
                    host.restore(from);
                }
            }
            // The window does these itself.
            Ask::CopyText(_) | Ask::PasteText | Ask::Menu(_) => {}
        }
    }

    fn ask_background(self: &Rc<Self>, window: &Window<Editor>, question: BackgroundQuestion) {
        let BackgroundQuestion { preview, plain, look } = question;
        let (now, for_every) = background_now(&self.host.settings(), look.as_ref());
        let about = About { screenshot: preview, look: now, action: "Apply", can_remove: look.is_some(), for_every: Some(for_every) };
        let (me, later, host) = (self.clone(), window.clone(), self.host.clone());
        let failed = move |why: String| host.tell_error("Edit failed", "OddSnap could not open this image.", &why);
        dialogs::background(setup(&*self.host, window.handle()), about, failed, move |answer| match answer {
            Background::Same => later.tell(|editor| editor.background_chosen(None).into()),
            Background::Remove => later.tell(|editor| editor.background_removed().into()),
            Background::Look { look, picture, for_every, was_for_every } => {
                me.host.keep_settings(background_kept(&me.host.settings(), &look, for_every, was_for_every));
                let made = around(&plain, &look, picture.as_ref());
                if made.is_none() {
                    me.host.tell_error("Something went wrong", "", "There is not enough memory.");
                }
                later.tell(|editor| editor.background_chosen(made).into());
            }
        });
    }

    /// The edited capture is a new file, so the one it came from still shows what was blacked out.
    fn offer_to_delete(self: &Rc<Self>, path: PathBuf) {
        if !self.host.is_in_history(&path) {
            return;
        }
        let me = self.clone();
        let texts = ("Delete the original too?", "It still shows what you blacked out.", "Delete", "Keep");
        dialogs::confirm(setup(&*self.host, NO_WINDOW), texts, move |deletes| {
            if deletes && !me.host.delete(&path) {
                me.host.tell_error("Delete failed", "The original could not be deleted. You can delete it in History.", "");
            }
        });
    }
}

pub fn print_from(host: &dyn Host, owner: Handle, picture: Image) {
    if let Err(why) = open_with::print(owner, picture, host.when_printing_fails()) {
        host.tell_error("Printing failed", "", &why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_desktop::surface::Input;
    use oddsnap_desktop::system::surface;
    use oddsnap_drawing::Modifiers;

    fn saved(blacked_out: bool, as_new: bool) -> Saved {
        let picture = Image { pixels: vec![0xFF00_0000], width: 1, height: 1 };
        Saved { document: Document::new(picture.clone(), Vec::new()), picture, blacked_out, as_new }
    }

    #[test]
    fn a_file_is_replaced_with_what_it_was_before_unless_something_was_hidden() {
        let path = std::env::temp_dir().join(format!("oddsnap-editor-{}.png", std::process::id()));
        std::fs::write(&path, b"before").unwrap();
        let from = Some(path.clone());
        let (one, shows_more) = edited(saved(false, false), from.clone());
        assert_eq!((one.document.original, one.replace.as_ref(), shows_more), (Some((b"before".to_vec(), ".png".into())), Some(&path), false));
        let (one, shows_more) = edited(saved(true, false), from.clone());
        assert_eq!((one.document.original, one.replace.as_ref(), shows_more), (None, Some(&path), false));
        let (one, shows_more) = edited(saved(true, true), from);
        assert_eq!((one.document.original, one.replace, shows_more, one.keeps_background), (None, None, true, true));
        std::fs::remove_file(path).unwrap();
        // A GIF would lose colors, so it always becomes a new file.
        assert_eq!(edited(saved(false, false), Some("C:/a.gif".into())).0.replace, None);
        let (one, shows_more) = edited(saved(true, false), None);
        assert_eq!((one.keeps_background, shows_more), (false, false));
    }

    #[test]
    fn the_usual_background_is_offered_and_kept() {
        let night = Style::of(Style::NIGHT);
        let settings = |on: bool| json!({ "AddBackdrop": on, "Backdrop": Style::of(Style::BLUR).to_json() });
        assert_eq!(background_now(&settings(true), None), (Style::of(Style::BLUR), true));
        assert_eq!(background_now(&settings(true), Some(&night.to_json())), (night.clone(), false));
        assert!(!background_now(&settings(false), None).1);
        assert_eq!(background_now(&json!({}), None), (Style::default(), false));
        // Only remembered when it is not what every capture gets, or when that was asked for.
        let kept = |on, every, was| background_kept(&settings(on), &night, every, was);
        assert_eq!(kept(false, false, false), [("AddBackdrop", json!(false)), ("Backdrop", night.to_json())]);
        assert_eq!(kept(true, false, false), [("AddBackdrop", json!(true)), ("Backdrop", Style::of(Style::BLUR).to_json())]);
        assert_eq!(kept(true, false, true)[0].1, json!(false));
        assert_eq!(kept(false, true, false), [("AddBackdrop", json!(true)), ("Backdrop", night.to_json())]);
    }

    #[test]
    fn tools_that_are_off_are_not_there() {
        assert_eq!(tools(&json!({})).len(), ALL.len());
        assert_eq!(tools(&json!({ "EnabledTools": ["arrow", "nothing"] })).iter().map(|tool| tool.id).collect::<Vec<_>>(), ["arrow"]);
    }

    #[test]
    fn the_same_file_has_large_and_small_letters() {
        assert!(is_same(Path::new("C:\\A\\\u{c4}.PNG"), Path::new("c:\\a\\\u{e4}.png")));
    }

    #[derive(Default)]
    struct Desk {
        settings: RefCell<Vec<(&'static str, Value)>>,
        saved: RefCell<Vec<(i32, i32)>>,
    }

    impl Host for Desk {
        fn settings(&self) -> Value {
            json!({})
        }
        fn keep_settings(&self, changed: Vec<(&'static str, Value)>) {
            self.settings.borrow_mut().extend(changed);
        }
        fn words(&self) -> Words {
            Rc::new(str::to_owned)
        }
        fn is_right_to_left(&self) -> bool {
            false
        }
        fn ui_scale(&self) -> f32 {
            1.0
        }
        fn tell(&self, _title: &str, _body: &str) {}
        fn tell_error(&self, title: &str, body: &str, details: &str) {
            panic!("{title} {body} {details}");
        }
        fn warn(&self, what: &str) {
            panic!("{what}");
        }
        fn save(&self, edited: Edited, done: Box<dyn FnOnce(bool)>) {
            self.saved.borrow_mut().push((edited.picture.width, edited.picture.height));
            done(true);
        }
        fn name_for(&self, _picture: &Image) -> PathBuf {
            PathBuf::new()
        }
        fn save_pdf(&self, _picture: Image, _path: PathBuf) {}
        fn restore(&self, _path: &Path) {}
        fn is_in_history(&self, _path: &Path) -> bool {
            false
        }
        fn delete(&self, _path: &Path) -> bool {
            false
        }
        fn when_printing_fails(&self) -> Box<dyn FnOnce(String) + Send> {
            Box::new(|_| {})
        }
        fn edit(&self, _picture: Image, _path: Option<PathBuf>) {}
        fn save_sticker(&self, _sticker: EditedSticker, _done: Box<dyn FnOnce(bool)>) {}
    }

    /// Every question leaves the editor as it was, and then it takes keys again.
    #[test]
    fn the_editor_goes_on_after_a_question_was_closed() {
        let desk = Rc::new(Desk::default());
        let editors = Editors::new(desk.clone(), Pins::new(desk.clone()));
        let picture = Image { pixels: vec![0xFFFF_FFFF; 600 * 400], width: 600, height: 400 };
        editors.open(Document::new(picture, Vec::new()), None);
        let editor = editors.open.borrow()[0].window.clone();
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        let press = |code: u8, held| surface::send(surface::active(), Input::Key { code: code.into(), held, repeats: false });
        surface::activate(editor.handle());
        // Escape leaves the picture as it is, and Enter puts the background around it.
        for (answer, is_larger) in [(0x1B, false), (0x0D, true)] {
            assert!(press(b'B', ctrl));
            let question = surface::active();
            assert_eq!((surface::look_at(question).unwrap().title.as_str(), editor.with(Editor::waits)), ("Background", Some(true)));
            press(answer, Modifiers::default());
            assert!(surface::look_at(question).is_none());
            assert_eq!((editor.with(Editor::waits), editor.with(Editor::has_changes)), (Some(false), Some(is_larger)));
            surface::activate(editor.handle());
        }
        press(b'S', ctrl);
        let saved = desk.saved.borrow();
        assert!(saved.len() == 1 && saved[0].0 > 600 && saved[0].1 > 400, "{saved:?}");
        assert_eq!(editor.handle(), NO_WINDOW);
    }
}
