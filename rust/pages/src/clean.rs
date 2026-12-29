//! Repairs what is wrong in a settings file, and brings old files up to date. The same as `DeserializeSettings` in C#.

use crate::keys::{find, Fix, Type, KEYS};
use crate::values::{get, put, Usual};
use crate::{buttons, content, shortcuts, tools};
use oddsnap_core::file_name;
use oddsnap_core::tools::Kind;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

const OLD_FILE_NAME: &str = "oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}";
const OPENS_WITH: [&str; 8] = [".png", ".jpg", ".jpeg", ".bmp", ".gif", ".mp4", ".webm", ".mkv"];

pub fn usual(key: &str, kind: Type, usual: &Usual) -> Value {
    match (key, kind) {
        ("SaveDirectory", _) => json!(usual.folder.to_string_lossy()),
        // A portable copy leaves the system alone until someone asks for it.
        ("StartWithWindows" | "CreateStartMenuShortcut", _) => json!(!usual.portable),
        (_, Type::Bool(on)) => json!(on),
        (_, Type::Int(n) | Type::UInt(n)) => json!(n),
        (_, Type::Number(n)) => json!(n),
        (_, Type::Text(text)) => json!(text),
        (_, Type::Secret) => json!(""),
        (_, Type::Texts) => json!([]),
        (_, Type::Ints(list)) => json!(list),
        (_, Type::TextMap | Type::IntMap) => json!({}),
        _ => Value::Null,
    }
}

pub fn fits(kind: Type, value: &Value) -> bool {
    let int = |v: &Value| v.as_i64().is_some_and(|n| i32::try_from(n).is_ok());
    let uint = |v: &Value| v.as_u64().is_some_and(|n| u32::try_from(n).is_ok());
    let text = |v: &Value| v.is_string() || v.is_null();
    match kind {
        Type::Bool(_) => value.is_boolean(),
        Type::Int(_) => int(value),
        Type::UInt(_) => uint(value),
        Type::Number(_) => value.is_number(),
        Type::Text(_) | Type::Secret | Type::NoText | Type::NoSecret => text(value),
        _ if value.is_null() => true,
        Type::NoBool => value.is_boolean(),
        Type::NoInt => int(value),
        Type::NoNumber => value.is_number(),
        Type::NoTexts | Type::Texts => value.as_array().is_some_and(|list| list.iter().all(text)),
        Type::Ints(_) => value.as_array().is_some_and(|list| list.iter().all(int)),
        Type::TextMap => value.as_object().is_some_and(|map| map.values().all(text)),
        Type::IntMap => value.as_object().is_some_and(|map| map.values().all(int)),
        Type::NoShortcuts => value
            .as_object()
            .is_some_and(|map| map.values().all(|v| v.is_null() || v.as_array().is_some_and(|list| list.iter().all(uint)))),
    }
}

/// `None` when nothing has to change.
pub fn fix(kind: Type, fix: Fix, value: &Value) -> Option<Value> {
    let fixed = match (kind, fix) {
        (Type::Number(_), Fix::Between(min, max)) => json!(value.as_f64()?.clamp(min, max)),
        (Type::Int(usual), _) => {
            let n = value.as_i64()?;
            json!(match fix {
                Fix::Between(min, max) => n.clamp(min as i64, max as i64),
                Fix::Under(end) if !(0..end).contains(&n) => usual,
                Fix::OneOf(list) if !list.contains(&n) => usual,
                Fix::Frames(..) if n <= 0 => usual,
                Fix::Frames(min, max) => n.clamp(min, max),
                Fix::Edge if n <= 0 => 0,
                Fix::Edge => n.clamp(128, 16_384),
                _ => n,
            })
        }
        _ => return None,
    };
    (fixed != *value).then_some(fixed)
}

