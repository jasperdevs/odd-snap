//! What happens with a picture that was taken: what is private is hidden, then it is copied, saved, shown or uploaded,
//! as the settings say.

use super::*;
use crate::drawings;
use oddsnap_core::file_name;
use oddsnap_drawing::Document;
use oddsnap_pictures::backdrop::{self, Style};
use oddsnap_pictures::read::Reader;
use oddsnap_pictures::{hide, open, save, smaller};
use std::sync::atomic::{AtomicU64, Ordering};

/// Where it is, or why not and the picture, which is then nowhere else.
type Result = std::result::Result<PathBuf, (std::io::Error, Image)>;

/// It was saved on another thread, or not.
pub(super) struct Saved {
    result: Result,
    then: Then,
    /// For one from an editor, which only goes on when it is saved.
    waits: Option<Box<(u64, Image, Settings, bool)>>,
    is_copy_only: bool,
    /// The copy that can be pasted as the file too, if that was promised before there was one.
    promised: Option<u64>,
}

/// More about a picture than what it looks like.
#[derive(Default)]
pub(super) struct With {
    pub sticker: Option<sticker::Extra>,
    /// The same picture with its drawings apart.
    pub document: Option<Document>,
    /// The file that is written again.
    pub replace: Option<PathBuf>,
    /// Without the background that every capture gets.
    pub keeps_background: bool,
    /// The editor it came from is told whether it is saved.
    pub done: Option<Done>,
    /// The window that a question is about, if there is one.
    pub owner: Handle,
}

pub(super) type Done = Box<dyn FnOnce(bool)>;

#[derive(Clone, Copy, PartialEq)]
enum Then {
    Nothing,
    Upload,
    /// To the site that was chosen for "AI Redirect".
    Redirect,
}

/// How this one is kept.
#[derive(Clone)]
struct Plan {
    settings: Settings,
    path: Option<PathBuf>,
    _reserved: Option<Arc<files::Reserved>>,
    sticker: Option<sticker::Extra>,
    document: Option<Document>,
    is_replaced: bool,
    /// Its number in `App::finishing`.
    done: Option<u64>,
    is_copy_only: bool,
    /// Where drawings are, and whether new ones are kept.
    drawings: (PathBuf, bool),
    then: Then,
    most_bytes: Option<u64>,
}

/// What a picture still needs before anyone gets it.
struct Changes {
    /// Words to hide, and whether to look for more by itself.
    private: Option<(String, bool)>,
    backdrop: Option<Style>,
    longest_side: i32,
    languages: (String, String),
}

pub(super) struct Changed {
    image: Image,
    plan: Box<Plan>,
    /// Why nobody knows whether something private is still in it.
    unchecked: Option<String>,
}

