//! Opens stickers in their editor. What is in the window comes from `oddsnap_editor::sticker`. The app keeps one
//! [`StickerEditors`], and loads what belongs to a file: `oddsnap_stickers::load`, or `Document::from_sticker`.
#![allow(dead_code)] // The app does not open an editor yet.

use crate::dialogs::{self, skin};
use crate::editor_window::{is_same, setup, EditedSticker, Host};
use crate::pane_window::Window;
use oddsnap_editor::sticker::{StickerAsk, StickerWindow};
use oddsnap_stickers::Document;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::rc::Rc;

pub struct StickerEditors {
    host: Rc<dyn Host>,
    open: RefCell<Vec<(PathBuf, Window<StickerWindow>)>>,
}

/// Only a PNG can be written again.
fn replaces(path: &Path, as_new: bool) -> bool {
    !as_new && path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("png"))
}

impl StickerEditors {
    pub fn new(host: Rc<dyn Host>) -> Rc<Self> {
        Rc::new(Self { host, open: RefCell::default() })
    }

    /// Goes to the editor of a file if it is open already.
    pub fn bring_forward(&self, path: &Path) -> bool {
        let window = self.open.borrow().iter().find(|(open, _)| is_same(open, path)).map(|(_, window)| window.clone());
        if let Some(window) = &window {
            window.bring_forward();
        }
        window.is_some()
    }

    /// Whether closing the app would lose something.
    pub fn have_changes(&self) -> bool {
        self.open.borrow().iter().any(|(_, window)| window.with(StickerWindow::has_changes).unwrap_or(true))
    }

    pub fn open(self: &Rc<Self>, sticker: Document, path: PathBuf) {
        if self.bring_forward(&path) {
            return;
        }
        let setup = setup(&*self.host, null_mut());
        let (words, right_to_left) = (setup.words.clone(), setup.right_to_left);
        let (me, from) = (self.clone(), path.clone());
        let window = Window::open(setup, |opening| StickerWindow::new(skin(opening, words, right_to_left), sticker), move |window, ask| me.answer(window, ask, &from));
        let Some(window) = window else {
            let why = std::io::Error::last_os_error().to_string();
            self.host.tell_error("Edit failed", "OddSnap could not open the editor. Try again.", &why);
            return;
        };
        self.open.borrow_mut().push((path, window.clone()));
        let (me, closing) = (self.clone(), window.clone());
        window.when_closed(move || me.open.borrow_mut().retain(|(_, open)| !open.is(&closing)));
    }

    fn answer(&self, window: &Window<StickerWindow>, ask: StickerAsk, from: &Path) {
        let later = window.clone();
        match ask {
            StickerAsk::Save { as_new } => {
                let Some(document) = window.with(|editor| editor.sticker().clone()) else { return };
                let sticker = EditedSticker { picture: document.render(), document, from: from.to_owned(), replaces: replaces(from, as_new) };
                self.host.save_sticker(sticker, Box::new(move |is_saved| later.tell(|editor| editor.saved(is_saved))));
            }
            StickerAsk::Discard => {
                dialogs::discard(setup(&*self.host, window.handle()), move |discards| later.tell(|editor| editor.discard_chosen(discards)));
            }
            StickerAsk::Close => window.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_is_replaced() {
        let all = [("a.PNG", false), ("a.png", true), ("a.webp", false), ("a", false)].map(|(name, as_new)| replaces(Path::new(name), as_new));
        assert_eq!(all, [true, false, false, false]);
    }
}