/// Every known name gets a good value, and the others stay as they are. `None` when the file cannot be used.
pub fn clean(mut all: Map<String, Value>, start: &Usual) -> Option<Map<String, Value>> {
    let sticker = all.get("StickerUploadSettings").cloned().unwrap_or_default();
    for (key, kind, how) in KEYS {
        if let Some((object, _)) = key.split_once('.') {
            let object = all.entry(object).or_insert_with(|| json!({}));
            if object.is_null() {
                *object = json!({});
            }
            if !object.is_object() {
                return None;
            }
        }
        match get(&all, key) {
            None => put(&mut all, key, usual(key, *kind, start)),
            Some(value) if !fits(*kind, value) => return None,
            Some(value) => {
                if let Some(fixed) = fix(*kind, *how, value) {
                    put(&mut all, key, fixed);
                }
            }
        }
    }
    old_sticker_engine(&mut all, &sticker);
    let number = |all: &Map<String, Value>, key: &str| get(all, key).and_then(Value::as_i64).unwrap_or(0);

    if all["CompressHistory"] == true && number(&all, "CaptureImageFormat") == 0 {
        put(&mut all, "CaptureImageFormat", json!(1));
    }
    let name = all["FileNameTemplate"].as_str().unwrap_or("");
    if name.trim().is_empty() || name == OLD_FILE_NAME {
        put(&mut all, "FileNameTemplate", json!(file_name::DEFAULT));
    }
    let folder = full_folder(all["SaveDirectory"].as_str().unwrap_or("")).unwrap_or_else(|| start.folder.clone());
    put(&mut all, "SaveDirectory", json!(folder.to_string_lossy()));
    let sources = number(&all, "ImageSearchSources") & 3;
    put(&mut all, "ImageSearchSources", json!(sources));
    let language = oddsnap_languages::normalize(all["InterfaceLanguage"].as_str().unwrap_or(""));
    put(&mut all, "InterfaceLanguage", json!(language));
    for (key, unknown) in [("OcrDefaultTranslateFrom", "auto"), ("OcrDefaultTranslateTo", "en")] {
        let code = translation_language(all[key].as_str().unwrap_or(""), unknown);
        put(&mut all, key, json!(code));
    }
    // A service that is gone, and a second name for Claude.
    for (key, old, new) in [
        ("ImageUploadDestination", 8, 21),
        ("ImageUploadSettings.AiChatUploadDestination", 8, 21),
        ("ImageUploadSettings.AiChatProvider", 2, 1),
    ] {
        if number(&all, key) == old {
            put(&mut all, key, json!(new));
        }
    }

    clean_tools(&mut all);
    clean_apps(&mut all);
    clean_shortcuts(&mut all);
    buttons::clean(&mut all);
    Some(all)
}

/// Old files have one engine for stickers instead of one for each processor.
fn old_sticker_engine(all: &mut Map<String, Value>, was: &Value) {
    let old = was["LocalEngine"].as_i64().filter(|n| (0..5).contains(n));
    let (None, None, Some(engine)) = (was.get("LocalCpuEngine"), was.get("LocalGpuEngine"), old) else { return };
    const BIREFNET_LITE: i64 = 3;
    const U2NETP: i64 = 1;
    put(all, "StickerUploadSettings.LocalCpuEngine", json!(if engine == BIREFNET_LITE { U2NETP } else { engine }));
    if was["Provider"].as_i64() == Some(0) {
        put(all, "StickerUploadSettings.Provider", json!(3));
    }
}

/// With %NAMES% filled in.
fn full_folder(text: &str) -> Option<PathBuf> {
    // No system has a folder with a zero in its name, and not all of them say so here.
    if text.trim().is_empty() || text.contains('\0') {
        return None;
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest[1..].find('%').map(|end| end + 1);
        match end.and_then(|end| Some((end, std::env::var(rest.get(1..end).filter(|n| !n.is_empty())?).ok()?))) {
            Some((end, value)) => {
                out.push_str(&value);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('%');
                rest = &rest[1..];
            }
        }
    }
    std::path::absolute(out + rest).ok()
}