pub(super) fn keep(app: &App, image: Image, with: With) {
    let With { sticker, document, replace, keeps_background, done, owner } = with;
    let mut settings = app.settings.borrow().clone();
    if sticker.is_some() {
        // Only this one can be see-through everywhere.
        settings.format = Format::Png;
    }
    // These are about a capture. A sticker can be done while the next one is taken already, and an editor is not one.
    let is_capture = done.is_none() && sticker.is_none();
    let is_copy_only = is_capture && app.copy_only.take();
    if is_copy_only {
        (settings.copy, settings.save, settings.history, settings.show_in_folder) = (true, false, false, false);
    }
    let redirects = is_capture && app.redirects.take();
    let after = if sticker.is_some() { "_sticker" } else { "" };
    settings.save |= replace.is_some();
    let is_replaced = replace.is_some();
    // One that was changed only takes the place of the old one, and is shown and copied so that this is seen.
    let is_changed_sticker = is_replaced && sticker.is_some();
    settings.copy |= is_changed_sticker;
    settings.preview |= is_changed_sticker;
    let mut path = replace.or_else(|| settings.save.then(|| files::name_for(&image, &settings, &app.process.borrow(), after)));
    if settings.save && settings.ask_name && !is_replaced {
        app.busy.set(true);
        // The dialog only takes over a name with its folder, and that can be new.
        if let Some(folder) = path.as_deref().and_then(Path::parent) {
            let _ = std::fs::create_dir_all(folder);
        }
        path = files::ask_where_to_save(owner, path.as_deref(), true);
        app.busy.set(false);
        // The capture is not wanted after all.
        if path.is_none() {
            if let Some(done) = done {
                done(false);
            }
            return;
        }
    }
    // It is written later, and until then another one must not get the same name.
    let reserved = path.as_deref().filter(|_| !is_replaced).map(|path| Arc::new(files::Reserved::new(path)));
    let values = app.values.borrow();
    let has_file = settings.save || settings.history;
    let then = match upload::destination(&values) {
        _ if is_changed_sticker => Then::Nothing,
        _ if redirects && has_file => Then::Redirect,
        to if oddsnap_uploads::uploads_screenshot(to, values.is_on("AutoUploadScreenshots"), has_file, redirects) => Then::Upload,
        _ => Then::Nothing,
    };
    let most_bytes = u64::try_from(values.int("MaxScreenshotMegabytes")).ok().filter(|most| *most > 0 && sticker.is_none() && !is_replaced);
    let changes = Changes {
        private: (values.is_on("HidePrivateInfo") && sticker.is_none())
            .then(|| (values.secret("PrivateInfoKeywords", &ThisUser).unwrap_or_default(), values.is_on("FindPrivateInfo")))
            .filter(|(words, by_itself)| *by_itself || !words.trim().is_empty()),
        backdrop: (values.is_on("AddBackdrop") && sticker.is_none() && !redirects && !keeps_background).then(|| Style::from_json(&values.to_json()["Backdrop"])),
        longest_side: if is_changed_sticker { 0 } else { values.int("CaptureMaxLongEdge") as i32 },
        languages: (settings.ocr_language.clone(), content_code(&settings.language, &this_pc::language()).to_owned()),
    };
    let drawings = (app.program.history().drawings, values.is_on("KeepDrawingsChangeable"));
    drop(values);
    let done = done.map(|done| {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        app.finishing.borrow_mut().insert(number, done);
        number
    });
    let most_bytes = most_bytes.map(|most| most * 1_000_000);
    let mut plan = Plan { settings, path, _reserved: reserved, sticker, document, is_replaced, done, is_copy_only, drawings, then, most_bytes };
    if changes.are_none(&image) {
        return go_on(app, image, plan);
    }
    // Before it is copied, shown or saved, so nobody gets to see what has to be hidden.
    let log = app.log.clone();
    // The program does not end before it is done.
    app.work(move || {
        let (image, unchecked) = changes.make(image, &mut plan.document, &log);
        if unchecked.is_some() {
            // What is kept for later must not show it either.
            plan.document = None;
        }
        let made = Changed { image, plan: Box::new(plan), unchecked };
        run_here(move |app| changed(app, made));
    });
}

impl Changes {
    fn are_none(&self, image: &Image) -> bool {
        self.private.is_none() && self.backdrop.is_none() && (self.longest_side <= 0 || image.width.max(image.height) <= self.longest_side)
    }

    fn make(&self, mut image: Image, document: &mut Option<Document>, log: &Log) -> (Image, Option<String>) {
        let mut unchecked = None;
        if let Some((words, by_itself)) = &self.private {
            let mut read = |part: &Image| reading::lines(part, &self.languages.0, &self.languages.1);
            let mut reader = Reader { longest_side: reading::longest_side(), read: &mut read };
            let mut hidden = hide::hide(&mut image, words, *by_itself, &mut reader);
            if let (Ok(1..), Some(document)) = (&hidden, document.as_mut()) {
                document.original = None;
                let before = document.backdrop.as_mut().map(|before| &mut Arc::make_mut(&mut before.picture).image);
                for picture in [Some(&mut document.picture.image), before].into_iter().flatten() {
                    hidden = hidden.and_then(|_| hide::hide(picture, words, *by_itself, &mut reader));
                }
            }
            if let Err(why) = hidden {
                log.error(&format!("capture.hide-private-info: {why}"));
                unchecked = Some(why);
            }
        }
        if let Some(style) = &self.backdrop {
            let file = if style.background == Style::WALLPAPER { screen::wallpaper_anyway() } else { style.image_path.clone().map(PathBuf::from) };
            let picture = file.filter(|_| style.needs_picture()).and_then(|file| open::file(&file).ok());
            match backdrop::render(&image, style, picture.as_ref()) {
                Some(with_it) => {
                    image = with_it;
                    // Without memory for it, the drawings are part of the picture from now on.
                    *document = document.take().and_then(|document| {
                        let plain = &document.picture.image;
                        let (whole, place) = (backdrop::render(plain, style, picture.as_ref())?, backdrop::place(plain, style));
                        Some(document.on_backdrop(style.to_json(), whole, place))
                    });
                }
                // The plain screenshot is better than none.
                None => log.error("capture.backdrop: it could not be made"),
            }
        }
        (smaller::with_longest_side(&image, self.longest_side).unwrap_or(image), unchecked)
    }
}

