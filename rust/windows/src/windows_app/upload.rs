//! Uploads in the app, and opening captures in the sites for "AI Redirect".

use super::*;
use oddsnap_gallery::Upload;
use oddsnap_history::{path_key, Entry, History};
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::{clean_error, google_lens_url, AiChat, Destination, Outcome as Sent, Uploader};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const LONGEST_LENS: Duration = Duration::from_secs(60);
/// From the button of a preview, which waits for it.
const LONGEST_LENS_OF_PREVIEW: Duration = Duration::from_secs(25);
const LONGEST_TEST: Duration = Duration::from_secs(20);
const NO_NEWS: &str = "Upload failed";

enum News {
    Sent(PathBuf, Destination, Sent),
    Lens(PathBuf, Sent),
    /// Once more, from History.
    Again(Box<Entry>, Destination, Sent),
    /// Its picture, so it can be dragged into the site that was opened.
    Opened(PathBuf, AiChat, Option<Image>),
}

/// One for the whole program, because it remembers which hosts are down.
pub(super) struct Uploads {
    uploader: Arc<Uploader>,
    /// Those from History, by `path_key`.
    running: RefCell<HashSet<String>>,
    /// Whether a test from the settings runs.
    test: Cell<bool>,
    /// Ends that test. The user closed the settings and wants to hear no more of it.
    test_stop: RefCell<Option<Stop>>,
}

impl Uploads {
    pub fn new(speaker: &extras::Speaker) -> Self {
        let speaker = speaker.clone();
        Self { uploader: Arc::new(Uploader::new(Internet).with_translation(move |text: &str| speaker.say(text))), running: RefCell::default(), test: Cell::default(), test_stop: RefCell::default() }
    }

    pub fn are_running(&self) -> bool {
        !self.running.borrow().is_empty() || self.test.get()
    }

    pub fn is_testing(&self) -> bool {
        self.test.get()
    }

    pub fn is_running(&self, path: &Path) -> bool {
        self.running.borrow().contains(&path_key(&path.to_string_lossy()))
    }
}

pub(super) fn destination(values: &Values) -> Destination {
    Destination::from_setting(values.int("ImageUploadDestination")).unwrap_or(Destination::None)
}

fn settings(values: &Values) -> oddsnap_uploads::Settings {
    let mut all = values.to_json()["ImageUploadSettings"].take();
    for name in oddsnap_uploads::SECRETS {
        let plain = values.secret(&format!("ImageUploadSettings.{name}"), &ThisUser).unwrap_or_default();
        all[name] = plain.into();
    }
    oddsnap_uploads::Settings::from_json(&all)
}

pub(super) fn site(values: &Values) -> AiChat {
    AiChat::from_setting(values.int("ImageUploadSettings.AiChatProvider"))
}

pub(super) fn send(app: &App, path: PathBuf) {
    let to = destination(&app.values.borrow());
    if to == Destination::AiChat {
        return redirect(app, path, None);
    }
    let settings = settings(&app.values.borrow());
    if let Some(why) = to.setup_error(&settings, &updates::translator(&app.settings.borrow().language)) {
        failed(app, &path, to.name(), &why);
        let body = format!("{}\n{why}", saved_to(app, &path));
        let action = Some(app.text("Open Upload Settings"));
        let message = Message { kind: Kind::Warning, title: app.text("Upload setup needed"), body, action, ..Default::default() };
        let open = || {
            if let Some(app) = APP.with(|app| app.borrow().clone()) {
                super::settings::open(&app, Some("Uploads"));
            }
        };
        preview::tell(&message, &app.settings.borrow().clone(), Some(Box::new(open)));
        return;
    }
    app.sounds.play(Heard::UploadStart);
    begins(app, &path);
    let (uploader, stop, log) = (app.uploads.uploader.clone(), app.stop.clone(), app.log.clone());
    in_background(news, move || {
        let sent = upload(&uploader, &log, &path, to, &settings, &stop);
        News::Sent(path, to, sent)
    });
}

/// Slow.
fn upload(uploader: &Uploader, log: &Log, path: &Path, to: Destination, settings: &oddsnap_uploads::Settings, stop: &Stop) -> Sent {
    let began = Instant::now();
    let sent = uploader.upload(path, to, settings, stop);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    log.took("perf.upload", began.elapsed(), 0, &format!("{} success={} file={name}", to.name(), sent.success));
    sent
}

/// Opens it in the chosen site. `shown` is its preview, if it has one.
pub(super) fn redirect(app: &App, path: PathBuf, shown: Option<Handle>) {
    let site = site(&app.values.borrow());
    open_in(app, path, shown, site);
}

