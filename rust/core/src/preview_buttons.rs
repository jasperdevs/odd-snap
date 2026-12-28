//! The buttons on a preview: which there are, and where. As in `ToastButtonLayout.cs`.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Close,
    Pin,
    Save,
    Copy,
    Office,
    Ai,
    Delete,
    Share,
    Edit,
    Float,
    Upload,
    Folder,
    CopyText,
    Print,
    Smaller,
    CopyPath,
    Pdf,
}

/// The number is what the settings file has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    TopLeft,
    TopInnerLeft,
    TopInnerRight,
    TopRight,
    BottomLeft,
    BottomInnerLeft,
    BottomInnerRight,
    BottomRight,
    TopCenter,
    BottomCenter,
}

use Slot::*;

const SLOTS: [Slot; 10] = [
    TopLeft, TopInnerLeft, TopInnerRight, TopRight, BottomLeft, BottomInnerLeft, BottomInnerRight, BottomRight, TopCenter,
    BottomCenter,
];

/// With their names in the settings file, and where they are for those who changed nothing.
const USUAL: [(Button, &str, bool, Slot); 10] = [
    (Button::Close, "Close", true, TopRight),
    (Button::Pin, "Pin", true, TopLeft),
    (Button::Save, "Save", true, BottomRight),
    (Button::Copy, "Copy", false, BottomInnerLeft),
    (Button::Office, "Office", false, TopInnerLeft),
    (Button::Ai, "AiRedirect", true, BottomLeft),
    (Button::Delete, "Delete", false, TopInnerRight),
    (Button::Share, "Share", true, BottomInnerRight),
    (Button::Edit, "Edit", false, BottomCenter),
    (Button::Float, "Float", true, TopCenter),
];

/// These only have a place while they are shown.
const EXTRA: [(Button, &str); 7] = [
    (Button::Upload, "Upload"),
    (Button::Folder, "Folder"),
    (Button::CopyText, "CopyText"),
    (Button::Print, "Print"),
    (Button::Smaller, "Smaller"),
    (Button::CopyPath, "CopyPath"),
    (Button::Pdf, "Pdf"),
];

impl Button {
    pub fn icon(self) -> &'static str {
        match self {
            Button::Close => "close",
            Button::Pin => "keepOpen",
            Button::Save => "save",
            Button::Copy => "copy",
            Button::Office => "export",
            Button::Ai => "ai_redirect",
            Button::Delete => "trash",
            Button::Share => "share",
            Button::Edit => "edit",
            Button::Float => "pin",
            Button::Upload => "uploadButton",
            Button::Folder => "folderButton",
            Button::CopyText => "ocr",
            Button::Print => "print",
            Button::Smaller => "smaller",
            Button::CopyPath => "copyPath",
            Button::Pdf => "pdf",
        }
    }

    /// Its name and its tip, in English.
    pub fn says(self, is_pinned: bool, is_recording: bool) -> (&'static str, &'static str) {
        match self {
            Button::Close => ("Close preview", "Close this preview."),
            Button::Pin if is_pinned => ("Let it close", "Let this preview close by itself again."),
            Button::Pin => ("Keep open", "Keep this preview in its corner until you close it."),
            Button::Save => ("Save preview", "Save this preview image."),
            Button::Copy => ("Copy image", "Copy this preview image to the clipboard."),
            Button::Office => ("Open with or send to Office", "Open this preview with another app or send it to Office."),
            Button::Ai => ("Open in AI", "Open this preview in the configured AI destination."),
            Button::Delete => ("Delete file", "Delete the saved file for this preview."),
            Button::Share => ("Share", "Share this capture with a person or another app."),
            Button::Edit if is_recording => ("Edit", "Cut this recording, change its speed, or add captions."),
            Button::Edit => ("Edit", "Draw on this capture or crop it."),
            Button::Float => ("Pin on top", "Float this capture above other windows. Drag to move it, scroll to resize it."),
            Button::Upload => ("Upload", "Upload this capture and copy its link."),
            Button::Folder => ("Show in folder", "Show this file in File Explorer."),
            Button::CopyText => ("Copy text", "Copy the text in this capture."),
            Button::Print => ("Print", "Print this capture."),
            Button::Smaller => ("Make smaller", "Save a copy that fits into the size you choose."),
            Button::CopyPath => ("Copy file path", "Copy where this file is saved."),
            Button::Pdf => ("Save as PDF", "Save a PDF of this capture next to it."),
        }
    }

    /// Not for a recording.
    pub fn needs_picture(self) -> bool {
        matches!(self, Button::CopyText | Button::Print | Button::Pdf | Button::Float)
    }

    pub fn needs_file(self) -> bool {
        matches!(self, Button::Ai | Button::Delete | Button::Upload | Button::Folder | Button::Smaller | Button::CopyPath)
    }
}

