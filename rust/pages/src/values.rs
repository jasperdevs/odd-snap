//! The settings file. The names and types are those of the C# app, so both can use the same file. Names that are not
//! known here stay in it.

use oddsnap_core::file_name::Time;
use crate::keys::{find, is_secret, KEYS};
use crate::{base64, clean, Setting};
use serde_json::{json, Map, Value};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const ENTROPY: &[u8] = b"OddSnap.Settings.Secrets.v1";
pub const MAX_IMPORT_BYTES: usize = 2 * 1024 * 1024;
const KEPT_SECRET: &str = "dpapi:v1:";

/// What the system knows when nothing is set yet.
#[derive(Clone, Debug)]
pub struct Usual {
    /// Where captures are saved.
    pub folder: PathBuf,
    pub portable: bool,
}

/// How the system encrypts, see the text about secrets of this crate. `None` when it does not work.
pub trait Secrets {
    fn protect(&self, plain: &[u8]) -> Option<Vec<u8>>;
    fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    NotSettings,
    TooLarge,
    CannotProtect,
}

/// Keep a clone before a change, to go back when saving fails.
#[derive(Clone, Debug)]
pub struct Values {
    all: Map<String, Value>,
    usual: Usual,
    /// The file could not be used. It is copied before something else is written there.
    unused_file: bool,
}

static NULL: Value = Value::Null;

pub fn get<'a>(all: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    match key.split_once('.') {
        Some((object, name)) => all.get(object)?.get(name),
        None => all.get(key),
    }
}

pub fn put(all: &mut Map<String, Value>, key: &str, value: Value) {
    match key.split_once('.') {
        Some((object, name)) => all[object][name] = value,
        None => {
            all.insert(key.to_owned(), value);
        }
    }
}

fn parse(text: &str, usual: &Usual) -> Option<Map<String, Value>> {
    let Ok(Value::Object(all)) = serde_json::from_str(text.trim_start_matches('\u{feff}')) else { return None };
    clean::clean(all, usual)
}

impl Values {
    pub fn new(usual: Usual) -> Self {
        let all = clean::clean(Map::new(), &usual).expect("nothing in it can be wrong");
        Self { all, usual, unused_file: false }
    }

    /// `None` when it is no JSON, or something in it has the wrong type.
    pub fn from_json(text: &str, usual: Usual) -> Option<Self> {
        Some(Self { all: parse(text, &usual)?, usual, unused_file: false })
    }

