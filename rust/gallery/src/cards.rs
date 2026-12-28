//! What the card of a capture says, and what its menu offers.

use oddsnap_uploads::history_logo;
use crate::dates::{ago, size, Dates};
use crate::tabs::filled;
use oddsnap_history::{Entry, Kind};
use oddsnap_languages::Texts;

/// The places on the web that a picture can be opened in. None of them needs to be set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ai {
    ChatGpt,
    Claude,
    Gemini,
    GoogleLens,
}

impl Ai {
    pub const ALL: [Self; 4] = [Self::ChatGpt, Self::Claude, Self::Gemini, Self::GoogleLens];

    /// A name, so it has no translation.
    pub fn name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Claude => "Claude",
            Self::Gemini => "Gemini",
            Self::GoogleLens => "Google Lens",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::GoogleLens => "Uploads the image to a public host, because Google Lens needs a link.",
            _ => "Opens the site and copies the image, ready to paste.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The link of its upload if it has one, or else the capture.
    Copy,
    /// The capture itself, whether it has a link or not.
    CopyCapture,
    CopyPath,
    OpenLink,
    /// Also once more, and after one that failed.
    Upload,
    OpenIn(Ai),
    /// For a picture that cannot be edited here, the app opens it as a file.
    Edit,
    Pin,
    Print,
    MakeSmaller,
    OpenFile,
    ShowInFolder,
    /// Asked for already.
    Delete,
}

/// In the language of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub action: Action,
    pub label: String,
    pub help: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Menu {
    Item(MenuItem),
    Under(String, Vec<MenuItem>),
    Line,
}

/// In English, as it goes into other texts.
pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Gif => "GIF",
        Kind::Video => "video",
        Kind::Sticker => "sticker",
        _ => "screenshot",
    }
}

fn is_moving(kind: Kind) -> bool {
    matches!(kind, Kind::Video | Kind::Gif)
}

pub(crate) fn item(texts: &Texts, action: Action, label: &str, help: &str) -> MenuItem {
    MenuItem { action, label: texts.translate(label).into_owned(), help: texts.translate(help).into_owned(), enabled: true }
}

pub(crate) fn open_in(texts: &Texts) -> Menu {
    let items = Ai::ALL.map(|ai| MenuItem { action: Action::OpenIn(ai), label: ai.name().into(), help: texts.translate(ai.help()).into_owned(), enabled: true });
    Menu::Under(texts.translate("Open in").into_owned(), items.into())
}

/// What can be done with a capture. `exists` is about its file.
pub fn menu(entry: &Entry, exists: bool, is_uploading: bool, texts: &Texts) -> Vec<Menu> {
    let mut all = Vec::new();
    let mut add = |action, label: &str, help: &str| all.push(Menu::Item(item(texts, action, label, help)));
    let (link, failed, kind) = (filled(&entry.upload_url).is_some(), filled(&entry.upload_error).is_some(), entry.kind);
    match (link, failed, kind) {
        (true, true, _) => add(Action::Copy, "Copy previous link", "Copy the previous upload link for this history item."),
        (true, false, _) => add(Action::Copy, "Copy link", "Copy this history item's upload link."),
        _ => {
            let label = match kind {
                Kind::Gif => "Copy GIF",
                Kind::Video => "Copy video",
                _ => "Copy image",
            };
            let help = texts.format("Copy this {0} history item.", &[(&*texts.translate(kind_name(kind))).into()]);
            add(Action::Copy, label, &help);
        }
    }
    match (link, failed) {
        (true, true) => add(Action::OpenLink, "Open previous link", "Open the previous upload link for this history item."),
        (true, false) => add(Action::OpenLink, "Open URL", "Open this history item's upload URL."),
        _ => {}
    }
    if exists {
        match (is_uploading, failed, link) {
            (true, ..) => add(Action::Upload, "Uploading...", "This history item upload is already running."),
            (_, true, _) => add(Action::Upload, "Retry upload", "Retry uploading this file with the current Uploads settings."),
            (.., true) => add(Action::Upload, "Re-upload", "Upload this file again with the current Uploads settings."),
            _ => add(Action::Upload, "Upload now", "Upload this file with the current Uploads settings."),
        }
    }
    let has_path = !entry.path.trim().is_empty();
    let mut last = Vec::new();
    if has_path {
        let mut add = |action, label: &str, help: &str| last.push(Menu::Item(item(texts, action, label, help)));
        match kind {
            Kind::Image => {
                add(Action::Edit, "Edit", "Draw on this capture, or change what is already drawn on it.");
                add(Action::Pin, "Pin on top", "Keep this capture above other windows at full size.");
                add(Action::Print, "Print", "Print this capture.");
            }
            Kind::Sticker => add(Action::Edit, "Edit", "Bring back or erase parts of this sticker."),
            Kind::Video | Kind::Gif => add(Action::Edit, "Edit", "Cut this recording, change its speed, or add captions."),
            Kind::Other(_) => {}
        }
        if kind == Kind::Image || is_moving(kind) {
            add(Action::MakeSmaller, "Make smaller", "Save a copy that fits into the size you choose.");
        }
        add(Action::OpenFile, "Open in default app", "Open this file outside of OddSnap.");
        add(Action::ShowInFolder, "Show in folder", "Show this file in File Explorer.");
        if kind == Kind::Image {
            last.insert(0, open_in(texts));
        }
    }
    for one in &mut all {
        if let Menu::Item(one) = one {
            one.enabled = !(is_uploading && one.action == Action::Upload);
        }
    }
    all.extend(last);
    all.push(Menu::Line);
    all.push(Menu::Item(item(texts, Action::Delete, "Delete", "")));
    all
}