pub(super) fn open_in(app: &App, path: PathBuf, shown: Option<Handle>, site: AiChat) {
    app.sounds.play(Heard::UploadStart);
    if site == AiChat::GoogleLens {
        let settings = settings(&app.values.borrow());
        let (uploader, stop) = (app.uploads.uploader.clone(), app.stop.clone());
        begins(app, &path);
        let longest = if shown.is_some() { LONGEST_LENS_OF_PREVIEW } else { LONGEST_LENS };
        return in_background(news, move || {
            // The user waits for the page.
            let sent = uploader.upload_for_google_lens(&path, &settings, &stop.until(Instant::now() + longest));
            News::Lens(path, sent)
        });
    }
    if site.start_url().is_empty() {
        let why = app.text("Choose an AI Redirect provider in Settings -> Uploads.");
        failed(app, &path, site.name(), &why);
        return tell_error(app, "AI Redirect not configured", format!("{}\n{why}", saved_to(app, &path)), &path);
    }
    if !open_site(app, site.start_url()) {
        return;
    }
    app.sounds.play(Heard::UploadDone);
    if let Some(window) = shown {
        // It is copied, stays, and can be dragged in.
        if preview::hand_over(window, site.start_url()) {
            return;
        }
    }
    in_background(news, move || {
        let picture = oddsnap_pictures::open::file(&path).ok();
        News::Opened(path, site, picture)
    });
}

/// From History, which tells more about it and shows that it runs.
pub(super) fn send_again(app: &App, entry: &Arc<Entry>) {
    let path = PathBuf::from(&entry.path);
    if app.uploads.is_running(&path) {
        return past::tell_upload(app, entry, Upload::Running);
    }
    if !path.exists() {
        return past::tell_upload(app, entry, Upload::Missing);
    }
    let to = destination(&app.values.borrow());
    if matches!(to, Destination::None | Destination::AiChat) {
        let provider = (to == Destination::AiChat).then(|| to.name());
        return past::tell_upload(app, entry, Upload::NotChosen { provider });
    }
    let settings = settings(&app.values.borrow());
    if let Some(why) = to.setup_error(&settings, &updates::translator(&app.settings.borrow().language)) {
        return past::tell_upload(app, entry, Upload::NotReady { provider: to.name(), why: &why });
    }
    begins(app, &path);
    past::tell_upload(app, entry, Upload::Started);
    past::changed();
    let (uploader, stop, log, entry) = (app.uploads.uploader.clone(), app.stop.clone(), app.log.clone(), Box::new(Entry::clone(entry)));
    in_background(news, move || {
        let sent = upload(&uploader, &log, &path, to, &settings, &stop);
        News::Again(entry, to, sent)
    });
}

/// The settings closed.
pub(super) fn stop_test(app: &App) {
    if let Some(stop) = app.uploads.test_stop.take() {
        stop.cancel();
    }
}

/// Sends a tiny picture, or opens the site. `is_ai`: the button for "AI Redirect".
pub(super) fn test(app: &App, is_ai: bool) {
    if app.uploads.test.get() {
        return;
    }
    let (to, site) = (destination(&app.values.borrow()), site(&app.values.borrow()));
    let is_ai = is_ai || to == Destination::AiChat;
    if is_ai && site != AiChat::GoogleLens {
        if !site.start_url().is_empty() && open_site(app, site.start_url()) {
            app.show(Message { title: app.text("AI redirect works"), body: site.name().into(), ..Default::default() });
        }
        return;
    }
    let settings = settings(&app.values.borrow());
    let (uploader, stop) = (app.uploads.uploader.clone(), Stop::default().until(Instant::now() + LONGEST_TEST));
    app.uploads.test.set(true);
    app.uploads.test_stop.replace(Some(stop.clone()));
    let over = stop.clone();
    in_background(move |app, sent| tested(app, is_ai, to, sent, over.is_over()), move || {
        let path = std::env::temp_dir().join(format!("oddsnap_test_{}.png", std::process::id()));
        let picture = Image { pixels: vec![0], width: 1, height: 1 };
        let written = picture.png().ok_or_else(|| "no memory".to_owned()).and_then(|png| std::fs::write(&path, png).map_err(|why| why.to_string()));
        let sent = written.map(|()| if is_ai { uploader.upload_for_google_lens(&path, &settings, &stop) } else { uploader.upload(&path, to, &settings, &stop) });
        let _ = std::fs::remove_file(&path);
        sent
    });
}