    /// A file that cannot be used gives the settings of the last good start, or else the usual ones.
    /// It can take three seconds while another program holds the file.
    pub fn open(path: &Path, usual: Usual) -> Self {
        let backup = with_ending(path, ".bak");
        let text = match read(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::new(usual),
            Err(_) => String::new(),
        };
        if let Some(mut values) = Self::from_json(&text, usual.clone()) {
            clean::introduce_new_tools(&mut values.all);
            // Without a copy the settings are still good.
            let _ = write_whole(&backup, text.as_bytes());
            return values;
        }
        let old = fs::read(&backup).ok().and_then(|bytes| Self::from_json(&String::from_utf8_lossy(&bytes), usual.clone()));
        let mut values = old.map_or_else(
            || Self::new(usual),
            |mut values| {
                clean::introduce_new_tools(&mut values.all);
                values
            },
        );
        values.unused_file = true;
        values
    }

    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        if self.unused_file && path.exists() {
            fs::copy(path, with_ending(path, &format!(".unused-{}", name_of(SystemTime::now()))))?;
        }
        self.unused_file = false;
        let text = serde_json::to_vec_pretty(&self.all)?;
        write_whole(path, &text).or_else(|error| match error.kind() {
            // Writing in the file empties it first, and then there may be no room for the new one.
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Err(error),
            // Some programs do not let anyone replace a file, but do let them write in it.
            _ => fs::write(path, &text),
        })
    }

    /// Encrypts keys that an old version wrote as plain text. One that the system cannot encrypt stays as it was.
    pub fn protect_old(&mut self, secrets: &dyn Secrets) {
        for (key, ..) in KEYS.iter().filter(|(key, ..)| is_secret(key)) {
            let old = self.text(key);
            if old.trim().is_empty() || old.starts_with(KEPT_SECRET) {
                continue;
            }
            if let Some(kept) = protect(old, secrets) {
                put(&mut self.all, key, json!(kept));
            }
        }
    }

    pub fn to_json(&self) -> Value {
        Value::Object(self.all.clone())
    }

    /// Null for a name that does not exist. A secret is as it is in the file.
    pub fn get(&self, key: &str) -> &Value {
        get(&self.all, key).unwrap_or(&NULL)
    }

    pub fn is_on(&self, key: &str) -> bool {
        self.get(key) == true
    }

    pub fn int(&self, key: &str) -> i64 {
        self.get(key).as_i64().unwrap_or(0)
    }

    pub fn number(&self, key: &str) -> f64 {
        self.get(key).as_f64().unwrap_or(0.0)
    }

    pub fn text(&self, key: &str) -> &str {
        self.get(key).as_str().unwrap_or("")
    }

    /// False, with nothing changed, for an unknown name, a wrong type or a secret. A number that is too high or low is
    /// repaired.
    pub fn set(&mut self, key: &str, value: Value) -> bool {
        let Some((_, kind, how)) = find(key).filter(|(_, kind, _)| !is_secret(key) && clean::fits(*kind, &value)) else {
            return false;
        };
        put(&mut self.all, key, clean::fix(*kind, *how, &value).unwrap_or(value));
        self.follow(key);
        true
    }

    /// A group, like all choices of the drawing tools. What nobody knows in it is kept: a newer version can have more.
    pub fn set_group(&mut self, group: &str, new: serde_json::Map<String, Value>) -> bool {
        if !KEYS.iter().any(|(name, ..)| name.split_once('.').is_some_and(|(object, _)| object == group)) {
            return false;
        }
        let mut fit = true;
        for (name, value) in new {
            let key = format!("{group}.{name}");
            match find(&key) {
                Some(_) => fit &= self.set(&key, value),
                None => put(&mut self.all, &key, value),
            }
        }
        fit
    }

    /// Settings that go along with another.
    fn follow(&mut self, key: &str) {
        const GPU: i64 = 1;
        if key.starts_with("StickerUploadSettings.Local") && key != "StickerUploadSettings.LocalEngine" {
            let gpu = self.int("StickerUploadSettings.LocalExecutionProvider") == GPU;
            let engine = if gpu { "StickerUploadSettings.LocalGpuEngine" } else { "StickerUploadSettings.LocalCpuEngine" };
            let engine = self.get(engine).clone();
            put(&mut self.all, "StickerUploadSettings.LocalEngine", engine);
        }
        let is_host = matches!(key, "ImageUploadDestination" | "ImageUploadSettings.AiChatUploadDestinationSynced");
        if is_host && self.is_on("ImageUploadSettings.AiChatUploadDestinationSynced") {
            const NONE: i64 = 0;
            const AI_CHAT: i64 = 20;
            const RECOMMENDED: i64 = 21;
            let host = self.int("ImageUploadDestination");
            let host = if matches!(host, NONE | AI_CHAT) { RECOMMENDED } else { host };
            put(&mut self.all, "ImageUploadSettings.AiChatUploadDestination", json!(host));
        }
    }

    /// What a control shows. A shortcut is a list of its modifiers and its key.
    pub fn read(&self, setting: Setting) -> Value {
        match setting {
            Setting::None => Value::Null,
            Setting::Key(key) => self.get(key).clone(),
            Setting::CopyAfterCapture => json!(self.after_capture().0),
            Setting::PreviewAfterCapture => json!(self.after_capture().1),
            Setting::FramesPerSecond => self.get(self.frames_key()).clone(),
            Setting::Shortcut(tool) => json!(self.shortcut(tool)),
        }
    }

    pub fn write(&mut self, setting: Setting, value: Value) -> bool {
        match setting {
            Setting::None => false,
            Setting::Key(key) => self.set(key, value),
            Setting::CopyAfterCapture | Setting::PreviewAfterCapture => {
                let (Some(on), (mut copy, mut preview)) = (value.as_bool(), self.after_capture()) else { return false };
                *(if setting == Setting::CopyAfterCapture { &mut copy } else { &mut preview }) = on;
                let both = match (copy, preview) {
                    (true, false) => 0,
                    (true, true) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                };
                self.set("AfterCapture", json!(both))
            }
            Setting::FramesPerSecond => self.set(self.frames_key(), value),
            Setting::Shortcut(tool) => {
                let number = |n: usize| value.get(n)?.as_u64()?.try_into().ok();
                let (Some(modifiers), Some(key)) = (number(0), number(1)) else { return false };
                self.can_be_shortcut(tool, modifiers, key) && {
                    self.set_shortcut(tool, modifiers, key);
                    true
                }
            }
        }
    }

    fn after_capture(&self) -> (bool, bool) {
        let both = self.int("AfterCapture");
        (matches!(both, 0 | 1), matches!(both, 1 | 2))
    }

    fn frames_key(&self) -> &'static str {
        const GIF: i64 = 0;
        if self.int("RecordingFormat") == GIF {
            "GifFps"
        } else {
            "RecordingFps"
        }
    }

    /// Empty when there is none. `None` when the system cannot decrypt it, like after a move to another computer.
    pub fn secret(&self, key: &str, secrets: &dyn Secrets) -> Option<String> {
        let kept = self.get(key).as_str().filter(|_| is_secret(key)).unwrap_or("");
        match kept.strip_prefix(KEPT_SECRET) {
            Some(kept) => String::from_utf8(secrets.unprotect(&base64::decode(kept)?)?).ok(),
            None => Some(kept.to_owned()),
        }
    }

    /// False, with nothing changed, when the system cannot encrypt it. It is never written as plain text.
    pub fn set_secret(&mut self, key: &str, plain: &str, secrets: &dyn Secrets) -> bool {
        let kept = is_secret(key).then(|| protect(plain, secrets)).flatten();
        if let Some(kept) = &kept {
            put(&mut self.all, key, json!(kept));
        }
        kept.is_some()
    }

    pub fn has_secret(&self, key: &str) -> bool {
        is_secret(key) && !self.text(key).trim().is_empty()
    }

    /// Without secrets, and without names that are not known here: those could be secrets too.
    pub fn export(&self, path: &Path) -> io::Result<()> {
        let mut all = Map::new();
        for (key, ..) in KEYS {
            if let Some((object, _)) = key.split_once('.') {
                all.entry(object).or_insert_with(|| json!({}));
            }
            put(&mut all, key, if is_secret(key) { json!("") } else { self.get(key).clone() });
        }
        oddsnap_core::file_name::write(path, &serde_json::to_vec_pretty(&all)?)
    }

    /// Everything comes from the text, except secrets that are not in it. After an error nothing has changed.
    pub fn import(&mut self, text: &str, secrets: &dyn Secrets) -> Result<(), ImportError> {
        if text.len() > MAX_IMPORT_BYTES {
            return Err(ImportError::TooLarge);
        }
        let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| ImportError::NotSettings)?;
        let known = |name: &String| KEYS.iter().any(|(key, ..)| key.split('.').next() == Some(name));
        if !raw.as_object().is_some_and(|all| all.keys().any(known)) {
            return Err(ImportError::NotSettings);
        }
        let new = Self::from_json(text, self.usual.clone()).ok_or(ImportError::NotSettings)?;
        let mut all = self.all.clone();
        for (key, ..) in KEYS {
            if !is_secret(key) {
                put(&mut all, key, new.get(key).clone());
            } else if new.text(key).starts_with(KEPT_SECRET) {
                // Encrypted on another computer it is of no use here.
                if new.secret(key, secrets).is_some() {
                    put(&mut all, key, new.get(key).clone());
                }
            } else if new.has_secret(key) {
                put(&mut all, key, json!(protect(new.text(key), secrets).ok_or(ImportError::CannotProtect)?));
            }
        }
        self.all = all;
        Ok(())
    }

    /// Everything, also secrets.
    pub fn reset(&mut self) {
        self.all = Self::new(self.usual.clone()).all;
    }

    pub(crate) fn replace(&mut self, object: &str, value: Value) {
        self.all.insert(object.to_owned(), value);
    }

    /// Every known name in it.
    pub(crate) fn reset_object(&mut self, object: &str) {
        let new = Self::new(self.usual.clone());
        for (key, ..) in KEYS.iter().filter(|(key, ..)| key.split_once('.').is_some_and(|(o, _)| o == object)) {
            put(&mut self.all, key, new.get(key).clone());
        }
    }
}

