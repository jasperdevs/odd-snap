//! What the buttons of a preview do, as far as they need more than the preview.

use super::*;
use oddsnap_core::file_name;
use oddsnap_core::preview_buttons::Button;
use oddsnap_pictures::read::Reader;
use oddsnap_pictures::{pdf, save};

/// Something about a file is done on another thread. It brings a `Done`.
pub(super) const DONE: u32 = WM_APP + 16;

pub(super) type Done = std::result::Result<PathBuf, String>;

pub(super) fn pressed(window: HWND, button: Button, image: Rc<Image>, path: Option<PathBuf>) {
    let Some(app) = APP.with(|app| app.borrow().clone()) else { return };
    let missing = path.as_deref().filter(|path| !path.exists());
    if let Some(path) = missing.filter(|path| button.needs_file() || button == Button::Save && is_recording(path)) {
        let body = app.text("The saved file is no longer on disk.");
        app.sounds.play(Heard::Error);
        return app.show_quietly_with(Message { kind: Kind::Error, title: app.text("File missing"), body, ..Default::default() }, path);
    }
    match (button, path) {
        (Button::Save, path) => save_as(&app, window, image, path),
        (Button::Folder, Some(path)) => files::show_in_folder(&path),
        (Button::CopyPath, Some(path)) => {
            let path = path.to_string_lossy();
            if app.copy_text(&path) {
                app.show(Message { title: app.text("Path copied"), body: path.into_owned(), ..Default::default() });
            } else {
                app.show(Message { kind: Kind::Error, title: app.text("Copy failed"), ..Default::default() });
            }
        }
        (Button::Delete, Some(path)) => {
            if files::recycle(&path) {
                preview::dismiss(window);
                app.show(Message { title: app.text("Deleted"), body: name_of(&path), ..Default::default() });
            } else {
                let body = "OddSnap could not delete the saved file. Open it from History or delete it manually in File Explorer.";
                app.tell_error("Delete failed", body, "");
            }
        }
        (Button::Upload, Some(path)) => {
            upload::send(&app, path);
            preview::close(window);
        }
        (Button::Ai, Some(path)) => upload::redirect(&app, path, Some(window)),
        (Button::CopyText, _) => read_text(&app, Image::clone(&image)),
        (Button::Pdf, path) => {
            let settings = app.settings.borrow().clone();
            let name = path.filter(|path| path.exists()).map(|path| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                file_name::available(&path.with_file_name(""), &name, "pdf")
            });
            let name = name.unwrap_or_else(|| {
                let as_picture = files::name_for(&image, &settings, "", "");
                let name = as_picture.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                file_name::available(&as_picture.with_file_name(""), &name, "pdf")
            });
            write(&app, Image::clone(&image), name);
        }
        _ => {}
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn is_recording(path: &Path) -> bool {
    let ending = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    matches!(ending.as_str(), "mp4" | "webm" | "mkv" | "gif")
}

fn save_as(app: &App, window: HWND, image: Rc<Image>, path: Option<PathBuf>) {
    let recording = path.clone().filter(|path| is_recording(path));
    // It must not go away while its dialog is open.
    let Some(was_pinned) = preview::pin(window, true) else { return };
    app.busy.set(true);
    let chosen = match &recording {
        Some(path) => {
            let ending = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            let types = format!("{}\0*.{ending}\0", ending.to_uppercase());
            files::ask_to_save(window, &name_of(path), &types, &ending, 1)
        }
        None => files::ask_where_to_save(window, path.as_deref()),
    };
    app.busy.set(false);
    preview::pin(window, was_pinned);
    let Some(chosen) = chosen else { return };
    match recording {
        Some(from) => in_background(DONE, 0, move || -> Done {
            // Windows has more than one way to write the same place, and copying a file to itself empties it.
            let is_same = from.canonicalize().ok().is_some_and(|from| chosen.canonicalize().ok() == Some(from));
            if !is_same {
                std::fs::copy(&from, &chosen).map_err(|why| why.to_string())?;
            }
            Ok(chosen)
        }),
        None => write(app, Image::clone(&image), chosen),
    }
}

/// In the format that the ending says.
pub(super) fn write(app: &App, image: Image, path: PathBuf) {
    let (settings, log) = (app.settings.borrow().clone(), app.log.clone());
    let own = content_code(&settings.language, &system_language()).to_owned();
    in_background(DONE, 0, move || -> Done {
        let is_pdf = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("pdf"));
        let bytes = if is_pdf {
            let mut read = |part: &Image| ocr::lines(part, &settings.ocr_language, &own);
            let words = Reader { longest_side: ocr::longest_side(), read: &mut read }.words(&image, 2.0, false);
            // A PDF where nothing can be searched is better than none.
            let words = words.unwrap_or_else(|why| {
                log.warning(&format!("pdf.text: {why}"));
                Vec::new()
            });
            pdf::write(&image, &words)
        } else {
            let format = save::format_of(&path).unwrap_or(Format::Png);
            save::file(&image, format, 92).ok_or("this picture cannot be saved in that format")?
        };
        file_name::write(&path, &bytes).map_err(|why| why.to_string())?;
        Ok(path)
    });
}

pub(super) fn done(app: &App, done: Done) {
    match done {
        Ok(path) => {
            app.sounds.play(Heard::Capture);
            app.show_quietly_with(Message { title: app.text("Saved"), body: name_of(&path), ..Default::default() }, &path);
        }
        Err(why) => keep::not_saved(app, &why),
    }
}