fn tested(app: &Rc<App>, is_ai: bool, to: Destination, sent: Result<Sent, String>, is_over: bool) {
    app.uploads.test.set(false);
    if app.uploads.test_stop.take().is_none() {
        return;
    }
    settings_window::refresh();
    let sent = match sent {
        Ok(sent) => sent,
        Err(why) => return app.tell_error("Test upload failed", "OddSnap could not complete the test upload. Check Settings -> Uploads or try another destination.", &why),
    };
    if sent.success && !sent.url.trim().is_empty() {
        let title = match google_lens_url(&sent.url) {
            _ if !is_ai => "Upload works",
            Ok(address) if open_site(app, &address) => "Google Lens works",
            _ => "Google Lens upload works",
        };
        return app.show(Message { title: app.text(title), body: sent.url, ..Default::default() });
    }
    let texts = app.texts.borrow().clone();
    let name = if sent.provider_name.trim().is_empty() { to.name().to_owned() } else { sent.provider_name };
    let why = if is_over {
        texts.format("Timed out after {0} seconds. Check your connection or try another upload destination.", &[Arg::Text(&LONGEST_TEST.as_secs().to_string())])
    } else if sent.error.trim().is_empty() {
        app.text("Upload returned no link.")
    } else {
        clean_error(&sent.error)
    };
    let advice = if sent.is_rate_limit {
        "{0} may be rate-limiting requests. Try another upload destination or wait before retrying."
    } else {
        "Check Settings -> Uploads for {0}, then try another upload destination."
    };
    let title = match (is_over, is_ai) {
        (true, _) => "Test upload timed out",
        (_, true) => "Google Lens upload failed",
        _ => "Upload failed",
    };
    let body = format!("{name}: {why}\n{}", texts.format(advice, &[Arg::Text(&name)]));
    app.show(Message { kind: Kind::Error, title: app.text(title), body, ..Default::default() });
}

pub(super) fn open_site(app: &App, address: &str) -> bool {
    let is_open = files::open(address);
    if !is_open {
        app.show(Message { kind: Kind::Error, title: app.text("Open failed"), body: app.text("Windows did not open the browser."), ..Default::default() });
    }
    is_open
}

/// Until its news come.
fn begins(app: &App, path: &Path) {
    app.uploads.running.borrow_mut().insert(path_key(&path.to_string_lossy()));
}

