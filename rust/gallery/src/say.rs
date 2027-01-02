//! What the app says after it did something with a capture. The app shows it as a message.

use crate::tabs::{filled, Tab};
use oddsnap_history::{Entry, Kind, NoteKind};
use oddsnap_languages::{Arg, Texts};

/// In the language of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub title: String,
    pub body: String,
    pub is_error: bool,
}

fn said(texts: &Texts, title: &str, body: &str, is_error: bool) -> Said {
    Said { title: texts.translate(title).into_owned(), body: texts.translate(body).into_owned(), is_error }
}

fn error(texts: &Texts, title: &str, body: String) -> Said {
    Said { title: texts.translate(title).into_owned(), body, is_error: true }
}

/// Details of the system come on the next line, when there are any.
fn with(text: impl Into<String>, why: &str) -> String {
    let text = text.into();
    if why.trim().is_empty() { text } else { format!("{text}\n{why}") }
}

/// After `Action::Copy`, which takes the link if there is one, or after `Action::CopyCapture`.
pub fn copied(entry: &Entry, takes_link: bool, texts: &Texts) -> Said {
    if let Some(url) = filled(&entry.upload_url).filter(|_| takes_link) {
        return Said { body: url.into(), ..said(texts, "Upload link copied", "", false) };
    }
    match entry.kind {
        Kind::Gif => said(texts, "Copied", "GIF copied to clipboard", false),
        Kind::Video => said(texts, "Copied", "Video copied to clipboard", false),
        _ => {
            let size = if entry.width > 0 { format!("{} x {}", entry.width, entry.height) } else { String::new() };
            Said { body: texts.format("{0} screenshot copied", &[(&size).into()]).trim_start().into(), ..said(texts, "Copied", "", false) }
        }
    }
}

pub fn copy_failed(entry: &Entry, why: &str, texts: &Texts) -> Said {
    let (what, open) = match entry.kind {
        Kind::Gif => ("OddSnap could not copy this GIF history item.", "Try again from Settings -> History, or open the saved GIF manually."),
        Kind::Video => ("OddSnap could not copy this video history item.", "Try again from Settings -> History, or open the saved video manually."),
        _ => ("OddSnap could not copy this history item.", "Try again from Settings -> History, or open the saved screenshot manually."),
    };
    let open = if filled(&entry.upload_url).is_some() { "Open History and copy the visible upload link manually." } else { open };
    error(texts, "Copy failed", with(format!("{} {}", texts.translate(what), texts.translate(open)), why))
}

/// After the text of a card was copied, or why it was not.
pub fn note_copied(kind: NoteKind, text: &str, result: Result<(), &str>, texts: &Texts) -> Said {
    let failed = match (result, kind) {
        (Ok(()), NoteKind::Color) => return Said { body: text.into(), ..said(texts, "Copied", "", false) },
        (Ok(()), _) => return said(texts, "Copied", "Text copied", false),
        (_, NoteKind::Text) => "OddSnap could not copy this text history item. Try again from Settings -> History, or copy the visible text manually.",
        (_, NoteKind::Color) => "OddSnap could not copy this color history item. Try again from Settings -> History, or copy the visible color value manually.",
        (_, NoteKind::Code) => {
            "OddSnap could not copy this QR/barcode history item. Try again from Settings -> History, or copy the visible decoded value manually."
        }
    };
    error(texts, "Copy failed", with(texts.translate(failed), result.err().unwrap_or("")))
}

fn is_gone(name: &str, texts: &Texts) -> String {
    match name.trim() {
        "" => texts.translate("The saved file is no longer on disk.").into_owned(),
        name => texts.format("The saved file is no longer on disk: {0}", &[name.into()]),
    }
}

/// Before anything that needs the file.
pub fn missing(entry: &Entry, texts: &Texts) -> Said {
    error(texts, "File missing", with(is_gone(&entry.file_name, texts), &texts.translate("Restore the file or capture it again from History.")))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    File,
    Folder,
    /// The page of an upload.
    Link,
}

pub fn open_failed(what: Opens, why: &str, texts: &Texts) -> Said {
    let text = match what {
        Opens::File => "OddSnap could not open the saved file. Try again from Settings -> History, or open it from disk manually.",
        Opens::Folder => "OddSnap could not open the file location. Try again from Settings -> History, or open the folder manually.",
        Opens::Link => "OddSnap could not open the upload URL. Copy the link from Settings -> History and open it manually.",
    };
    error(texts, "Open failed", with(texts.translate(text), why))
}

/// `selected` is how many were to be deleted, or none for everything in the tab.
pub fn delete_failed(tab: Tab, selected: Option<usize>, why: &str, texts: &Texts) -> Said {
    let many = texts.translate(tab.many(selected.unwrap_or(2)));
    let text = match selected {
        Some(_) => "OddSnap could not finish deleting the selected {0}. Refresh History and try again.",
        None => "OddSnap could not finish deleting {0}. Refresh History and try again.",
    };
    error(texts, "Delete failed", with(texts.format(text, &[(&*many).into()]), why))
}

