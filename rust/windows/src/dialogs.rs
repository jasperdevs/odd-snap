//! What is asked in windows of its own: yes or no, a size, how large a file may be, and a background. What is in them
//! comes from `oddsnap_editor`. None of them waits: the answer comes later, always once unless the window it belongs to
//! is closed before.
#![allow(dead_code)] // The app does not open an editor yet.

use crate::files;
use crate::pane_window::{fonts, Opening, Setup, Window};
use oddsnap_core::image::Image;
use oddsnap_editor::background::{self, BackgroundWindow, Chosen};
use oddsnap_editor::board::Words;
use oddsnap_editor::form::Skin;
use oddsnap_editor::pane::Dialog;
use oddsnap_editor::questions::{Question, SizeQuestion, Smaller, SmallerQuestion};
use oddsnap_pictures::backdrop::Style;
use oddsnap_pictures::open;
use std::cell::Cell;
use std::ptr::null;
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL};

/// What a window that is about to open is drawn with.
pub fn skin(opening: &Opening, words: Words, right_to_left: bool) -> Skin {
    Skin { look: opening.look, has_contrast: opening.has_contrast, fonts: fonts(), words, right_to_left }
}

/// A window that closes with its first answer. `otherwise` is the answer when Windows does not open it.
fn ask<D: Dialog + 'static>(setup: Setup, make: impl FnOnce(Skin) -> D, otherwise: D::Ask, answer: impl FnOnce(D::Ask) + 'static) {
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
    if let (None, Some(answer)) = (window, answer.take()) {
        answer(otherwise);
    }
}

/// Whether the changes of an editor may be lost.
pub fn discard(setup: Setup, answer: impl FnOnce(bool) + 'static) {
    // Without a window for the question, the one with the changes could never be closed.
    ask(setup, Question::discard, true, answer);
}

/// `texts` are in English: the question, what it means, yes and no. Something is lost by a yes.
pub fn confirm(setup: Setup, texts: (&'static str, &'static str, &'static str, &'static str), answer: impl FnOnce(bool) + 'static) {
    let (title, message, yes, no) = texts;
    ask(setup, move |skin| Question::new(skin, title, message, yes, no, true), false, answer);
}

/// None to leave a picture as large as it is.
pub fn size(setup: Setup, original: (i32, i32), answer: impl FnOnce(Option<(i32, i32)>) + 'static) {
    ask(setup, move |skin| SizeQuestion::new(skin, original), None, answer);
}

/// Between the whole part of a number and the rest, as chosen in Windows.
fn decimal() -> char {
    let mut text = [0u16; 4];
    // SAFETY: Windows gets the real length. Without a name it is the language of the user.
    let length = unsafe { GetLocaleInfoEx(null(), LOCALE_SDECIMAL, text.as_mut_ptr(), text.len() as i32) };
    if length < 2 { '.' } else { char::from_u32(text[0].into()).unwrap_or('.') }
}

/// Asks how large the file of a copy may be. `save` starts saving with that many bytes at most, on another thread. Then
/// `progress` and `failed` of the window are for `Window::tell`, and it is closed when it went well. `stopped` when the
/// user closed it, maybe while it was saving.
pub fn smaller(
    setup: Setup,
    bytes: u64,
    is_recording: bool,
    save: impl Fn(&Window<SmallerQuestion>, u64) + 'static,
    stopped: impl Fn() + 'static,
) -> Option<Window<SmallerQuestion>> {
    let (words, right_to_left) = (setup.words.clone(), setup.right_to_left);
    Window::open(setup, |opening| SmallerQuestion::new(skin(opening, words, right_to_left), bytes, is_recording, decimal()), move |window, ask| match ask {
        Smaller::Save(limit) => save(window, limit),
        Smaller::Close => {
            window.close();
            stopped();
        }
    })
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
    let types = format!("{}\0*.png;*.jpg;*.jpeg;*.bmp;*.webp\0", words("Pictures"));
    let title = words("Choose a picture...");
    let About { screenshot, look, action, can_remove, for_every } = about;
    let wallpaper = files::wallpaper().and_then(|path| open::file(&path).ok());
    let own_picture = look.image_path.as_ref().filter(|_| look.background == Style::OWN_IMAGE).and_then(|path| open::file(path.as_ref()).ok());
    let make = |opening: &Opening| {
        let about = background::Setup { screenshot, look, action, can_remove, for_every, wallpaper, own_picture };
        BackgroundWindow::new(skin(opening, words, right_to_left), about)
    };
    let answer = std::rc::Rc::new(Cell::new(Some(answer)));
    let later = answer.clone();
    let window = Window::open(setup, make, move |window: &Window<BackgroundWindow>, chosen| {
        let given = match chosen {
            Chosen::PickPicture => {
                let path = files::ask_to_open(window.handle(), &title, &types);
                let picture = path.and_then(|path| match open::file(&path) {
                    Ok(picture) => Some((path.to_string_lossy().into_owned(), picture)),
                    Err(why) => {
                        failed(why);
                        None
                    }
                });
                window.tell(|pane| pane.picture_chosen(picture));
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
    if let (None, Some(answer)) = (window, answer.take()) {
        answer(Background::Same);
    }
}