fn news(app: &Rc<App>, news: News) {
    let over = match &news {
        News::Sent(path, ..) | News::Lens(path, _) => Some(path_key(&path.to_string_lossy())),
        News::Again(entry, ..) => Some(path_key(&entry.path)),
        News::Opened(..) => None,
    };
    if let Some(over) = over {
        app.uploads.running.borrow_mut().remove(&over);
        idle::wait();
    }
    match news {
        News::Sent(path, to, sent) if sent.success => {
            app.sounds.play(Heard::UploadDone);
            let provider = if sent.provider_name.trim().is_empty() { to.name().to_owned() } else { sent.provider_name };
            succeeded(app, &path, sent.url.clone(), provider, true);
            let host = sent.url.split_once("://").map_or("link", |(_, rest)| rest.split(['/', '?', ':']).next().unwrap_or(rest)).to_owned();
            match app.copy_text(&sent.url) {
                Ok(()) => {
                    let body = app.texts.borrow().format("Link copied \u{b7} {0}", &[Arg::Text(&host)]);
                    tell(app, "Uploaded", body, &path);
                }
                Err(why) => {
                    let body = "Upload succeeded, but OddSnap could not copy the link. Open History and copy the upload link manually.";
                    tell_error(app, "Copy failed", format!("{}\n{why}", app.text(body)), &path);
                }
            }
        }
        News::Sent(path, to, sent) => {
            app.log.warning(&format!("upload.failed: {}: {}", to.name(), sent.error));
            let why = clean_error(&sent.error);
            failed(app, &path, to.name(), &why);
            let advice = if sent.is_rate_limit {
                app.text("Try another upload destination or wait before retrying.")
            } else {
                app.texts.borrow().format("Check {0} settings or try another upload destination.", &[Arg::Text(to.name())])
            };
            let title = if sent.is_rate_limit { "Upload rate-limited" } else { "Upload failed" };
            tell_error(app, title, format!("{}\n{}: {why}\n{advice}", saved_to(app, &path), to.name()), &path);
        }
        News::Again(entry, to, sent) => {
            let provider = if sent.provider_name.trim().is_empty() { to.name() } else { sent.provider_name.as_str() };
            if sent.success {
                app.sounds.play(Heard::UploadDone);
                let copy_error = app.copy_text(&sent.url).err();
                past::tell_upload(app, &entry, Upload::Done { provider, url: &sent.url, copy_error: copy_error.as_deref() });
            } else {
                app.log.warning(&format!("upload.failed: {}: {}", to.name(), sent.error));
                past::tell_upload(app, &entry, Upload::Failed { provider: to.name(), why: &clean_error(&sent.error), is_too_often: sent.is_rate_limit });
            }
            past::changed();
        }
        News::Lens(path, sent) => {
            let address = if sent.success { google_lens_url(&sent.url).map_err(str::to_owned) } else { Err(clean_error(&sent.error)) };
            let address = match address {
                Ok(address) => address,
                Err(why) => {
                    failed(app, &path, AiChat::GoogleLens.name(), &why);
                    return tell_error(app, "Google Lens upload failed", format!("{}\n{why}", saved_to(app, &path)), &path);
                }
            };
            succeeded(app, &path, sent.url, sent.provider_name.clone(), false);
            if open_site(app, &address) {
                app.sounds.play(Heard::UploadDone);
                let body = app.texts.borrow().format("Opened from {0}.", &[Arg::Text(&sent.provider_name)]);
                tell(app, "Google Lens Ready", body, &path);
            }
        }
        News::Opened(path, site, picture) => {
            let is_copied = picture.as_ref().is_some_and(|picture| clipboard::copy(picture, Some(&path)).is_ok());
            let says = match (&picture, is_copied) {
                (None, _) => "Opened {0}. Use Ctrl+V in the chat box.",
                (_, true) => "Opened {0}. This toast is pinned so you can drag the image in or press Ctrl+V.",
                (_, false) => "Opened {0}. Clipboard copy failed; drag the image from this pinned toast.",
            };
            let body = app.texts.borrow().format(says, &[Arg::Text(site.name())]);
            match picture {
                Some(picture) => {
                    let settings = app.settings.borrow().clone();
                    if let Some(window) = preview::show_titled(Rc::new(picture), (&app.text("AI Redirect Ready"), &body), &settings, true) {
                        preview::saved(window, Some(path));
                        preview::set_link(window, site.start_url());
                    }
                }
                None => tell(app, "AI Redirect Ready", body, &path),
            }
        }
    }
    settings_window::refresh();
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn saved_to(app: &App, path: &Path) -> String {
    app.texts.borrow().format("Saved to {0}", &[Arg::Text(&name_of(path))])
}

/// `body` is in the language of the user. A click shows the file.
fn tell(app: &App, title: &str, body: String, path: &Path) {
    app.show_quietly_with(Message { title: app.text(title), body, ..Default::default() }, path);
}

fn tell_error(app: &App, title: &str, body: String, path: &Path) {
    app.sounds.play(Heard::Error);
    app.show_quietly_with(Message { kind: Kind::Error, title: app.text(title), body, ..Default::default() }, path);
}

/// Changes what history knows about this file, if it is in there.
fn change(app: &App, path: &Path, edit: impl FnOnce(&mut Entry) + Send + 'static) {
    let path = path.to_string_lossy().to_lowercase();
    app.history.jobs().run(move |history: &History| {
        if let Some(entry) = history.entries().into_iter().find(|entry| entry.path.to_lowercase() == path) {
            let mut entry = (*entry).clone();
            edit(&mut entry);
            history.update(entry);
        }
    });
}

fn failed(app: &App, path: &Path, provider: &str, why: &str) {
    let (provider, why) = (provider.to_owned(), if why.trim().is_empty() { NO_NEWS } else { why }.to_owned());
    change(app, path, move |entry| (entry.upload_provider, entry.upload_error) = (Some(provider), Some(why)));
}

fn succeeded(app: &App, path: &Path, link: String, provider: String, names_file: bool) {
    change(app, path, move |entry| uploaded(entry, link, provider, names_file));
}

fn uploaded(entry: &mut Entry, link: String, provider: String, names_file: bool) {
    let was = entry.upload_provider.replace(provider.clone());
    if names_file && was.is_none_or(|was| was.trim().is_empty()) {
        // History shows where it went. The file itself keeps its name.
        let (name, start) = (name_of(Path::new(&entry.path)), format!("{}_", provider.to_lowercase()));
        entry.file_name = if name.to_lowercase().starts_with(&start) { name } else { start + &name };
    }
    (entry.upload_url, entry.upload_error) = (Some(link), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_knows_where_a_capture_went() {
        let mut entry = Entry {
            file_name: "a.png".into(),
            path: "/x/a.png".into(),
            captured_at: files::moment().moment(),
            width: 1,
            height: 1,
            size: 1,
            kind: Captured::Image,
            upload_url: None,
            upload_provider: None,
            upload_error: Some("no".into()),
        };
        uploaded(&mut entry, "https://a/b".into(), "Imgur".into(), true);
        assert_eq!((entry.file_name.as_str(), entry.upload_url.as_deref(), &entry.upload_error), ("imgur_a.png", Some("https://a/b"), &None));
        // Only the first upload names it.
        uploaded(&mut entry, "https://c".into(), "Catbox".into(), true);
        assert_eq!((entry.file_name.as_str(), entry.upload_provider.as_deref()), ("imgur_a.png", Some("Catbox")));
    }
}
