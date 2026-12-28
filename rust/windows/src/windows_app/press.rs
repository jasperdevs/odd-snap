//! What the buttons of a preview do, as far as they need more than the preview.

use super::*;
use oddsnap_core::file_name;
use crate::{office, print, share};
use oddsnap_core::preview_buttons::Button;
use oddsnap_pictures::office::Target;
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

/// Its file, or one that is only there for this. Then `act` gets it, and whether it has to be deleted later.
fn with_file(app: &Rc<App>, image: Rc<Image>, path: Option<PathBuf>, act: impl FnOnce(&Rc<App>, Result<(PathBuf, bool), String>) + Send + 'static) {
    if let Some(path) = path.filter(|path| path.exists()) {
        return act(app, Ok((path, false)));
    }
    let (image, window) = (Image::clone(&image), TRAY_WINDOW.get() as isize);
    std::thread::spawn(move || {
        let random: String = (0..4).map(|_| file_name::random()).collect();
        let path = std::env::temp_dir().join(format!("oddsnap_{random}.png"));
        let made = image.png().ok_or_else(|| "this picture cannot be saved in that format".to_owned());
        let made = made.and_then(|bytes| std::fs::write(&path, bytes).map_err(|why| why.to_string()));
        run_here(window, move |app| act(app, made.map(|()| (path, true))));
    });
}

fn send_to_share(app: &Rc<App>, window: HWND, image: Rc<Image>, path: Option<PathBuf>) {
    let (window, saved) = (window as isize, path.clone());
    with_file(app, image, path, move |app, file| {
        let is_open = preview::is_open(window as HWND);
        let area = Monitor::under_pointer().map_or(Rect::EMPTY, |monitor| monitor.work);
        let shown = file.and_then(|(path, is_temporary)| {
            let shown = if is_open { share::show(&path, area, |text| app.text(text)) } else { Ok(()) };
            if is_temporary {
                office::delete_later(path);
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
fn office_menu(app: &Rc<App>, window: HWND, image: Rc<Image>, path: Option<PathBuf>) {
    if app.busy.get() {
        return;
    }
    let is_picture = path.as_deref().is_none_or(|path| !is_recording(path));
    let targets = if is_picture { office::installed() } else { Vec::new() };
    let mut items = vec![Item { id: 1, text: app.text("Open with..."), ..Default::default() }];
    if !targets.is_empty() {
        items.push(Item::default());
        items.extend(targets.iter().enumerate().map(|(i, target)| Item { id: i + 2, text: app.text(&format!("Insert into {}", target.name())), ..Default::default() }));
    }
    // It must not go away under its menu, or before it is known whether this worked.
    let Some(was_pinned) = preview::pin(window, true) else { return };
    let at = preview::under(window, Button::Office).unwrap_or_else(menu::pointer);
    let chosen = menu::show(TRAY_WINDOW.get(), &items, at, TPM_LEFTALIGN, &app.look());
    let (id, saved) = (window as isize, path.clone());
    let end = move |app: &App, told: Option<(Kind, &str, String)>| {
        app.busy.set(false);
        if let Some((kind, title, body)) = told.filter(|_| preview::is_open(id as HWND)) {
            tell_about(app, kind, title, body, saved.as_deref());
        }
        preview::pin(id as HWND, was_pinned);
    };
    let Some(chosen) = chosen else { return end(app, None) };
    app.busy.set(true);
    with_file(app, image, path, move |app, file| match (file, chosen) {
        (Err(why), _) => end(app, Some((Kind::Error, if chosen == 1 { "Open with failed" } else { "Office send failed" }, why))),
        (Ok((path, is_temporary)), 1) => {
            let apps = app.values.borrow().get("OpenWithApps").clone();
            let opened = office::open_with(&path, &apps);
            if is_temporary {
                office::delete_later(path);
            }
            end(app, match opened {
                Ok(office::Opened::With(name)) => Some((Kind::default(), "Open with", app.texts.borrow().format("Opened {0}.", &[Arg::Text(&name)]))),
                Ok(office::Opened::Asked) => Some((Kind::default(), "Open with", app.text("Choose an app from Windows."))),
                Ok(office::Opened::Cancelled) => None,
                Err(why) => {
                    let body = "OddSnap could not open the image with another app. Save the capture or open it from History, then try Windows Open with.";
                    Some((Kind::Error, "Open with failed", format!("{}\n{}", app.text(body), app.text(&why))))
                }
            });
        }
        (Ok((path, is_temporary)), _) => {
            let (target, tray): (Target, _) = (targets[chosen - 2], TRAY_WINDOW.get() as isize);
            std::thread::spawn(move || {
                let sent = office::send(&path, target);
                if is_temporary {
                    let _ = std::fs::remove_file(&path);
                }
                run_here(tray, move |app| {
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
    let tray = TRAY_WINDOW.get() as isize;
    let failed = move |why: String| run_here(tray, move |app| app.show(Message { kind: Kind::Error, title: app.text("Printing failed"), body: why, ..Default::default() }));
    let asked = print::print(null_mut(), image, failed);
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