fn protect(plain: &str, secrets: &dyn Secrets) -> Option<String> {
    if plain.trim().is_empty() {
        return Some(String::new());
    }
    Some(format!("{KEPT_SECRET}{}", base64::encode(&secrets.protect(plain.as_bytes())?)))
}

/// Copies the settings of an older version, the first there is, when there are none yet. True when it did.
pub fn copy_older(path: &Path, older: &[PathBuf]) -> io::Result<bool> {
    let Some(from) = older.iter().find(|older| *older != path && older.is_file()).filter(|_| !path.exists()) else { return Ok(false) };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // Half a copy would count as the settings from then on.
    write_whole(path, &fs::read(from)?).map(|()| true)
}

/// For the name of a file: the date and the time in UTC, such as 20260405-143052-627.
fn name_of(time: SystemTime) -> String {
    let since = time.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let t = Time::from_seconds(since.as_secs() as i64, since.subsec_millis() as u16);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}", t.year, t.month, t.day, t.hour, t.minute, t.second, t.millisecond)
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    path.into()
}

/// Backup and antivirus programs can hold the file for a moment.
fn read(path: &Path) -> io::Result<String> {
    for _ in 1..30 {
        match fs::read(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(100)),
            done => return done.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
        }
    }
    fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// After a crash or a power cut the old file is there or the new one, never half of it.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = with_ending(path, ".tmp");
    let result = File::create(&temporary)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| oddsnap_core::patient::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn a_group_is_kept_whole() {
        let mut values = from("{}");
        let Value::Object(new) = json!({ "LineWeight": 2.0, "SavedColors": [-65536, 5], "FavoriteFonts": ["Arial"], "New": 5 }) else { unreachable!() };
        assert!(values.set_group("Annotation", new));
        let all = values.to_json();
        assert_eq!((&all["Annotation"]["LineWeight"], &all["Annotation"]["SavedColors"][1], &all["Annotation"]["New"]), (&json!(2.0), &json!(5), &json!(5)));
        assert!(!values.set_group("Annotation", Map::from_iter([("LineWeight".to_owned(), json!("wide"))])));
        assert!(!values.set_group("Nothing", Map::new()));
    }

    fn usual() -> Usual {
        Usual { folder: std::env::temp_dir().join("Pictures"), portable: false }
    }

    pub fn from(text: &str) -> Values {
        Values::from_json(text, usual()).unwrap()
    }

    /// Not encryption, but it shows that something was done.
    struct Turned;

    impl Secrets for Turned {
        fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
            Some(plain.iter().map(|b| !b).collect())
        }
        fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
            self.protect(kept)
        }
    }

    struct Broken;

    impl Secrets for Broken {
        fn protect(&self, _: &[u8]) -> Option<Vec<u8>> {
            None
        }
        fn unprotect(&self, _: &[u8]) -> Option<Vec<u8>> {
            None
        }
    }

    /// Gone at the end of the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("oddsnap-pages-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> =
                fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn numbers_are_repaired() {
        for (key, given, expected) in [
            ("TrayLeftClickAction", "7", "7"),
            ("TrayLeftClickAction", "99", "0"),
            ("ToastPosition", "99", "0"),
            ("ToastPosition", "-1", "0"),
            ("AfterCapture", "99", "1"),
            ("DefaultCaptureMode", "6", "0"),
            ("DefaultCaptureMode", "22", "22"),
            ("SoundPack", "8", "8"),
            ("SoundPack", "9", "0"),
            ("RecordingFormat", "44", "1"),
            ("JpegQuality", "0", "1"),
            ("JpegQuality", "500", "100"),
            ("GifFps", "0", "15"),
            ("GifFps", "1", "5"),
            ("GifFps", "100", "30"),
            ("GifFps", "20", "20"),
            ("RecordingFps", "0", "60"),
            ("RecordingFps", "2", "5"),
            ("RecordingFps", "240", "60"),
            ("CaptureDelaySeconds", "10", "10"),
            ("CaptureDelaySeconds", "7", "0"),
            ("RecordingCountdownSeconds", "0", "0"),
            ("RecordingCountdownSeconds", "-2", "3"),
            ("CaptureMaxLongEdge", "-5", "0"),
            ("CaptureMaxLongEdge", "5", "128"),
            ("ToastDurationSeconds", "100", "30.0"),
            ("ToastDurationSeconds", "0.1", "0.75"),
            ("ToastDurationSeconds", "2.5", "2.5"),
            ("UiScale", "9", "1.4"),
            ("UiScale", "0.1", "0.8"),
            ("ImageSearchSources", "255", "3"),
            ("ImageUploadDestination", "8", "21"),
            ("InterfaceLanguage", "\"JA\"", "\"ja\""),
            ("InterfaceLanguage", "\"xx\"", "\"auto\""),
            ("OcrDefaultTranslateTo", "\"xx\"", "\"en\""),
            ("OcrDefaultTranslateTo", "\"\"", "\"auto\""),
            ("OcrDefaultTranslateFrom", "\"pt_BR\"", "\"pt\""),
            ("OcrDefaultTranslateFrom", "\"xx\"", "\"auto\""),
            ("FileNameTemplate", "\"  \"", "\"{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}\""),
            (
                "FileNameTemplate",
                "\"oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}\"",
                "\"{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}\"",
            ),
            ("OpenWithApps", r#"{" PNG ":"a.exe",".txt":"b.exe","mkv":"c.exe","gif":" "}"#, r#"{".mkv":"c.exe",".png":"a.exe"}"#),
        ] {
            assert_eq!(from(&format!("{{\"{key}\":{given}}}")).get(key).to_string(), expected, "{key} {given}");
        }
        assert_eq!(from(r#"{"ImageUploadSettings":{"AiChatProvider":2}}"#).int("ImageUploadSettings.AiChatProvider"), 1);
        assert_eq!(from(r#"{"CompressHistory":true}"#).int("CaptureImageFormat"), 1);
        assert_eq!(from(r#"{"CompressHistory":true,"CaptureImageFormat":2}"#).int("CaptureImageFormat"), 2);
    }

    #[test]
    fn wrong_types_make_a_file_unusable() {
        for text in [
            "",
            "nope",
            "[]",
            "null",
            r#"{"UiScale":"1"}"#,
            r#"{"MuteSounds":1}"#,
            r#"{"JpegQuality":1.5}"#,
            r#"{"HotkeyKey":-1}"#,
            r#"{"ToastButtons":[]}"#,
            r#"{"EnabledTools":[1]}"#,
        ] {
            assert!(Values::from_json(text, usual()).is_none(), "{text}");
        }
        assert!(from(r#"{"ToastButtons":null,"SaveDirectory":null}"#).is_on("ToastButtons.ShowClose"));
    }

    #[test]
    fn unsafe_shortcuts_are_cleared() {
        let values = from(
            r#"{"HotkeyModifiers":0,"HotkeyKey":65,"OcrHotkeyModifiers":0,"OcrHotkeyKey":44,"PickerHotkeyModifiers":2,
            "PickerHotkeyKey":65,"RulerHotkeyKey":112,"ToolHotkeys":{"_lastRegion":[0,65],"_copyOnly":[0,145],"arrow":[0,70]}}"#,
        );
        assert_eq!((values.int("HotkeyKey"), values.int("OcrHotkeyKey")), (0, 44));
        assert_eq!((values.int("PickerHotkeyKey"), values.int("RulerHotkeyKey")), (65, 112));
        assert_eq!(values.shortcut("_lastRegion"), (0, 0));
        assert_eq!(values.shortcut("_copyOnly"), (0, 145));
        assert_eq!(values.shortcut("arrow"), (0, 70));
    }

    #[test]
    fn tool_lists_are_repaired() {
        let values = from(
            r#"{"EnabledTools":[" RECT ","rect","upscale","_record","arrow"],"ToolbarToolOrderIds":["OCR","none"],
            "ToolbarPinnedToolIds":[],"ToolHotkeys":{"ARROW":[1,2,3],"none":[1,2],"text":[1],"_recent":[2,65]}}"#,
        );
        assert_eq!(values.get("EnabledTools").to_string(), r#"["rect","arrow"]"#);
        assert_eq!(values.get("ToolbarPinnedToolIds").to_string(), "[]");
        let order = values.get("ToolbarToolOrderIds").as_array().unwrap();
        assert_eq!((order[0].as_str(), order.len()), (Some("ocr"), oddsnap_core::tools::ALL.len()));
        assert_eq!(values.get("ToolHotkeys").to_string(), r#"{"_recent":[2,65],"arrow":[1,2]}"#);
        assert_eq!(from(r#"{"EnabledTools":["arrow"]}"#).get("EnabledTools").to_string(), r#"["rect","arrow"]"#);
        assert!(from(r#"{"EnabledTools":["none"]}"#).get("EnabledTools").is_null());
        assert!(from(r#"{"ToolHotkeys":{"none":[1,2]}}"#).get("ToolHotkeys").is_null());
    }

    #[test]
    fn one_old_sticker_engine_becomes_two() {
        let engines = |text| {
            let values = from(text);
            ["Provider", "LocalEngine", "LocalCpuEngine", "LocalGpuEngine"]
                .map(|k| values.int(&format!("StickerUploadSettings.{k}")))
        };
        assert_eq!(engines(r#"{"StickerUploadSettings":{"Provider":0,"LocalEngine":3}}"#), [3, 3, 1, 3]);
        assert_eq!(engines(r#"{"StickerUploadSettings":{"Provider":1,"LocalEngine":4}}"#), [1, 4, 4, 3]);
        assert_eq!(engines(r#"{"StickerUploadSettings":{"Provider":0,"LocalEngine":4,"LocalCpuEngine":0}}"#), [0, 4, 0, 3]);
    }

    #[test]
    fn the_save_folder_is_a_full_path() {
        assert_eq!(from("{}").text("SaveDirectory"), usual().folder.to_string_lossy());
        assert_eq!(from(r#"{"SaveDirectory":" "}"#).text("SaveDirectory"), usual().folder.to_string_lossy());
        assert!(Path::new(from(r#"{"SaveDirectory":"shots"}"#).text("SaveDirectory")).is_absolute());
        let name = if cfg!(windows) { "SystemRoot" } else { "HOME" };
        let folder = Path::new(&std::env::var(name).unwrap()).join("50% é%");
        let values = from(&json!({ "SaveDirectory": format!("%{name}%/50% é%") }).to_string());
        assert_eq!(Path::new(values.text("SaveDirectory")), folder);
    }

    #[test]
    fn old_plain_keys_are_encrypted() {
        let mut values = from(r#"{"GoogleTranslateApiKey":"abc","ImageUploadSettings":{"ImgBBApiKey":" "}}"#);
        values.protect_old(&Broken);
        assert_eq!(values.text("GoogleTranslateApiKey"), "abc");
        values.protect_old(&Turned);
        assert!(values.text("GoogleTranslateApiKey").starts_with(KEPT_SECRET));
        assert_eq!(values.secret("GoogleTranslateApiKey", &Turned).unwrap(), "abc");
        let before = values.to_json();
        values.protect_old(&Turned);
        assert_eq!(values.to_json(), before);
    }

    #[test]
    fn settings_of_an_older_version_are_copied_once() {
        let folder = Folder::new("older");
        let place = |name: &str| folder.0.join(name).join("settings.json");
        let (new, older) = (place("new"), [place("OddSnap"), place("Yoink")]);
        assert!(!copy_older(&new, &older).unwrap());
        fs::create_dir_all(older[1].parent().unwrap()).unwrap();
        fs::write(&older[1], "1").unwrap();
        assert!(copy_older(&new, &older).unwrap() && !copy_older(&new, &older).unwrap());
        assert_eq!(fs::read_to_string(&new).unwrap(), "1");
        assert!(!copy_older(&older[1], &older).unwrap());
    }

    #[test]
    fn the_time_in_a_name() {
        let name = |seconds, ms| name_of(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_millis(ms));
        assert_eq!(name(951_782_400, 5), "20000229-000000-005");
        assert_eq!(name(1_775_399_452, 627), "20260405-143052-627");
    }

    #[test]
    fn portable_copies_leave_the_system_alone() {
        let values = Values::new(Usual { portable: true, ..usual() });
        assert!(!values.is_on("StartWithWindows") && !values.is_on("CreateStartMenuShortcut"));
        assert!(from("{}").is_on("StartWithWindows"));
        // The old name was on for everyone, so it does not count.
        assert!(!from(r#"{"ShowStartupNotification":true}"#).is_on("ShowReadyNotification"));
    }

    #[test]
    fn setting_checks_and_other_settings_follow() {
        let mut values = from("{}");
        assert!(!values.set("Nothing", json!(1)) && !values.set("MuteSounds", json!(1)));
        assert!(!values.set("GoogleTranslateApiKey", json!("plain")));
        assert!(values.set("SoundVolume", json!(500)));
        assert_eq!(values.int("SoundVolume"), 100);

        values.set("StickerUploadSettings.LocalExecutionProvider", json!(1));
        assert_eq!(values.int("StickerUploadSettings.LocalEngine"), 3);
        let lens = "ImageUploadSettings.AiChatUploadDestination";
        values.set("ImageUploadSettings.AiChatUploadDestinationSynced", json!(true));
        assert_eq!(values.int(lens), 21);
        values.set("ImageUploadDestination", json!(3));
        assert_eq!(values.int(lens), 3);
        values.set("ImageUploadDestination", json!(0));
        assert_eq!(values.int(lens), 21);
    }

    #[test]
    fn two_switches_share_one_setting_and_gif_has_its_own_speed() {
        let mut values = from("{}");
        for (copy, preview, both) in [(true, false, 0), (true, true, 1), (false, true, 2), (false, false, 3)] {
            values.write(Setting::CopyAfterCapture, json!(copy));
            values.write(Setting::PreviewAfterCapture, json!(preview));
            assert_eq!(values.int("AfterCapture"), both);
            assert_eq!(
                (values.read(Setting::CopyAfterCapture), values.read(Setting::PreviewAfterCapture)),
                (json!(copy), json!(preview))
            );
        }
        values.write(Setting::FramesPerSecond, json!(24));
        values.set("RecordingFormat", json!(0));
        values.write(Setting::FramesPerSecond, json!(60));
        assert_eq!((values.int("RecordingFps"), values.int("GifFps")), (24, 30));
        assert!(!values.write(Setting::Shortcut("rect"), json!([0, 65])));
        assert!(values.write(Setting::Shortcut("rect"), json!([2, 65])));
        assert_eq!(values.read(Setting::Shortcut("rect")), json!([2, 65]));
    }

    #[test]
    fn saves_and_opens_with_unknown_names_and_secrets_as_they_were() {
        let folder = Folder::new("save");
        let path = folder.0.join("new/settings.json");
        let mut values = from(
            r#"{"Later":{"a":[1]},"ToastButtons":{"Later":2},"GoogleTranslateApiKey":"dpapi:v1:AAAA",
            "ImageUploadSettings":{"GitHubToken":"plain"}}"#,
        );
        values.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let again = Values::open(&path, usual());
        assert_eq!(again.get("Later").to_string(), r#"{"a":[1]}"#);
        assert_eq!(again.int("ToastButtons.Later"), 2);
        assert_eq!(again.text("GoogleTranslateApiKey"), "dpapi:v1:AAAA");
        assert_eq!(again.text("ImageUploadSettings.GitHubToken"), "plain");
        assert!(again.is_on("CutOutToolIntroduced"));
        assert_eq!(fs::read_to_string(with_ending(&path, ".bak")).unwrap(), text);
        assert!(!with_ending(&path, ".tmp").exists());
    }

    #[test]
    fn a_broken_file_is_kept_and_the_last_good_one_used() {
        let folder = Folder::new("broken");
        let path = folder.0.join("settings.json");
        assert_eq!(Values::open(&path, usual()).int("JpegQuality"), 85);
        assert!(folder.names().is_empty());

        fs::write(&path, "\u{feff}{\"JpegQuality\":42}").unwrap();
        assert_eq!(Values::open(&path, usual()).int("JpegQuality"), 42);
        fs::write(&path, "{\"JpegQ").unwrap();
        let mut values = Values::open(&path, usual());
        assert_eq!(values.int("JpegQuality"), 42);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"JpegQ");
        values.save(&path).unwrap();
        values.save(&path).unwrap();
        let names = folder.names();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names[2].starts_with("settings.json.unused-"));
        assert_eq!(fs::read_to_string(folder.0.join(&names[2])).unwrap(), "{\"JpegQ");

        fs::write(&path, "broken").unwrap();
        fs::write(with_ending(&path, ".bak"), "broken").unwrap();
        assert_eq!(Values::open(&path, usual()).int("JpegQuality"), 85);
        assert!(Values::new(usual()).save(&path.join("in a file")).is_err());
    }

    #[test]
    fn new_tools_are_turned_on_once() {
        let mut all = from(r#"{"EnabledTools":["rect"],"SpotlightToolIntroduced":true}"#).all;
        clean::introduce_new_tools(&mut all);
        assert_eq!(all["EnabledTools"].to_string(), r#"["rect","cutout","blackout"]"#);
        all["EnabledTools"] = json!(["rect"]);
        clean::introduce_new_tools(&mut all);
        assert_eq!(all["EnabledTools"].to_string(), r#"["rect"]"#);
        let mut usual = from("{}").all;
        clean::introduce_new_tools(&mut usual);
        assert!(usual["EnabledTools"].is_null());
    }

    #[test]
    fn secrets_are_never_written_as_plain_text() {
        let mut values = from(r#"{"GoogleTranslateApiKey":"old"}"#);
        let key = "ImageUploadSettings.S3AccessKey";
        assert_eq!(values.secret("GoogleTranslateApiKey", &Turned).unwrap(), "old");
        assert!(values.set_secret(key, "test-é", &Turned));
        assert!(values.text(key).starts_with("dpapi:v1:") && values.has_secret(key));
        assert_eq!(values.secret(key, &Turned).unwrap(), "test-é");
        assert_eq!(values.secret(key, &Broken), None);
        assert!(!values.set_secret(key, "new", &Broken));
        assert_eq!(values.secret(key, &Turned).unwrap(), "test-é");
        assert!(values.set_secret(key, " ", &Broken) && !values.has_secret(key));
        assert!(!values.set_secret("SaveDirectory", "x", &Turned));
    }

    #[test]
    fn exports_without_secrets_and_imports_without_losing_them() {
        let folder = Folder::new("export");
        let path = folder.0.join("export.json");
        let mut source = from(
            r#"{"UiScale":1.25,"EnabledTools":["rect","arrow"],"GoogleTranslateApiKey":"test-export","Later":"test-export"}"#,
        );
        source.set_shortcut("_toolbar", 3, 0x54);
        source.set_secret("ImageUploadSettings.CustomHeaders", "test-export", &Turned);
        source.export(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("test-export") && !text.contains(KEPT_SECRET));
        assert_eq!(folder.names(), ["export.json"]);

        let mut current = from(r#"{"Later":5,"GoogleTranslateApiKey":"mine"}"#);
        current.import(&text, &Turned).unwrap();
        assert_eq!((current.number("UiScale"), current.shortcut("_toolbar")), (1.25, (3, 0x54)));
        assert_eq!((current.int("Later"), current.text("GoogleTranslateApiKey")), (5, "mine"));
        assert_eq!(current.get("EnabledTools").to_string(), r#"["rect","arrow"]"#);

        current.import(r#"{"GoogleTranslateApiKey":"new"}"#, &Turned).unwrap();
        assert_eq!(current.secret("GoogleTranslateApiKey", &Turned).unwrap(), "new");
        assert!(current.text("GoogleTranslateApiKey").starts_with(KEPT_SECRET));
        current.import(r#"{"GoogleTranslateApiKey":"dpapi:v1:AAAA"}"#, &Broken).unwrap();
        assert_eq!(current.secret("GoogleTranslateApiKey", &Turned).unwrap(), "new");
        assert_eq!(current.import(r#"{"UiScale":1.1,"GoogleTranslateApiKey":"x"}"#, &Broken), Err(ImportError::CannotProtect));
        for text in ["{}", "[]", "null", "not json", r#"{"unrelated":true}"#, r#"{"UiScale":"invalid"}"#] {
            assert_eq!(current.import(text, &Turned), Err(ImportError::NotSettings), "{text}");
        }
        assert_eq!(current.import(&" ".repeat(MAX_IMPORT_BYTES + 1), &Turned), Err(ImportError::TooLarge));
        assert_eq!(current.number("UiScale"), 1.0);
        current.reset();
        assert_eq!(current.all, from("{}").all);
    }
}
