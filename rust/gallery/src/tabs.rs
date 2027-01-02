//! What there is to look through, and which uploads of it.

use oddsnap_history::{Entry, Kind, NoteKind};

/// What a choice says, for the pointer, for a screen reader, and what it does. All in English, as keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    pub label: &'static str,
    pub tip: &'static str,
    pub name: &'static str,
    pub help: &'static str,
}

const fn words(label: &'static str, tip: &'static str, name: &'static str, help: &'static str) -> Words {
    Words { label, tip, name, help }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Images,
    Text,
    Videos,
    Colors,
    Stickers,
    Codes,
}

impl Tab {
    pub const ALL: [Self; 6] = [Self::Images, Self::Text, Self::Videos, Self::Colors, Self::Stickers, Self::Codes];

    pub fn words(self) -> Words {
        match self {
            Self::Images => words("Images", "Show screenshot history", "Image history", "Show saved screenshot captures."),
            Self::Text => words("Text", "Show OCR text history", "Text history", "Show saved OCR text captures."),
            Self::Videos => words("Videos/GIFs", "Show video and GIF history", "Video and GIF history", "Show saved video recordings and GIF captures."),
            Self::Colors => words("Colors", "Show color history", "Color history", "Show saved color picks."),
            Self::Stickers => words("Stickers", "Show sticker history", "Sticker history", "Show saved sticker captures."),
            Self::Codes => words("Codes", "Show QR and barcode history", "Code history", "Show saved QR and barcode scans."),
        }
    }

    /// Those with files. Nothing for the others.
    pub fn kinds(self) -> &'static [Kind] {
        match self {
            Self::Images => &[Kind::Image],
            Self::Videos => &[Kind::Gif, Kind::Video],
            Self::Stickers => &[Kind::Sticker],
            _ => &[],
        }
    }

    pub fn note_kind(self) -> Option<NoteKind> {
        match self {
            Self::Text => Some(NoteKind::Text),
            Self::Colors => Some(NoteKind::Color),
            Self::Codes => Some(NoteKind::Code),
            _ => None,
        }
    }

    pub fn has_files(self) -> bool {
        self.note_kind().is_none()
    }

    /// In the middle of a sentence.
    pub(crate) fn many(self, count: usize) -> &'static str {
        let (one, more) = match self {
            Self::Images => ("screenshot", "screenshots"),
            Self::Text => ("text capture", "text captures"),
            Self::Videos => ("video/GIF", "videos/GIFs"),
            Self::Colors => ("color", "colors"),
            Self::Stickers => ("sticker", "stickers"),
            Self::Codes => ("QR/barcode scan", "QR/barcode scans"),
        };
        if count == 1 { one } else { more }
    }

    /// The category in the texts of the upload filters: in a sentence and at the start of one.
    pub(crate) fn of_uploads(self) -> (&'static str, &'static str) {
        match self {
            Self::Videos => ("video/GIF history", "Video/GIF"),
            Self::Stickers => ("sticker history", "Sticker"),
            _ => ("screenshot history", "Screenshot"),
        }
    }

    /// The search field: what is in it while it is empty, its name and what it does. None where there is no search.
    pub(crate) fn search(self) -> Option<Words> {
        Some(match self {
            Self::Images => words("Search screenshots", "", "Screenshot history search", "Search screenshots by file name or indexed OCR text."),
            Self::Text => words("Search text captures", "", "Text history search", "Search saved OCR text captures."),
            Self::Colors => words("Search hex, RGB, or color names", "", "Color history search", "Search saved colors by hex value, RGB values, or color names."),
            Self::Codes => words("Search QR/barcode text, links, or formats", "", "Code history search", "Search saved QR and barcode text, links, or code formats."),
            Self::Videos | Self::Stickers => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Uploads {
    #[default]
    All,
    Uploaded,
    NotUploaded,
    Failed,
}

/// None when it says nothing.
pub(crate) fn filled(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

impl Uploads {
    pub const ALL: [Self; 4] = [Self::All, Self::Uploaded, Self::NotUploaded, Self::Failed];

    pub fn words(self) -> Words {
        match self {
            Self::All => words("All uploads", "Show all upload states", "All uploads", "Show uploaded, not uploaded, and failed history items."),
            Self::Uploaded => words("Uploaded", "Show uploaded history items", "Uploaded history items", "Show items with a successful upload URL."),
            Self::NotUploaded => words("Not uploaded", "Show history items that have not uploaded", "Not uploaded history items", "Show items without an upload URL or upload error."),
            Self::Failed => words("Failed", "Show history items with upload errors", "Failed upload history items", "Show items with an upload error."),
        }
    }

    pub fn has(self, entry: &Entry) -> bool {
        matches!(
            (self, filled(&entry.upload_url), filled(&entry.upload_error)),
            (Self::All, ..) | (Self::Uploaded, Some(_), None) | (Self::NotUploaded, None, None) | (Self::Failed, _, Some(_))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::entry;

    #[test]
    fn an_upload_is_in_one_of_three_states() {
        let mut one = entry("a.png", Kind::Image, 0);
        let states = |entry: &Entry| Uploads::ALL.map(|state| state.has(entry));
        assert_eq!(states(&one), [true, false, true, false]);
        one.upload_url = Some("https://example.com/a".into());
        assert_eq!(states(&one), [true, true, false, false]);
        // The link of an earlier upload is still there.
        one.upload_error = Some("Too large".into());
        assert_eq!(states(&one), [true, false, false, true]);
        one.upload_error = Some("  ".into());
        assert_eq!(states(&one), [true, true, false, false]);
    }

    #[test]
    fn every_kind_has_a_tab() {
        for tab in Tab::ALL {
            assert_eq!(tab.kinds().is_empty(), tab.note_kind().is_some());
        }
    }
}