/// Those that are shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buttons(pub Vec<(Button, Slot)>);

impl Buttons {
    pub fn from(settings: &Value) -> Self {
        let slot = |value: &Value| value.as_u64().and_then(|n| SLOTS.get(n as usize)).copied();
        let mut shown: Vec<(Button, Slot)> = USUAL
            .iter()
            .filter(|(_, name, usual, _)| settings[format!("Show{name}")].as_bool().unwrap_or(*usual))
            .map(|(button, name, _, usual)| (*button, slot(&settings[format!("{name}Slot")]).unwrap_or(*usual)))
            .collect();
        for (name, place) in settings["Extra"].as_object().into_iter().flatten() {
            let button = EXTRA.iter().find(|(_, extra)| extra == name).map(|(button, _)| *button);
            if let (Some(button), Some(place)) = (button, slot(place)) {
                // A damaged file can put it where something else already is.
                if shown.iter().all(|(_, taken)| *taken != place) {
                    shown.push((button, place));
                }
            }
        }
        Self(shown)
    }

    /// How wide a preview has to be so they do not overlap.
    pub fn row_width(&self) -> i32 {
        let used = |slot: Slot| self.0.iter().any(|(_, place)| *place == slot);
        let side = |outer, inner| if used(inner) { 80 } else if used(outer) { 40 } else { 0 };
        let row = |left: i32, right: i32, center| if center { left.max(right) * 2 + 48 } else { left + right + 8 };
        row(side(TopLeft, TopInnerLeft), side(TopRight, TopInnerRight), used(TopCenter))
            .max(row(side(BottomLeft, BottomInnerLeft), side(BottomRight, BottomInnerRight), used(BottomCenter)))
    }
}

impl Slot {
    /// The left top corner of a button of 32 in a preview of this size.
    pub fn place(self, width: i32, height: i32) -> (i32, i32) {
        let (inset, inner, size) = (8, 48, 32);
        let x = match self {
            TopLeft | BottomLeft => inset,
            TopInnerLeft | BottomInnerLeft => inner,
            TopRight | BottomRight => width - inset - size,
            TopInnerRight | BottomInnerRight => width - inner - size,
            TopCenter | BottomCenter => (width - size) / 2,
        };
        let is_top = matches!(self, TopLeft | TopInnerLeft | TopCenter | TopInnerRight | TopRight);
        (x, if is_top { inset } else { height - inset - size })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn row_is_as_wide_as_in_csharp() {
        assert_eq!(Buttons::from(&json!({"ShowShare": false, "ShowFloat": false})).row_width(), 88);
        let all = USUAL.iter().map(|(b, _, _, s)| (*b, *s)).collect();
        assert_eq!(Buttons(all).row_width(), 208);
    }

    #[test]
    fn extra_buttons_never_cover_others() {
        let buttons = Buttons::from(&json!({"ShowShare": false, "Extra": {"Folder": 6, "Pdf": 3, "Print": 77, "Nonsense": 5}}));
        assert!(buttons.0.contains(&(Button::Folder, BottomInnerRight)));
        assert!(!buttons.0.iter().any(|(b, _)| matches!(b, Button::Pdf | Button::Print)));
        assert_eq!(Buttons::from(&Value::Null).0.len(), 6);
        for button in USUAL.iter().map(|b| b.0).chain(EXTRA.map(|b| b.0)) {
            assert!(crate::icons::outline(button.icon(), true).is_some(), "{button:?}");
        }
    }
}