fn changed(app: &Rc<App>, changed: Changed) {
    let Changed { image, mut plan, unchecked } = changed;
    if unchecked.is_some() {
        // Not to the internet, as long as nobody looked at it.
        plan.then = Then::Nothing;
    }
    go_on(app, image, *plan);
    if unchecked.is_some() {
        let body = "OddSnap could not read the text in this screenshot, so it was not uploaded. Check it before you share it.";
        app.show(Message { kind: Kind::Error, title: app.text("Private info was not hidden"), body: app.text(body), ..Default::default() });
    }
}

fn go_on(app: &App, image: Image, plan: Plan) {
    if plan.done.is_some() && (plan.settings.save || plan.settings.history) {
        return save_soon(app, None, None, image, plan);
    }
    finish(app, plan.done, true);
    let before = clipboard::copies();
    let file = plan.path.as_deref().filter(|_| plan.most_bytes.is_none());
    let shown = show(app, &image, &plan.settings, file, plan.then, plan.sticker.is_some());
    let promised = Some(clipboard::copies()).filter(|copy| file.is_some() && *copy != before);
    if plan.settings.save || plan.settings.history {
        // The preview does not wait for it.
        save_soon(app, shown, promised, image, plan);
    }
}

fn finish(app: &App, done: Option<u64>, is_saved: bool) {
    let done = done.and_then(|done| app.finishing.borrow_mut().remove(&done));
    if let Some(done) = done {
        done(is_saved);
    }
}

/// Copies it and shows its preview, as the settings say.
fn show(app: &App, image: &Image, settings: &Settings, path: Option<&Path>, then: Then, is_sticker: bool) -> Option<Handle> {
    // With its file, which is there by the time that someone pastes it. A smaller one can get another name.
    let copied = settings.copy.then(|| clipboard::copy(image, path));
    if let Some(Err(why)) = copied {
        app.tell_error("Copy failed", "OddSnap could not copy the capture. The result flow will continue.", &app.text(why));
        preview::keep_for_next();
    }
    if app.leaving.get() {
        return None;
    }
    let is_copied = copied == Some(Ok(()));
    // A sticker is shown too, because it is worth a look.
    if then != Then::Nothing && !(is_sticker && then == Then::Upload) {
        // Uploading tells how it went.
        None
    } else if settings.preview || !(is_copied || settings.save || settings.history) {
        app.sounds.play(Heard::Capture);
        preview::show(Rc::new(image.clone()), settings, settings.pin_previews)
    } else {
        if is_sticker {
            app.tell(if is_copied { "Sticker copied" } else { "Sticker ready" }, "");
        }
        None
    }
}

fn save_soon(app: &App, shown: Option<Handle>, promised: Option<u64>, image: Image, plan: Plan) {
    let shown = shown.unwrap_or(NO_WINDOW);
    let (jobs, log) = (app.history.jobs(), app.log.clone());
    let forget = past::forgetting(&app.values.borrow());
    // The program does not end before it is written.
    app.work(move || {
        let (then, is_copy_only) = (plan.then, plan.is_copy_only);
        let waits = plan.done.map(|done| Box::new((done, image.clone(), plan.settings.clone(), plan.sticker.is_some())));
        let stored = caught::attempt(|| store(&image, plan, &jobs, &log)).unwrap_or_else(|why| Err(std::io::Error::other(why)));
        let result = stored.map_err(|why| (why, image));
        forget(&jobs);
        run_here(move |app| saved(app, shown, Saved { result, then, waits, is_copy_only, promised }));
    });
}

