//! The settings file of the C# app. It is only read, so nothing in it can get lost.

use crate::bar::Side;
use crate::capture::CenterShape;
use crate::file_name;
use crate::geometry::Rect;
use crate::image::Format;
use crate::preview::Position;
use crate::preview_buttons::Buttons;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub copy: bool,
    /// The capture screen covers all monitors, not only the one with the pointer.
    pub all_monitors: bool,
    pub detect_windows: bool,
    pub show_pointer: bool,
    /// Leaves HDR and the graphics card alone, for PCs where that goes wrong.
    pub compatible: bool,
    pub magnifier: bool,
    pub guides: bool,
    /// An area can be changed before it is taken.
    pub adjust: bool,
    pub center_shape: CenterShape,
    /// Where the bar is.
    pub side: Side,
    pub language: String,
    pub ocr_language: String,
    pub ocr_copies: bool,
    /// Seconds.
    pub delay: u32,
    /// The tool a capture starts with.
    pub first_tool: &'static str,
    /// In pixels of all screens.
    pub last_region: Option<Rect>,
    pub preview: bool,
    pub save: bool,
    pub ask_name: bool,
    pub history: bool,
    pub file_name: String,
    pub folder: PathBuf,
    pub monthly_folders: bool,
    pub format: Format,
    pub jpeg_quality: u8,
    pub ui_scale: f32,
    pub preview_position: Position,
    pub preview_seconds: f64,
    /// Seconds to fade out in. Without it a preview slides away.
    pub preview_fade: Option<f64>,
    pub pin_previews: bool,
    pub close_after_copy: bool,
    pub show_in_folder: bool,
    pub animations: bool,
    pub buttons: Buttons,
    pub tool_order: Option<Vec<String>>,
    pub enabled_tools: Option<Vec<String>>,
    pub pinned_tools: Option<Vec<String>>,
}

impl Settings {
    /// `folder` is where captures go when none was chosen.
    pub fn read(path: &Path, folder: &Path) -> Self {
        // The app keeps the last file that was good, for when a PC stops in the middle of writing.
        let mut backup = path.as_os_str().to_owned();
        backup.push(".bak");
        let read = |path: &Path| serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok().filter(Value::is_object);
        Self::from(&read(path).or_else(|| read(Path::new(&backup))).unwrap_or(Value::Null), folder)
    }

