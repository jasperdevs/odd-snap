//! What the settings file says about recordings.

use crate::camera::{CameraOptions, CameraSize, Corner};
use crate::overlay::Keys;
use crate::speech::Model;
use crate::Format;
use oddsnap_core::file_name::{self, Time};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct RecordingSettings {
    pub format: Format,
    /// 0 for the original size.
    pub max_height: i32,
    pub video_fps: i32,
    pub gif_fps: i32,
    pub microphone: bool,
    pub desktop_audio: bool,
    /// The usual one when there is none.
    pub microphone_id: Option<String>,
    pub desktop_audio_id: Option<String>,
    pub pointer: bool,
    pub adjust_area: bool,
    pub countdown: i32,
    /// Seconds to cut off the start and end.
    pub trim: (f64, f64),
    pub open_editor: bool,
    pub max_bytes: Option<u64>,
    pub captions: bool,
    pub caption_model: Model,
    pub clicks: bool,
    pub keys: Option<Keys>,
    pub camera: Option<CameraOptions>,
    pub camera_id: Option<String>,
}

impl RecordingSettings {
    /// `all` is the whole file. Whatever is missing or wrong is as usual.
    pub fn from(all: &Value) -> Self {
        let on = |name: &str, usual: bool| all[name].as_bool().unwrap_or(usual);
        let number = |name: &str, usual: i64| all[name].as_i64().unwrap_or(usual);
        let text = |name: &str| all[name].as_str().filter(|text| !text.trim().is_empty()).map(str::to_owned);
        let fps = |name: &str, usual: i64, most: i64| match number(name, usual) {
            ..=0 => usual as i32,
            fps => fps.clamp(5, most) as i32,
        };
        let seconds = |name: &str| all[name].as_f64().unwrap_or(1.0).max(0.0);
        let choice = |name: &str, usual: i64| usize::try_from(number(name, usual)).unwrap_or(usize::MAX);
        Self {
            format: Format::ALL.get(choice("RecordingFormat", 1)).copied().unwrap_or(Format::Mp4),
            max_height: [0, 1080, 720, 480].get(choice("RecordingQuality", 0)).copied().unwrap_or(0),
            video_fps: fps("RecordingFps", 60, 60),
            gif_fps: fps("GifFps", 15, 30),
            microphone: on("RecordMicrophone", false),
            desktop_audio: on("RecordDesktopAudio", true),
            microphone_id: text("MicrophoneDeviceId"),
            desktop_audio_id: text("DesktopAudioDeviceId"),
            pointer: on("ShowCursor", false),
            adjust_area: on("AdjustRecordingArea", true),
            countdown: match number("RecordingCountdownSeconds", 3) {
                seconds @ (0 | 5 | 10) => seconds as i32,
                _ => 3,
            },
            trim: if on("TrimRecordings", false) { (seconds("TrimRecordingStartSeconds"), seconds("TrimRecordingEndSeconds")) } else { (0.0, 0.0) },
            open_editor: on("OpenEditorAfterRecording", true),
            max_bytes: match number("MaxRecordingMegabytes", 0).clamp(0, 10_000) as u64 {
                0 => None,
                megabytes => Some(megabytes * 1_000_000),
            },
            captions: on("CaptionRecordings", false),
            caption_model: if number("CaptionModel", 0) == 1 { Model::Accurate } else { Model::Fast },
            clicks: on("ShowClicksInRecordings", false),
            keys: on("ShowKeysInRecordings", false).then(|| if number("RecordingKeys", 0) == 1 { Keys::All } else { Keys::Shortcuts }),
            camera: on("RecordWebcam", false).then(|| CameraOptions {
                corner: match number("WebcamPosition", 0) {
                    1 => Corner::BottomLeft,
                    2 => Corner::TopRight,
                    3 => Corner::TopLeft,
                    _ => Corner::BottomRight,
                },
                size: match number("WebcamSize", 1) {
                    0 => CameraSize::Small,
                    2 => CameraSize::Large,
                    _ => CameraSize::Medium,
                },
                mirror: true,
            }),
            camera_id: text("WebcamDeviceId"),
        }
    }

    pub fn fps(&self, format: Format) -> i32 {
        if format == Format::Gif { self.gif_fps } else { self.video_fps }
    }
}

/// Where a new recording goes: videos have a folder of their own. `name` comes from the template for file names.
pub fn new_path(root: &Path, monthly: bool, time: Time, name: &str, format: Format) -> PathBuf {
    let root = if format == Format::Gif { root.to_owned() } else { root.join("Videos") };
    file_name::available(&file_name::folder(&root, monthly, time), name, format.ending())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(json: &str) -> RecordingSettings {
        RecordingSettings::from(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn reads_what_the_app_wrote_and_survives_what_is_wrong() {
        let usual = from("{}");
        assert_eq!((usual.format, usual.fps(Format::Mkv), usual.fps(Format::Gif), usual.countdown), (Format::Mp4, 60, 15, 3));
        assert!(usual.desktop_audio && !usual.microphone && usual.adjust_area && usual.open_editor && usual.max_bytes.is_none());
        assert_eq!(from(r#"{"RecordingFormat":9,"RecordingQuality":-1,"RecordingFps":0,"GifFps":"x","RecordingCountdownSeconds":4,"MaxRecordingMegabytes":-3}"#), usual);
        let changed = from(
            r#"{"RecordingFormat":2,"RecordingQuality":2,"RecordingFps":500,"GifFps":1,"TrimRecordings":true,"TrimRecordingEndSeconds":2.5,
            "MaxRecordingMegabytes":10,"ShowKeysInRecordings":true,"RecordingKeys":1,"RecordWebcam":true,"WebcamPosition":3,"WebcamSize":0,"CaptionModel":1}"#,
        );
        assert_eq!((changed.format, changed.max_height, changed.video_fps, changed.gif_fps), (Format::WebM, 720, 60, 5));
        assert_eq!((changed.trim, changed.max_bytes, changed.keys), ((1.0, 2.5), Some(10_000_000), Some(Keys::All)));
        assert_eq!(changed.camera, Some(CameraOptions { corner: Corner::TopLeft, size: CameraSize::Small, mirror: true }));
    }
}