fn translation_language(code: &str, unknown: &'static str) -> &'static str {
    let tag = code.trim().replace('_', "-");
    if tag.is_empty() {
        return "auto";
    }
    let known = |tag: &str| content::TRANSLATES.iter().map(|(code, _)| *code).find(|code| code.eq_ignore_ascii_case(tag));
    let first = tag.split('-').next().unwrap_or("");
    known(&tag).or_else(|| known(first).filter(|code| *code != "auto")).unwrap_or(unknown)
}

fn clean_tools(all: &mut Map<String, Value>) {
    let known = |all: &Map<String, Value>, key: &str, actions: bool| {
        let mut ids: Vec<&str> = Vec::new();
        for id in all[key].as_array()?.iter().filter_map(Value::as_str) {
            let tool = oddsnap_core::tools::ALL.iter().find(|t| t.id.eq_ignore_ascii_case(id.trim()));
            if let Some(tool) = tool.filter(|t| (actions || t.kind != Kind::Action) && !ids.contains(&t.id)) {
                ids.push(tool.id);
            }
        }
        Some(ids)
    };
    if let Some(mut ids) = known(all, "EnabledTools", false) {
        if !ids.is_empty() && !ids.iter().any(|id| tools::is_capture_tool(id)) {
            ids.insert(0, "rect");
        }
        put(all, "EnabledTools", if ids.is_empty() { Value::Null } else { json!(ids) });
    }
    if let Some(mut ids) = known(all, "ToolbarToolOrderIds", true) {
        for tool in oddsnap_core::tools::ALL {
            if !ids.contains(&tool.id) {
                ids.push(tool.id);
            }
        }
        put(all, "ToolbarToolOrderIds", json!(ids));
    }
    if let Some(ids) = known(all, "ToolbarPinnedToolIds", true) {
        put(all, "ToolbarPinnedToolIds", json!(ids));
    }
}

fn clean_apps(all: &mut Map<String, Value>) {
    let mut good = Map::new();
    for (ending, app) in all["OpenWithApps"].as_object().into_iter().flatten() {
        let ending = ending.trim().to_lowercase();
        let ending = if ending.starts_with('.') { ending } else { format!(".{ending}") };
        if OPENS_WITH.contains(&ending.as_str()) && app.as_str().is_some_and(|app| !app.trim().is_empty()) {
            good.insert(ending, app.clone());
        }
    }
    put(all, "OpenWithApps", Value::Object(good));
}

fn clean_shortcuts(all: &mut Map<String, Value>) {
    if let Some(list) = all["ToolHotkeys"].as_object().filter(|list| !list.is_empty()) {
        let mut good = Map::new();
        for (tool, keys) in list {
            let id = tools::all().map(|t| t.id).find(|id| id.eq_ignore_ascii_case(tool));
            if let (Some(id), Some([modifiers, key, ..])) = (id, keys.as_array().map(Vec::as_slice)) {
                good.insert(id.to_owned(), json!([modifiers, key]));
            }
        }
        put(all, "ToolHotkeys", if good.is_empty() { Value::Null } else { Value::Object(good) });
    }
    let number = |all: &Map<String, Value>, key: &str| all[key].as_u64().unwrap_or(0) as u32;
    for [modifiers, key] in shortcuts::own_keys() {
        if shortcuts::needs_modifier(number(all, modifiers), number(all, key)) {
            put(all, key, json!(0));
        }
    }
    for tool in crate::OTHER_SHORTCUTS {
        let Some([modifiers, key]) = all["ToolHotkeys"][tool.id].as_array().map(Vec::as_slice) else { continue };
        let numbers = [modifiers, key].map(|n| n.as_u64().unwrap_or(0) as u32);
        if shortcuts::needs_modifier(numbers[0], numbers[1]) {
            all["ToolHotkeys"][tool.id] = json!([0, 0]);
        }
    }
}

/// Tools that came in an update are missing in lists made before it. Each is turned on once.
pub fn introduce_new_tools(all: &mut Map<String, Value>) {
    for (tool, seen) in
        [("cutout", "CutOutToolIntroduced"), ("blackout", "BlackoutToolIntroduced"), ("spotlight", "SpotlightToolIntroduced")]
    {
        debug_assert!(find(seen).is_some());
        if all[seen] != true {
            if let Some(list) = all["EnabledTools"].as_array_mut().filter(|list| !list.iter().any(|id| id == tool)) {
                list.push(json!(tool));
            }
        }
        put(all, seen, json!(true));
    }
}
