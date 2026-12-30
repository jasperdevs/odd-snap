//! What is asked in windows of its own: yes or no, a size, how large a file may be, and a background. What is in them
//! comes from `oddsnap_editor`. None of them waits: the answer comes later, always once unless the window it belongs to
//! is closed before.

use crate::files;
use crate::drawn::fonts;
use crate::drawn::pane_window::{Opening, Setup, Window};
use oddsnap_core::image::Image;
use oddsnap_desktop::{screen, NO_WINDOW};
use oddsnap_editor::background::{self, BackgroundWindow, Chosen};
use oddsnap_editor::board::Words;
use oddsnap_editor::form::Skin;
use oddsnap_editor::pane::Dialog;
use oddsnap_editor::questions::{Question, SizeQuestion};
use oddsnap_pictures::backdrop::Style;
use oddsnap_pictures::open;
use std::cell::Cell;

/// What a window that is about to open is drawn with.
pub fn skin(opening: &Opening, words: Words, right_to_left: bool) -> Skin {
    Skin { look: opening.look, has_contrast: opening.has_contrast, fonts: fonts(), words, right_to_left }
}

/// A window that closes with its first answer. `otherwise` is the answer when the system does not open it.
fn ask<D: Dialog + 'static>(setup: Setup, make: impl FnOnce(Skin) -> D, otherwise: D::Ask, answer: impl FnOnce(D::Ask) + 'static) {
    let is_alone = setup.owner == NO_WINDOW;
    let (words, right_to_left) = (setup.words.clone(), setup.right_to_left);
    let answer = std::rc::Rc::new(Cell::new(Some(answer)));
    let later = answer.clone();
    let window = Window::open(setup, |opening| make(skin(opening, words, right_to_left)), move |window: &Window<D>, given| {
        let answer = later.take();
        window.close();
        if let Some(answer) = answer {
            answer(given);
        }
    });
    match window {
        // Nothing shows that OddSnap waits for an answer when it is behind another program.
        Some(window) => if is_alone { window.keep_on_top() },
        None => if let Some(answer) = answer.take() { answer(otherwise) },
    }
}

/// Whether the changes of an editor may be lost.
pub fn discard(setup: Setup, answer: impl FnOnce(bool) + 'static) {
    // Without a window for the question, the one with the changes could never be closed.
    ask(setup, Question::discard, true, answer);
}

/// `texts` are in English: the question, what it means, yes and no. Something is lost by a yes.
pub fn confirm(setup: Setup, texts: (&'static str, &str, &'static str, &'static str), answer: impl FnOnce(bool) + 'static) {
    let (title, message, yes, no) = texts;
    ask(setup, |skin| Question::new(skin, title, message, yes, no, true), false, answer);
}

/// None to leave a picture as large as it is.
pub fn size(setup: Setup, original: (i32, i32), answer: impl FnOnce(Option<(i32, i32)>) + 'static) {
    ask(setup, move |skin| SizeQuestion::new(skin, original), None, answer);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    /// `picture` is what the look needs to be drawn. The last two are for `backdrop::remember`.
    Look { look: Style, picture: Option<Image>, for_every: bool, was_for_every: bool },
    Remove,
    /// It stays as it is.
    Same,
}

/// What a background is chosen for.
pub struct About {
    pub screenshot: Image,
    pub look: Style,
    /// "Apply" or "Save".
    pub action: &'static str,
    /// The picture has a background already.
    pub can_remove: bool,
    /// None when there is nothing to choose, because it always is.
    pub for_every: Option<bool>,
}

/// `failed` gets why a file cannot be used.
pub fn background(setup: Setup, about: About, failed: impl Fn(String) + 'static, answer: impl FnOnce(Background) + 'static) {
    let (words, right_to_left) = (setup.words.clone(), setup.right_to_left);
    let types = words("Pictures");
    let title = words("Choose a picture...");
    let About { screenshot, look, action, can_remove, for_every } = about;
    let wallpaper = screen::wallpaper().and_then(|path| open::file(&path).ok());
    let own_picture = look.image_path.as_ref().filter(|_| look.background == Style::OWN_IMAGE).and_then(|path| open::file(path.as_ref()).ok());
    let make = |opening: &Opening| {
        let about = background::Setup { screenshot, look, action, can_remove, for_every, wallpaper, asks_for_wallpaper: screen::asks_for_wallpaper(), own_picture };
        BackgroundWindow::new(skin(opening, words, right_to_left), about)
    };
    let answer = std::rc::Rc::new(Cell::new(Some(answer)));
    let later = answer.clone();
    let window = Window::open(setup, make, move |window: &Window<BackgroundWindow>, chosen| {
        let given = match chosen {
            Chosen::PickPicture => {
                let path = files::ask_to_open(window.handle(), &title, &[(&types, &files::PICTURES)]);
                let picture = path.and_then(|path| match open::file(&path) {
                    Ok(picture) => Some((path.to_string_lossy().into_owned(), picture)),
                    Err(why) => {
                        failed(format!("{why} ({})", path.file_name().unwrap_or_default().to_string_lossy()));
                        None
                    }
                });
                window.tell(|pane| pane.picture_chosen(picture));
                return;
            }
            Chosen::AskWallpaper => {
                let picture = screen::wallpaper_anyway().and_then(|path| open::file(&path).ok());
                window.tell(|pane| pane.wallpaper_chosen(picture));
                return;
            }
            Chosen::Look { look, for_every } => {
                let (picture, was_for_every) = window.with(|pane| (pane.picture().cloned(), pane.was_for_every())).unwrap_or_default();
                Background::Look { look: *look, picture, for_every, was_for_every }
            }
            Chosen::Remove => Background::Remove,
            Chosen::Cancel => Background::Same,
        };
        let answer = later.take();
        window.close();
        if let Some(answer) = answer {
            answer(given);
        }
    });
    // Only then: taken from a window that did open, its answer would never come.
    if window.is_none() {
        if let Some(answer) = answer.take() {
            answer(Background::Same);
        }
    }
}