    pub fn from(all: &Value, folder: &Path) -> Self {
        let on = |name: &str, usual: bool| all[name].as_bool().unwrap_or(usual);
        let number = |name: &str, usual: u64| all[name].as_u64().unwrap_or(usual);
        let text = |name: &str| all[name].as_str().filter(|t| !t.trim().is_empty());
        let list = |name: &str| {
            let list = all[name].as_array()?;
            Some(list.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect::<Vec<_>>())
        };
        let mut enabled_tools = list("EnabledTools").filter(|list| !list.is_empty());
        if let Some(enabled) = &mut enabled_tools {
            // Added in an update, after this list was made: each is turned on once.
            for (tool, seen) in [("cutout", "CutOutToolIntroduced"), ("blackout", "BlackoutToolIntroduced"), ("spotlight", "SpotlightToolIntroduced")] {
                if !on(seen, false) {
                    enabled.push(tool.to_owned());
                }
            }
        }
        Self {
            copy: matches!(number("AfterCapture", 1), 0 | 1),
            all_monitors: on("OverlayCaptureAllMonitors", true),
            detect_windows: number("WindowDetection", 1) != 0,
            show_pointer: on("ShowCursor", false),
            compatible: on("HdrCaptureCompatibleMode", false),
            magnifier: on("ShowCaptureMagnifier", true),
            guides: on("ShowCrosshairGuides", false),
            adjust: on("AdjustScreenshotArea", false),
            center_shape: CenterShape::from(number("CenterSelectionAspectRatio", 0)),
            side: Side::from(number("CaptureDockSide", 0)),
            language: text("InterfaceLanguage").unwrap_or("auto").to_owned(),
            ocr_language: text("OcrLanguageTag").unwrap_or("auto").to_owned(),
            ocr_copies: on("OcrAutoCopyToClipboard", false),
            delay: number("CaptureDelaySeconds", 0).min(60) as u32,
            first_tool: match number("DefaultCaptureMode", 0) {
                1 => "free",
                22 => "center",
                _ => "rect",
            },
            last_region: {
                let part = |name: &str| all[format!("LastCaptureRegion{name}")].as_i64().map_or(0, |n| n as i32);
                Some(Rect::new(part("X"), part("Y"), part("Width"), part("Height"))).filter(|r| r.w > 1 && r.h > 1)
            },
            preview: matches!(number("AfterCapture", 1), 1 | 2),
            save: on("SaveToFile", true),
            ask_name: on("AskForFileNameOnSave", false),
            history: on("SaveHistory", true),
            file_name: text("FileNameTemplate").unwrap_or(file_name::DEFAULT).to_owned(),
            folder: text("SaveDirectory").map_or_else(|| folder.to_owned(), PathBuf::from),
            monthly_folders: on("SaveInMonthlyFolders", true),
            format: match number("CaptureImageFormat", 0) {
                0 if on("CompressHistory", false) => Format::Jpeg,
                1 => Format::Jpeg,
                2 => Format::Bmp,
                3 => Format::Webp,
                _ => Format::Png,
            },
            jpeg_quality: number("JpegQuality", 85).clamp(1, 100) as u8,
            ui_scale: all["UiScale"].as_f64().unwrap_or(1.0).clamp(0.8, 1.4) as f32,
            preview_position: match number("ToastPosition", 0) {
                1 => Position::Left,
                2 => Position::TopLeft,
                3 => Position::TopRight,
                _ => Position::Right,
            },
            preview_seconds: all["ToastDurationSeconds"].as_f64().unwrap_or(4.0).clamp(0.75, 30.0),
            preview_fade: on("ToastFadeOutEnabled", false).then(|| all["ToastFadeOutSeconds"].as_f64().unwrap_or(1.0).clamp(0.25, 10.0)),
            pin_previews: on("AutoPinPreviews", false),
            close_after_copy: on("ClosePreviewAfterCopy", false),
            show_in_folder: on("RevealAfterCapture", false),
            animations: !on("DisableAnimations", false),
            buttons: Buttons::from(&all["ToastButtons"]),
            tool_order: list("ToolbarToolOrderIds"),
            enabled_tools,
            pinned_tools: list("ToolbarPinnedToolIds"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(json: &str) -> Settings {
        Settings::from(&serde_json::from_str(json).unwrap(), Path::new("usual"))
    }

    #[test]
    fn reads_what_the_app_wrote_and_survives_what_is_wrong() {
        let usual = from("{}");
        assert!(usual.copy && usual.save && usual.monthly_folders);
        assert_eq!((usual.format, usual.folder.as_path()), (Format::Png, Path::new("usual")));
        assert_eq!(from(r#"{"AfterCapture":"x","SaveToFile":3,"SaveDirectory":null,"JpegQuality":-4,"EnabledTools":7}"#), usual);
        let changed = from(
            r#"{"AfterCapture":2,"SaveToFile":false,"SaveDirectory":"D:\\Shots","CaptureImageFormat":1,"JpegQuality":500,
            "EnabledTools":["rect"],"CutOutToolIntroduced":true,"SpotlightToolIntroduced":true}"#,
        );
        assert!(!changed.copy && !changed.save);
        assert_eq!((changed.format, changed.jpeg_quality), (Format::Jpeg, 100));
        assert_eq!(changed.enabled_tools.unwrap(), ["rect", "blackout"]);
    }

    #[test]
    fn uses_the_backup_when_the_file_is_broken() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-settings-{}", std::process::id()));
        let path = folder.join("settings.json");
        file_name::write(&path, b"{ half").unwrap();
        file_name::write(&folder.join("settings.json.bak"), br#"{"SaveToFile":false}"#).unwrap();
        assert!(!Settings::read(&path, Path::new("usual")).save);
        assert!(Settings::read(&folder.join("none.json"), Path::new("usual")).save);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