/// How an upload from History went. `provider` is the name of the place it goes to.
#[derive(Clone, Copy, Debug)]
pub enum Upload<'a> {
    /// It runs already.
    Running,
    /// The file is not there.
    Missing,
    /// It goes nowhere, or only to an AI chat.
    NotChosen { provider: Option<&'a str> },
    /// Something is missing in the settings of the place.
    NotReady { provider: &'a str, why: &'a str },
    Started,
    /// `copy_error`: the link could not be copied.
    Done { provider: &'a str, url: &'a str, copy_error: Option<&'a str> },
    Failed { provider: &'a str, why: &'a str, is_too_often: bool },
}

/// What to say, and the entry as it is saved now, if something is different.
pub fn after_upload(entry: &Entry, upload: Upload, texts: &Texts) -> (Said, Option<Entry>) {
    let translate = |text| texts.translate(text);
    let failed = |provider: &str, why: &str| {
        Some(Entry { upload_provider: Some(provider.into()), upload_error: Some(why.into()), ..entry.clone() })
    };
    let settings = |why: &str| with(translate("Check Settings -> Uploads, then retry from History."), &texts.translate(why));
    match upload {
        Upload::Running => (Said { body: entry.file_name.clone(), ..said(texts, "Upload already running", "", false) }, None),
        Upload::Started => (Said { body: entry.file_name.clone(), ..said(texts, "Uploading", "", false) }, None),
        Upload::Missing => {
            let next = translate("Restore the file or capture it again, then retry the upload from History.");
            (error(texts, "Upload failed", with(is_gone(&entry.file_name, texts), &next)), failed("Upload", "File no longer exists."))
        }
        Upload::NotChosen { provider } => {
            let why = "Choose an upload destination in Settings -> Uploads.";
            (error(texts, "Upload not configured", settings(why)), failed(provider.unwrap_or("Upload"), why))
        }
        Upload::NotReady { provider, why } => (error(texts, "Upload not configured", settings(why)), failed(provider, why)),
        Upload::Done { provider, url, copy_error } => {
            let new = Entry { upload_url: Some(url.into()), upload_provider: Some(provider.into()), upload_error: None, ..entry.clone() };
            let says = match copy_error {
                None => said(texts, "Uploaded", "Link copied", false),
                Some(why) => {
                    let next = "The upload finished, but OddSnap could not copy the link. Open History and copy the upload link manually.";
                    error(texts, "Uploaded, copy failed", with(translate(next), why))
                }
            };
            (says, Some(new))
        }
        Upload::Failed { provider, why, is_too_often } => {
            let why = if why.trim().is_empty() { "Upload failed." } else { why };
            let next = match is_too_often {
                true => translate("Try another upload destination or wait before retrying.").into_owned(),
                false => texts.format("Check {0} settings or try another upload destination.", &[Arg::Text(provider)]),
            };
            let title = if is_too_often { "Upload rate-limited" } else { "Upload failed" };
            (error(texts, title, format!("{provider}: {}\n{next}", translate(why))), failed(provider, why))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{entry, texts};

    #[test]
    fn copied_notes_say_what_they_are() {
        let en = texts("en");
        assert_eq!(note_copied(NoteKind::Color, "#FF8800", Ok(()), &en).body, "#FF8800");
        assert_eq!(note_copied(NoteKind::Code, "a", Ok(()), &en).body, "Text copied");
        let failed = note_copied(NoteKind::Text, "a", Err("busy"), &en);
        assert!(failed.is_error && failed.body.ends_with("visible text manually.\nbusy"));
    }

    #[test]
    fn copying() {
        let en = texts("en");
        let mut one = entry("a.png", Kind::Image, 0);
        assert_eq!(copied(&one, true, &en).body, "640 x 480 screenshot copied");
        one.upload_url = Some("https://example.com/a".into());
        assert_eq!(copied(&one, true, &en), Said { title: "Upload link copied".into(), body: "https://example.com/a".into(), is_error: false });
        assert_eq!(copied(&one, false, &en).title, "Copied");
        assert_eq!(copy_failed(&one, "In use", &en).body, "OddSnap could not copy this history item. Open History and copy the visible upload link manually.\nIn use");
        assert_eq!(missing(&one, &en).body, "The saved file is no longer on disk: a.png\nRestore the file or capture it again from History.");
    }

    #[test]
    fn uploading_changes_the_entry() {
        let en = texts("en");
        let one = Entry { upload_error: Some("before".into()), ..entry("a.png", Kind::Image, 0) };
        let (says, new) = after_upload(&one, Upload::Done { provider: "Imgur", url: "https://i.example/a", copy_error: None }, &en);
        let new = new.unwrap();
        assert_eq!((&*says.body, new.upload_url.as_deref(), new.upload_error), ("Link copied", Some("https://i.example/a"), None));
        let (says, new) = after_upload(&one, Upload::Failed { provider: "Imgur", why: "", is_too_often: false }, &en);
        assert_eq!(says.body, "Imgur: Upload failed.\nCheck Imgur settings or try another upload destination.");
        assert_eq!(new.unwrap().upload_error.unwrap(), "Upload failed.");
        assert!(after_upload(&one, Upload::Running, &en).1.is_none());
        let (says, new) = after_upload(&one, Upload::NotChosen { provider: None }, &en);
        assert_eq!((&*says.title, new.unwrap().upload_provider.unwrap()), ("Upload not configured", "Upload".into()));
    }

    #[test]
    fn deleting() {
        let en = texts("en");
        assert_eq!(delete_failed(Tab::Colors, Some(1), "", &en).body, "OddSnap could not finish deleting the selected color. Refresh History and try again.");
        assert_eq!(delete_failed(Tab::Colors, None, "In use", &en).body, "OddSnap could not finish deleting colors. Refresh History and try again.\nIn use");
    }
}