/// Saves it as a file and in history. Without a file it is only in history.
fn store(image: &Image, plan: Plan, jobs: &history::Jobs, log: &Arc<Log>) -> std::io::Result<PathBuf> {
    let Plan { settings, path, sticker, document, is_replaced, drawings: (all_drawings, are_kept), most_bytes, .. } = plan;
    let extra = Kept { sticker, document, folder: are_kept.then(|| all_drawings.clone()) };
    let sticker = extra.sticker.as_ref();
    let (width, height) = (image.width, image.height);
    let not_possible = || std::io::Error::other("this picture cannot be saved in the chosen format");
    if let Some(mut path) = path {
        let format = save::format_of(&path).unwrap_or(settings.format);
        let mut bytes = save::file(image, format, settings.jpeg_quality).ok_or_else(not_possible)?;
        if let Some(most) = most_bytes.filter(|most| bytes.len() as u64 > *most) {
            let (smaller, format) = smaller::fit(image, most).ok_or_else(not_possible)?;
            if Some(format) != save::format_of(&path) {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                path = file_name::available(&path.with_file_name(""), &name, format.ending());
            }
            bytes = smaller;
        }
        // Found by the old content of the file, and only gone once the new one is there.
        let before = if is_replaced { oddsnap_history::drawings::files_for(&all_drawings, &path.to_string_lossy()) } else { Vec::new() };
        file_name::write(&path, &bytes)?;
        drawings::delete(&before, log);
        if settings.history {
            let kind = if sticker.is_some() { Captured::Sticker } else { Captured::Image };
            track(jobs, log, &path, (width, height), kind, sticker.map(|sticker| sticker.provider.clone()));
        }
        extra.keep(&path, log);
        return Ok(path);
    }
    let ending = settings.format.ending();
    let bytes = save::file(image, settings.format, settings.jpeg_quality).ok_or_else(not_possible)?;
    let provider = sticker.map(|sticker| sticker.provider.clone());
    let entry = jobs.ask(move |history| match provider {
        Some(provider) => history.save_sticker(&bytes, width, height, Some(&provider)),
        None => history.save_capture(&bytes, ending, width, height),
    });
    let entry = entry.ok_or_else(|| std::io::Error::other("history could not be read"))??;
    let path = PathBuf::from(&entry.path);
    extra.keep(&path, log);
    Ok(path)
}

/// Puts a file that is there in history.
pub(super) fn track(jobs: &history::Jobs, log: &Arc<Log>, path: &Path, (width, height): (i32, i32), kind: Captured, provider: Option<String>) {
    let (name, log) = (path.to_string_lossy().into_owned(), log.clone());
    jobs.run(move |history| {
        if let Err(why) = history.track(&name, width, height, kind, provider.as_deref()) {
            not_tracked(&log, "history.track", &name, &why.to_string());
        }
    });
}

/// A file that was deleted right after it was saved is no mistake.
pub(super) fn not_tracked(log: &Log, what: &str, path: &str, why: &str) {
    let text = format!("{what}: {why}");
    if Path::new(path).exists() { log.error(&text) } else { log.warning(&text) }
}

/// So it can be changed later. Without this that is only less good.
struct Kept {
    sticker: Option<sticker::Extra>,
    document: Option<Document>,
    folder: Option<PathBuf>,
}

impl Kept {
    fn keep(self, path: &Path, log: &Log) {
        let Some(folder) = self.folder else { return };
        if let Some(document) = self.sticker.and_then(|sticker| sticker.document) {
            if let Err(why) = oddsnap_stickers::save(&folder, path, &document) {
                log.warning(&format!("stickers.keep: {why}"));
            }
        }
        if let Some(mut document) = self.document.filter(drawings::has_any) {
            if let Err(why) = drawings::save(&folder, path, &mut document) {
                log.warning(&format!("drawings.keep: {why}"));
            }
        }
    }
}

