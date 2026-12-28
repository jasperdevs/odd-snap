use crate::moment::Moment;
use crate::paths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Image,
    Gif,
    Sticker,
    Video,
    /// Of a later version, so it is written back as it was.
    Other(i32),
}

impl Kind {
    pub(crate) fn from_number(number: i32) -> Self {
        [Self::Image, Self::Gif, Self::Sticker, Self::Video].into_iter().find(|k| k.number() == number).unwrap_or(Self::Other(number))
    }

    pub(crate) fn number(self) -> i32 {
        match self {
            Self::Image => 0,
            Self::Gif => 1,
            Self::Sticker => 2,
            Self::Video => 3,
            Self::Other(number) => number,
        }
    }
}

/// A capture. The path is what tells it from others.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub file_name: String,
    pub path: String,
    pub captured_at: Moment,
    pub width: i32,
    pub height: i32,
    pub size: i64,
    pub kind: Kind,
    pub upload_url: Option<String>,
    pub upload_provider: Option<String>,
    pub upload_error: Option<String>,
}

/// What is kept without a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    /// Text that was read from the screen.
    Text,
    Color,
    /// QR codes and barcodes.
    Code,
}

impl NoteKind {
    pub(crate) const ALL: [Self; 3] = [Self::Text, Self::Color, Self::Code];

    pub(crate) fn table(self) -> (&'static str, &'static str) {
        match self {
            Self::Text => ("ocr_entries", "text"),
            Self::Color => ("color_entries", "hex"),
            Self::Code => ("code_entries", "text"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// For a color, its hex value.
    pub text: String,
    /// The kind of code, such as `QR_CODE`. Empty for the others.
    pub format: String,
    pub captured_at: Moment,
    /// Its row, so what else is in there stays. Nothing for one that was not loaded.
    pub(crate) id: Option<i64>,
}

impl Note {
    pub fn new(text: &str, format: &str, captured_at: Moment) -> Self {
        Self { text: text.into(), format: format.into(), captured_at, id: None }
    }
}

pub(crate) fn is_supported(path: &str) -> bool {
    matches!(paths::ending(path).as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "mp4" | "webm" | "mkv")
}

/// By folder and ending. `otherwise` is for what is neither a sticker, a GIF nor a video.
pub fn kind_for_path(path: &str, otherwise: Kind, stickers: &str) -> Kind {
    if !stickers.trim().is_empty() && paths::is_within(path, stickers) {
        return Kind::Sticker;
    }
    match paths::ending(path).as_str() {
        "gif" => Kind::Gif,
        "mp4" | "webm" | "mkv" => Kind::Video,
        _ => otherwise,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_files_and_kinds() {
        for ending in ["png", "PNG", "jpg", "jpeg", "bmp", "gif", "webp", "mp4", "webm", "mkv"] {
            assert!(is_supported(&format!("x/a.{ending}")), "{ending}");
        }
        for name in ["a.txt", "a.svg", "noextension"] {
            assert!(!is_supported(name), "{name}");
        }
        for (path, kind) in [("a.gif", Kind::Gif), ("a.GIF", Kind::Gif), ("a.mp4", Kind::Video), ("a.webm", Kind::Video), ("a.mkv", Kind::Video), ("a.png", Kind::Image)] {
            assert_eq!(kind_for_path(path, Kind::Image, ""), kind, "{path}");
        }
        assert_eq!(kind_for_path("a.png", Kind::Sticker, "   "), Kind::Sticker);
        // Even a GIF, when it is with the stickers.
        assert_eq!(kind_for_path("stickers/a.gif", Kind::Image, "stickers"), Kind::Sticker);
        assert_eq!(kind_for_path("stickers-old/a.gif", Kind::Image, "stickers"), Kind::Gif);
        assert_eq!(Kind::from_number(9).number(), 9);
    }
}