/// One line below the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// What a screen reader says it is.
    pub name: String,
    pub is_error: bool,
}

/// The texts of a card, in the language of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub title: String,
    pub lines: Vec<Line>,
    pub name: String,
    pub tip: String,
    pub help: String,
    /// The sign in the corner for a GIF, with its name.
    pub mark: Option<(&'static str, String)>,
    /// A play sign over the picture has this name.
    pub plays: Option<String>,
    /// Who has the upload, in at most four letters, and as a sentence.
    pub provider: Option<(String, String)>,
    /// The picture for it, for `oddsnap_pages::logo`. Without one there are the letters.
    pub logo: Option<&'static str>,
    pub more_name: String,
}

/// How many lines `info` has for it, without writing them.
pub fn lines_of(entry: &Entry) -> usize {
    1 + usize::from(filled(&entry.upload_error).or(filled(&entry.upload_url)).is_some())
}

/// Where no logo fits: the first letters of the name.
pub fn badge_of(provider: &str) -> String {
    match provider.trim() {
        "" => String::new(),
        name if name.eq_ignore_ascii_case("remove.bg") => "RBG".into(),
        name if name.eq_ignore_ascii_case("photoroom") => "PR".into(),
        name if name.eq_ignore_ascii_case("local") => "LCL".into(),
        name => name.to_uppercase().chars().take(4).collect(),
    }
}

