//! What the buttons of a preview do, as far as they need more than the preview.

use super::*;
use crate::drawn::temporary::delete_later;
use oddsnap_core::file_name;
use crate::{office, opening};
use oddsnap_desktop::open_with;
use oddsnap_core::preview_buttons::Button;
use oddsnap_pictures::office::Target;
use oddsnap_pictures::read::Reader;
use oddsnap_pictures::{pdf, save};

pub(super) type Done = std::result::Result<PathBuf, String>;

pub(super) fn pressed(window: Handle, button: Button, image: Rc<Image>, path: Option<PathBuf>) {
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
            match app.copy_text(&path) {
                Ok(()) => app.show(Message { title: app.text("Path copied"), body: path.into_owned(), ..Default::default() }),
                Err(why) => app.show(Message { kind: Kind::Error, title: app.text("Copy failed"), body: why, ..Default::default() }),
            }
        }
        (Button::Delete, Some(path)) => {
            // They have what is below everything that was drawn, also what was hidden. Found by what is in the file, so before.
            let drawings = oddsnap_history::drawings::files_for(&app.program.history().drawings, &path.to_string_lossy());
            if files::delete(&path) {
                crate::drawings::delete(&drawings, &app.log);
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
        (Button::Smaller, Some(path)) => {
            small::make_smaller(&app, path);
            preview::close(window);
        }
        (Button::Edit, path) => {
            match path.filter(|path| path.exists()) {
                Some(path) => edit::open_file(&app, path),
                None => edit::open_new(&app, Image::clone(&image), None),
            }
            preview::close(window);
        }
        (Button::Float, path) => {
            edit::pin(&app, Image::clone(&image), path.filter(|path| path.exists()));
            preview::close(window);
        }
        (Button::Share, path) => send_to_share(&app, window, image, path),
        (Button::Office, path) => office_menu(&app, window, image, path),
        (Button::Print, _) => print_it(&app, Image::clone(&image)),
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

/// In the language of the user.
pub(super) fn text(text: &str) -> String {
    APP.with(|app| app.borrow().clone()).map_or_else(|| text.to_owned(), |app| app.text(text))
}

/// Its file, or one that is only there for this. Then `act` gets it, and whether it has to be deleted later.
fn with_file(app: &Rc<App>, image: Rc<Image>, path: Option<PathBuf>, act: impl FnOnce(&Rc<App>, Result<(PathBuf, bool), String>) + Send + 'static) {
    if let Some(path) = path.filter(|path| path.exists()) {
        return act(app, Ok((path, false)));
    }
    let image = Image::clone(&image);
    std::thread::spawn(move || {
        let random: String = (0..4).map(|_| file_name::random()).collect();
        let path = std::env::temp_dir().join(format!("oddsnap_{random}.png"));
        let made = image.png().ok_or_else(|| "this picture cannot be saved in that format".to_owned());
        let made = made.and_then(|bytes| std::fs::write(&path, bytes).map_err(|why| why.to_string()));
        run_here(move |app| act(app, made.map(|()| (path, true))));
    });
}

fn send_to_share(app: &Rc<App>, window: Handle, image: Rc<Image>, path: Option<PathBuf>) {
    let saved = path.clone();
    with_file(app, image, path, move |app, file| {
        let is_open = preview::is_open(window);
        let area = monitor_under_pointer().map_or(Rect::EMPTY, |monitor| monitor.work);
        // The menu of a Mac comes out of the preview.
        let button = preview::under(window, Button::Share).filter(|_| cfg!(target_os = "macos"));
        let area = button.map_or(area, |at| Rect::new(at.x, at.y - 2, 1, 1));
        let shown = file.and_then(|(path, is_temporary)| {
            let shown = if is_open { open_with::share(&path, area, &|text| app.text(text)) } else { Ok(()) };
            if is_temporary {
                delete_later(path);
            }
            shown
        });
        if let Err(why) = shown {
            app.log.warning(&format!("preview.share: {why}"));
            if is_open {
                tell_about(app, Kind::Error, "Share failed", app.text("Windows could not open sharing. Save or copy the capture instead."), saved.as_deref());
            }
        }
    });
}

/// `body` is in the language of the user. A click shows the file, if there is one.
fn tell_about(app: &App, kind: Kind, title: &str, body: String, path: Option<&Path>) {
    if kind == Kind::Error {
        app.sounds.play(Heard::Error);
    }
    let message = Message { kind, title: app.text(title), body, ..Default::default() };
    match path.filter(|path| path.exists()) {
        Some(path) => app.show_quietly_with(message, path),
        None => app.show_quietly(message),
    }
}

/// `why` can come from Windows, in its own language.
pub(super) fn not_dragged(why: &str, path: Option<PathBuf>) {
    let Some(app) = APP.with(|app| app.borrow().clone()) else { return };
    tell_about(&app, Kind::Error, "Drag failed", app.text(why), path.as_deref());
}

/// Other apps that can get it.
fn office_menu(app: &Rc<App>, window: Handle, image: Rc<Image>, path: Option<PathBuf>) {
    if app.busy.get() {
        return;
    }
    let is_picture = path.as_deref().is_none_or(|path| !is_recording(path));
    let targets = if is_picture { office::installed() } else { Vec::new() };
    let row = |id, text: &str| Row::Entry(Item { id, text: app.text(text), ..Default::default() });
    let mut rows = vec![row(1, "Open with...")];
    if !targets.is_empty() {
        rows.push(Row::Line);
        rows.extend(targets.iter().enumerate().map(|(i, target)| row(i + 2, &format!("Insert into {}", target.name()))));
    }
    // It must not go away under its menu, or before it is known whether this worked.
    let Some(was_pinned) = preview::pin(window, true) else { return };
    let at = preview::under(window, Button::Office).unwrap_or_else(input::pointer);
    let chosen = menu::show(window, &rows, at, Corner::Top, app.texts.borrow().language.right_to_left, &app.look());
    let saved = path.clone();
    let end = move |app: &App, told: Option<(Kind, &str, String)>| {
        app.busy.set(false);
        if let Some((kind, title, body)) = told.filter(|_| preview::is_open(window)) {
            tell_about(app, kind, title, body, saved.as_deref());
        }
        preview::pin(window, was_pinned);
    };
    let Some(chosen) = chosen else { return end(app, None) };
    app.busy.set(true);
    with_file(app, image, path, move |app, file| match (file, chosen) {
        (Err(why), _) => end(app, Some((Kind::Error, if chosen == 1 { "Open with failed" } else { "Office send failed" }, why))),
        (Ok((path, is_temporary)), 1) => {
            let apps = app.values.borrow().get("OpenWithApps").clone();
            let opened = opening::open_with(&path, &apps);
            if is_temporary {
                delete_later(path);
            }
            end(app, match opened {
                Ok(opening::Opened::With(name)) => Some((Kind::default(), "Open with", app.texts.borrow().format("Opened {0}.", &[Arg::Text(&name)]))),
                Ok(opening::Opened::Asked) => Some((Kind::default(), "Open with", app.text("Choose an app from Windows."))),
                Ok(opening::Opened::Cancelled) => None,
                Err(why) => {
                    let body = "OddSnap could not open the image with another app. Save the capture or open it from History, then try Windows Open with.";
                    Some((Kind::Error, "Open with failed", format!("{}\n{}", app.text(body), app.text(&why))))
                }
            });
        }
        (Ok((path, is_temporary)), _) => {
            let target: Target = targets[chosen - 2];
            std::thread::spawn(move || {
                let sent = office::send(&path, target);
                if is_temporary {
                    let _ = std::fs::remove_file(&path);
                }
                run_here(move |app| {
                    end(app, Some(match sent {
                        Ok(()) => (Kind::default(), "Sent to Office", target.name().to_owned()),
                        Err(why) => {
                            let body = "OddSnap could not send the image to Office. Save the capture and insert it manually, or try another Office target.";
                            (Kind::Error, "Office send failed", format!("{}\n{}", app.text(body), app.text(&why)))
                        }
                    }));
                });
            });
        }
    });
}

pub(super) fn print_it(app: &Rc<App>, image: Image) {
    if app.busy.replace(true) {
        return;
    }
    let failed = move |why: String| run_here(move |app| app.show(Message { kind: Kind::Error, title: app.text("Printing failed"), body: why, ..Default::default() }));
    let asked = open_with::print(NO_WINDOW, image, Box::new(failed));
    app.busy.set(false);
    if let Err(why) = asked {
        failed(why);
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub(super) fn is_recording(path: &Path) -> bool {
    let ending = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    matches!(ending.as_str(), "mp4" | "webm" | "mkv" | "gif")
}

fn save_as(app: &App, window: Handle, image: Rc<Image>, path: Option<PathBuf>) {
    let recording = path.clone().filter(|path| is_recording(path));
    // It must not go away while its dialog is open.
    let Some(was_pinned) = preview::pin(window, true) else { return };
    app.busy.set(true);
    let chosen = match &recording {
        Some(path) => {
            let ending = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            files::ask_to_save(window, &name_of(path), &[(&ending.to_uppercase(), &[&ending])], &ending)
        }
        None => files::ask_where_to_save(window, path.as_deref(), false),
    };
    app.busy.set(false);
    preview::pin(window, was_pinned);
    let Some(chosen) = chosen else { return };
    match recording {
        Some(from) => in_background(done, move || -> Done {
            // There is more than one way to write the same place, and copying a file to itself empties it.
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
    let own = content_code(&settings.language, &this_pc::language()).to_owned();
    let is_pdf = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("pdf"));
    let tell: fn(&Rc<App>, Done) = if is_pdf { pdf_done } else { done };
    in_background(tell, move || -> Done {
        let bytes = if is_pdf {
            let mut read = |part: &Image| reading::lines(part, &settings.ocr_language, &own);
            let words = Reader { longest_side: reading::longest_side(), read: &mut read }.words(&image, 2.0, false);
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

/// It may come from the editor, so nothing is said about a preview.
fn pdf_done(app: &Rc<App>, result: Done) {
    match result {
        Err(why) => app.tell_error("Save failed", "", &why),
        saved => done(app, saved),
    }
}

pub(super) fn done(app: &Rc<App>, done: Done) {
    match done {
        Ok(path) => {
            app.sounds.play(Heard::Capture);
            app.show_quietly_with(Message { title: app.text("Saved"), body: name_of(&path), ..Default::default() }, &path);
        }
        Err(why) => keep::not_saved(app, &why),
    }
}