/// `window` is its preview, if it has one.
fn saved(app: &Rc<App>, mut window: Handle, saved: Saved) {
    if let Some(waits) = saved.waits {
        let (done, image, settings, is_sticker) = *waits;
        finish(app, Some(done), saved.result.is_ok());
        match &saved.result {
            Ok(path) => window = show(app, &image, &settings, Some(path), saved.then, is_sticker).unwrap_or(NO_WINDOW),
            // It is still open where it came from.
            Err((why, _)) => return not_saved(app, &why.to_string()),
        }
    }
    if saved.result.is_ok() && !saved.is_copy_only {
        past::after_capture(app);
    }
    match saved.result {
        Ok(path) => {
            if app.settings.borrow().show_in_folder {
                files::show_in_folder(&path);
            }
            match saved.then {
                Then::Nothing => {
                    preview::saved(window, Some(path));
                }
                Then::Upload => upload::send(app, path),
                Then::Redirect => upload::redirect(app, path, None),
            }
        }
        Err((why, image)) => {
            // There will be no such file to paste.
            if saved.promised.is_some_and(clipboard::is_still_there) {
                let _ = clipboard::copy(&image, None);
            }
            if !preview::saved(window, None) {
                let settings = app.settings.borrow().clone();
                if let Some(window) = preview::show(Rc::new(image), &settings, true) {
                    preview::saved(window, None);
                }
            }
            not_saved(app, &format!("{}: {why}", app.settings.borrow().folder.display()));
        }
    }
}

pub(super) fn not_saved(app: &App, details: &str) {
    app.tell_error("Save failed", "OddSnap could not save the preview. Choose another folder or check write permissions.", details);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes() -> Changes {
        Changes { private: None, backdrop: None, longest_side: 0, languages: ("auto".into(), "en-US".into()) }
    }

    #[test]
    fn a_picture_only_waits_when_something_has_to_change() {
        let image = Image { pixels: vec![0xFF20_4060; 60 * 40], width: 60, height: 40 };
        let log = Log::new(std::env::temp_dir(), files::now);
        assert!(changes().are_none(&image));
        assert!(Changes { longest_side: 60, ..changes() }.are_none(&image));
        let small = Changes { longest_side: 30, ..changes() };
        assert!(!small.are_none(&image));
        let (made, unchecked) = small.make(image.clone(), &mut None, &log);
        assert_eq!((made.width, made.height, unchecked), (30, 20, None));
        let on_blue = Changes { backdrop: Some(Style::default()), ..changes() };
        let (made, _) = on_blue.make(image.clone(), &mut None, &log);
        assert!(made.width > 60 && made.height > 40);
    }

    #[test]
    fn a_private_word_is_gone_before_anyone_gets_the_picture() {
        use oddsnap_core::read_text::{Line, Word};
        let (width, height) = (400, 100);
        let pixels = (0..width * height).map(|i| if (i / 3 + i / width / 3) % 2 == 0 { 0xFFFF_FFFF } else { 0xFF00_0000 }).collect();
        let image = Image { pixels, width, height };
        let word = |text: &str, x: f64| Word { text: text.into(), x, y: 60.0, w: 200.0, h: 40.0 };
        let words = vec![word("password", 50.0), word("hunter2024", 450.0)];
        *oddsnap_desktop::system::reading::FOUND.lock().unwrap() = vec![Line { text: "password hunter2024".into(), words }];
        let log = Log::new(std::env::temp_dir(), files::now);
        let hides = Changes { private: Some(("hunter2024".into(), false)), ..changes() };
        let (made, unchecked) = hides.make(image.clone(), &mut None, &log);
        oddsnap_desktop::system::reading::FOUND.lock().unwrap().clear();
        assert_eq!(unchecked, None);
        let changed: Vec<i32> = (0..width * height).filter(|i| made.pixels[*i as usize] != image.pixels[*i as usize]).map(|i| i % width).collect();
        assert!(changed.len() > 500 && changed.iter().all(|x| *x > 90), "{} {:?}", changed.len(), changed.iter().min());
    }
}