/// `status` is what the search index says about a screenshot, `found` where the search found something, and both only
/// for those that want to see them.
pub fn info(entry: &Entry, status: &str, found: &str, dates: &dyn Dates, texts: &Texts) -> Info {
    let translate = |text: &str| texts.translate(text).into_owned();
    let kind = translate(kind_name(entry.kind));
    let of_kind = |text: &str| texts.format(text, &[(&kind).into()]);
    let line = |text: String, name: &str| Line { text, name: translate(name), is_error: false };
    let when = ago(entry.captured_at, dates, texts);
    let mut lines = Vec::new();
    if is_moving(entry.kind) {
        lines.push(line(format!("{} \u{b7} {when}", size(entry.size, texts.language.decimal)), "Media capture time"));
    } else if matches!(status, "OCR ready" | "Indexed" | "No text" | "OCR error" | "OCR failed") {
        lines.push(line(format!("{when} \u{b7} {}", translate(status)), "History capture time and search status"));
    } else {
        lines.push(line(when, "History capture time"));
    }
    if let Some(error) = filled(&entry.upload_error) {
        lines.push(Line { is_error: true, ..line(translate(error), "Upload error") });
    } else if let Some(url) = filled(&entry.upload_url) {
        lines.push(line(url.into(), "Upload link"));
    }
    if !found.is_empty() {
        lines.push(line(found.into(), "Image search match"));
    }
    let provider = filled(&entry.upload_provider).map(|name| (badge_of(name), texts.format("Uploaded with {0}.", &[name.trim().into()])));
    Info {
        title: entry.file_name.clone(),
        lines,
        name: of_kind("{0} history item"),
        tip: of_kind("Open this {0} history item"),
        help: translate(
            "Press Enter or Space to open this history item. Press Ctrl+C to copy it or its upload link. In select mode, press Enter or Space to select it.",
        ),
        mark: (entry.kind == Kind::Gif).then(|| ("GIF", translate("This history item is an animated GIF."))),
        plays: (entry.kind == Kind::Video).then(|| translate("This history item is a video. Press Enter or Space to open it.")),
        logo: filled(&entry.upload_provider).and_then(history_logo),
        provider,
        more_name: translate("Open history item actions"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{dates, entry, texts};

    fn labels(menu: &[Menu]) -> Vec<&str> {
        menu.iter().map(|m| match m { Menu::Item(item) => &*item.label, Menu::Under(label, _) => label, Menu::Line => "-" }).collect()
    }

    #[test]
    fn a_menu_has_what_works_for_that_kind() {
        let en = texts("en");
        let of = |kind| labels(&menu(&entry("a", kind, 0), true, false, &en)).join(", ");
        assert_eq!(of(Kind::Image), "Copy image, Upload now, Open in, Edit, Pin on top, Print, Make smaller, Open in default app, Show in folder, -, Delete");
        assert_eq!(of(Kind::Sticker), "Copy image, Upload now, Edit, Open in default app, Show in folder, -, Delete");
        assert_eq!(of(Kind::Gif), "Copy GIF, Upload now, Edit, Make smaller, Open in default app, Show in folder, -, Delete");
        assert_eq!(of(Kind::Video), "Copy video, Upload now, Edit, Make smaller, Open in default app, Show in folder, -, Delete");
    }

    #[test]
    fn a_menu_follows_the_upload() {
        let en = texts("en");
        let mut one = entry("a.png", Kind::Image, 0);
        one.upload_url = Some("https://example.com/a".into());
        assert_eq!(labels(&menu(&one, true, false, &en))[..3], ["Copy link", "Open URL", "Re-upload"]);
        one.upload_error = Some("Too large".into());
        assert_eq!(labels(&menu(&one, true, false, &en))[..3], ["Copy previous link", "Open previous link", "Retry upload"]);
        let running = menu(&one, true, true, &en);
        assert!(matches!(&running[2], Menu::Item(item) if item.label == "Uploading..." && !item.enabled));
        assert!(matches!(&running[0], Menu::Item(item) if item.enabled));
        // Without its file there is nothing to upload.
        assert_eq!(labels(&menu(&one, false, false, &en))[2], "Open in");
    }

    #[test]
    fn a_card_says_what_is_known() {
        let en = texts("en");
        let mut one = entry("a.png", Kind::Image, 5);
        let lines = |entry: &Entry, status| info(entry, status, "", &dates(), &en).lines.into_iter().map(|l| l.text).collect::<Vec<_>>();
        assert_eq!(lines(&one, "Pending index"), ["5m ago"]);
        assert_eq!(lines(&one, "OCR ready"), ["5m ago \u{b7} OCR ready"]);
        one.upload_url = Some("https://example.com/a".into());
        one.upload_provider = Some("Catbox".into());
        assert_eq!(lines(&one, ""), ["5m ago", "https://example.com/a"]);
        assert_eq!((lines_of(&one), lines_of(&entry("b", Kind::Gif, 0))), (2, 1));
        assert_eq!(info(&one, "", "", &dates(), &en).provider.unwrap(), ("CATB".into(), "Uploaded with Catbox.".into()));
        assert_eq!(info(&one, "", "", &dates(), &en).logo, Some("catbox_sq.png"));
        one.upload_error = Some("Too large".into());
        assert!(info(&one, "", "Match: OCR", &dates(), &en).lines[1].is_error);
        let gif = info(&entry("a.gif", Kind::Gif, 5), "", "", &dates(), &en);
        assert_eq!((&*gif.lines[0].text, gif.mark.unwrap().0, &*gif.name), ("2.0 KB \u{b7} 5m ago", "GIF", "GIF history item"));
    }
}
