//! Questions, and the dialog of the system for a folder.

use crate::look::{start, Error, Result};
use crate::x11;
use gtk4::prelude::*;
use gtk4::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

/// Asks one after another and then runs `then`, unless one gets a no. Each is a title, a text, yes and no.
pub fn ask(over: &gtk4::Window, mut questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() + 'static) {
    if questions.is_empty() {
        return then();
    }
    let [title, text, yes, no] = questions.remove(0);
    let dialog = gtk4::MessageDialog::builder().text(title).secondary_text(text).modal(true).transient_for(over).destroy_with_parent(true).build();
    dialog.add_button(&no, gtk4::ResponseType::Cancel);
    let main = dialog.add_button(&yes, gtk4::ResponseType::Accept);
    main.add_css_class(if danger { "destructive-action" } else { "suggested-action" });
    // Enter does not remove anything by accident.
    dialog.set_default_response(if danger { gtk4::ResponseType::Cancel } else { gtk4::ResponseType::Accept });
    let rest = RefCell::new(Some((over.clone(), questions, then)));
    dialog.connect_response(move |dialog, answer| {
        dialog.destroy();
        if let (gtk4::ResponseType::Accept, Some((over, questions, then))) = (answer, rest.take()) {
            ask_next(&over, questions, danger, Box::new(then));
        }
    });
    dialog.present();
}

/// With a type that does not grow with every question.
fn ask_next(over: &gtk4::Window, questions: Vec<[String; 4]>, danger: bool, then: Box<dyn FnOnce()>) {
    ask(over, questions, danger, then);
}

/// `answer` gets `None` when the user changed their mind.
pub fn ask_folder(over: Option<&gtk4::Window>, old: &str, answer: impl FnOnce(Option<String>) + 'static) {
    let dialog = gtk4::FileChooserNative::new(None, over, gtk4::FileChooserAction::SelectFolder, None, None);
    dialog.set_modal(true);
    if std::path::Path::new(old).is_dir() {
        // It then starts where it was the last time.
        let _ = dialog.set_current_folder(Some(&gio::File::for_path(old)));
    }
    // Nobody else keeps the dialog while it is open.
    let kept = RefCell::new(Some((dialog.clone(), answer)));
    dialog.connect_response(move |_, response| {
        let Some((dialog, answer)) = kept.take() else { return };
        let folder = dialog.file().filter(|_| response == gtk4::ResponseType::Accept).and_then(|file| file.path());
        dialog.destroy();
        answer(folder.map(|folder| folder.to_string_lossy().into_owned()));
    });
    dialog.show();
}

/// Waits for the answer. `None` when the user changed their mind.
pub fn choose_folder(owner: u64, old: &str) -> Result<Option<String>> {
    if !gtk4::is_initialized() {
        start(None, false)?;
    }
    let all = gtk4::Window::list_toplevels().into_iter().filter_map(|window| window.downcast::<gtk4::Window>().ok());
    let over = all.into_iter().find(|window| owner != 0 && x11::number(window) == owner);
    let answered = Rc::new(RefCell::new(None));
    let (waits, answer) = (glib::MainLoop::new(None, false), answered.clone());
    let done = waits.clone();
    ask_folder(over.as_ref(), old, move |folder| {
        answer.replace(Some(folder));
        done.quit();
    });
    waits.run();
    answered.take().ok_or_else(|| Error::new("The dialog for a folder gave no answer."))
}
