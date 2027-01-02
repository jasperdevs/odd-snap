//! That the pages, the names in the settings file and the C# app agree.

use crate::keys::{Type, KEYS};
use crate::values::tests::from;
use crate::{pages, Control, Fact, Here, Kind, Question, Row, Rule, System, Unlisted, Value};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

macro_rules! source {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/OddSnap/", $path))
    };
}

/// Settings that no page has, and why. A name of an object is for everything in it.
const ON_NO_PAGE: &[(&str, &str)] = &[
    ("RulerHotkeyModifiers", "old: the ruler is a drawing tool now, with its shortcut in ToolHotkeys"),
    ("RulerHotkeyKey", "old, like the one above"),
    ("DetectWindows", "old: WindowDetection is used instead"),
    ("CompressHistory", "old: it only turns PNG into JPG when the file is read"),
    ("LastCaptureMode", "remembered by capture"),
    ("LastCaptureRegionX", "remembered by capture"),
    ("LastCaptureRegionY", "remembered by capture"),
    ("LastCaptureRegionWidth", "remembered by capture"),
    ("LastCaptureRegionHeight", "remembered by capture"),
    ("HasCompletedSetup", "remembered by the first start"),
    ("LastNewsSeen", "remembered by the window with news"),
    ("CutOutToolIntroduced", "remembered when the file is opened"),
    ("BlackoutToolIntroduced", "remembered when the file is opened"),
    ("SpotlightToolIntroduced", "remembered when the file is opened"),
    ("Annotation", "remembered by the drawing tools"),
    ("Backdrop", "chosen in the window of the button Choose look"),
    ("OpenWithApps", "chosen in the menu of a capture"),
    ("ImageSearchSources", "chosen in the filters of History"),
    ("ImageSearchExactMatch", "chosen in the filters of History"),
    ("ShowToolNumberBadges", "its switch is never shown in the C# app"),
    ("ImageUploadSettings.GitHubPathPrefix", "has no field in the C# app"),
    ("ImageUploadSettings.S3PathPrefix", "has no field in the C# app"),
    ("StickerUploadSettings.LocalEngine", "follows the model of the processor in use"),
];

fn rows() -> impl Iterator<Item = &'static Row> {
    pages().iter().flat_map(|p| &p.groups).flat_map(|g| &g.rows)
}

fn controls() -> impl Iterator<Item = &'static Control> {
    rows().flat_map(|r| &r.controls)
}

fn questions(control: &'static Control) -> &'static [Question] {
    if let Kind::Button { questions, .. } = &control.kind {
        questions
    } else {
        &[]
    }
}

/// The names in the file and the types of the properties of a class.
fn properties(source: &str, class: &str) -> Vec<(String, String, String)> {
    let is_start = |line: &&str| line.contains(&format!(" {class}")) && line.contains("public sealed ");
    let indent = |line: &str| line.len() - line.trim_start().len();
    let own = indent(source.lines().find(is_start).unwrap_or_else(|| panic!("{class}")));
    let mut found = Vec::new();
    let mut name = None;
    for line in source.lines().skip_while(|line| !is_start(line)).skip(1) {
        let text = line.trim();
        if indent(line) == own && text.starts_with('}') {
            break;
        }
        // A class inside it has its own properties.
        if indent(line) != own + 4 {
            continue;
        }
        if let Some((_, after)) = text.split_once("JsonPropertyName(\"") {
            name = after.split('"').next().map(str::to_owned);
        }
        let accessors = ["{ get; set; }", "{ get; init; }"];
        let Some((before, after)) = accessors.iter().find_map(|a| text.split_once(a)) else { continue };
        if text.contains("JsonIgnore") {
            continue;
        }
        let words: Vec<&str> = before[before.find("public ").unwrap() + 7..].split_whitespace().collect();
        let (own, kind) = words.split_last().unwrap();
        let start = after.trim().trim_start_matches('=').split("//").next().unwrap().trim().trim_end_matches(';');
        found.push((name.take().unwrap_or_else(|| (*own).to_owned()), kind.join(" "), start.to_owned()));
    }
    found
}

fn all_properties() -> Vec<(String, String, String)> {
    let settings = source!("Models/AppSettings.cs");
    let objects = [
        ("Annotation", source!("Models/AnnotationPreferences.cs"), "AnnotationPreferences"),
        ("ToastButtons", settings, "ToastButtonLayoutSettings"),
        ("ImageUploadSettings", source!("Services/UploadService.cs"), "UploadSettings"),
        ("StickerUploadSettings", source!("Services/StickerService.cs"), "StickerSettings"),
        ("Backdrop", source!("Models/BackdropStyle.cs"), "BackdropStyle"),
    ];
    let mut all = properties(settings, "AppSettings");
    for (object, source, class) in objects {
        let at = all.iter().position(|(name, ..)| name == object).unwrap_or_else(|| panic!("{object}"));
        all.remove(at);
        all.extend(properties(source, class).into_iter().map(|(name, kind, start)| (format!("{object}.{name}"), kind, start)));
    }
    all
}

#[test]
fn every_property_of_the_c_sharp_app_is_known_with_its_type_and_default() {
    let all = all_properties();
    assert!(all.len() > 200, "{}", all.len());
    let ours: BTreeSet<&str> = KEYS.iter().map(|(key, ..)| *key).collect();
    let theirs: BTreeSet<&str> = all.iter().map(|(key, ..)| key.as_str()).collect();
    assert_eq!(ours.len(), KEYS.len());
    assert_eq!(ours.symmetric_difference(&theirs).collect::<Vec<_>>(), Vec::<&&str>::new());

    for (key, kind, start) in &all {
        let (_, ours, _) = crate::keys::find(key).unwrap();
        let fits = match ours {
            Type::Bool(_) => kind == "bool",
            Type::UInt(_) => kind == "uint",
            Type::Number(_) => matches!(kind.as_str(), "double" | "float"),
            Type::Text(_) | Type::Secret => kind == "string",
            Type::NoText | Type::NoSecret => kind == "string?",
            Type::NoBool => kind == "bool?",
            Type::NoNumber => matches!(kind.as_str(), "double?" | "float?"),
            Type::NoInt => kind.ends_with('?') && !matches!(kind.as_str(), "string?" | "bool?" | "float?" | "double?"),
            Type::Int(_) => {
                !matches!(kind.as_str(), "bool" | "uint" | "double" | "float" | "string")
                    && !kind.contains('<')
                    && !kind.ends_with('?')
            }
            _ => kind.contains('<'),
        };
        assert!(fits, "{key} is {kind}, not {ours:?}");
        let expected = match (ours, start.as_str()) {
            (Type::Bool(_), "") => json!(false),
            (Type::Int(_) | Type::UInt(_), "") => json!(0),
            // Words are left: enums, which have their own test, and a few constants.
            (_, text) => match serde_json::from_str(text) {
                Ok(value) => value,
                Err(_) => continue,
            },
        };
        let values = from("{}");
        let same = *values.get(key) == expected || expected.is_number() && values.get(key).as_f64() == expected.as_f64();
        assert!(same, "{key} is {expected}, not {}", values.get(key));
    }
}

/// The order of the names of an enum, or their own numbers.
fn enum_number(name: &str, member: &str) -> Option<i64> {
    let sources = [
        source!("Models/AppSettings.cs"),
        source!("Models/BackdropStyle.cs"),
        source!("Models/WebcamOptions.cs"),
        source!("Services/UploadService.cs"),
        source!("Services/StickerService.cs"),
        source!("Services/CaptionService.cs"),
        source!("Models/CaptureMode.cs"),
    ];
    let source = sources
        .iter()
        .find_map(|s| s.find(&format!("enum {name}\r\n")).or_else(|| s.find(&format!("enum {name}\n"))).map(|at| &s[at..]))?;
    let mut number = -1;
    for line in source[source.find('{')? + 1..source.find('}')?].lines() {
        let line = line.split("//").next()?.trim().trim_end_matches(',');
        if line.is_empty() || line.starts_with('[') {
            continue;
        }
        // Flags are made of others, and are not looked up.
        let (own, value) =
            line.split_once('=').map_or((line, Some(number + 1)), |(own, value)| (own.trim(), value.trim().parse().ok()));
        number = value?;
        if own == member {
            return Some(number);
        }
    }
    None
}

#[test]
fn defaults_that_are_an_enum_have_its_number() {
    let values = from("{}");
    let mut checked = 0;
    for (key, kind, start) in all_properties() {
        let Some((_, member)) = start.rsplit_once('.').filter(|_| matches!(crate::keys::find(&key).unwrap().1, Type::Int(_)))
        else {
            continue;
        };
        if let Some(number) = enum_number(kind.rsplit('.').next().unwrap(), member) {
            assert_eq!(values.int(&key), number, "{key}");
            checked += 1;
        }
    }
    assert!(checked >= 25, "{checked}");
}

#[test]
fn every_setting_is_on_a_page_or_has_a_reason_not_to_be() {
    let mut on_pages: BTreeSet<&str> = controls().flat_map(|c| c.setting.keys()).collect();
    for control in controls() {
        if let Kind::List(list) = control.kind {
            on_pages.extend(list.keys());
        }
    }
    let covers = |name: &str, key: &str| key == name || key.split('.').next() == Some(name);
    for (key, ..) in KEYS {
        let page = on_pages.iter().any(|name| covers(name, key));
        let reason = ON_NO_PAGE.iter().any(|(name, _)| covers(name, key));
        assert!(page != reason, "{key}: on a page {page}, has a reason {reason}");
    }
    for name in on_pages.iter().chain(ON_NO_PAGE.iter().map(|(name, _)| name)) {
        assert!(KEYS.iter().any(|(key, ..)| covers(name, key)), "{name}");
    }
}

#[test]
fn rules_and_controls_use_settings_that_exist_with_the_right_type() {
    let kind_of = |key: &str| crate::keys::find(key).unwrap_or_else(|| panic!("{key}")).1;
    fn check(rule: &Rule, kind_of: &dyn Fn(&str) -> Type) {
        match rule {
            Rule::On(key) => assert!(matches!(kind_of(key), Type::Bool(_)), "{key}"),
            Rule::Is(key, _) => assert!(matches!(kind_of(key), Type::Int(_)), "{key}"),
            Rule::Not(rule) => check(rule, kind_of),
            Rule::All(rules) => rules.iter().for_each(|r| check(r, kind_of)),
            _ => {}
        }
    }
    for page in pages() {
        for group in &page.groups {
            check(&group.shown, &kind_of);
            for row in &group.rows {
                check(&row.shown, &kind_of);
                row.instead.iter().for_each(|(rule, _)| check(rule, &kind_of));
                for control in &row.controls {
                    check(&control.shown, &kind_of);
                    check(&control.enabled, &kind_of);
                    check_control(control);
                }
            }
        }
    }
}

fn check_control(control: &Control) {
    let mut values = from("{}");
    assert!(!control.name.is_empty());
    match &control.kind {
        Kind::Switch => {
            for on in [true, false] {
                assert!(values.write(control.setting, json!(on)), "{}", control.name);
                assert_eq!(values.read(control.setting), json!(on));
            }
        }
        Kind::Choice { choices, unlisted, .. } => {
            for (n, choice) in choices.iter().enumerate() {
                assert!(values.write(control.setting, choice.value.clone()), "{}", control.name);
                let read = values.read(control.setting);
                assert!(read == choice.value, "{} {} becomes {read}", control.name, choice.value);
                assert_eq!(control.kind.chosen(&read), Some(n));
            }
            match unlisted {
                Unlisted::Nth(n) => assert!(choices.is_empty() || *n < choices.len()),
                Unlisted::From(steps) => assert_eq!(steps.len() + 1, choices.len()),
            }
        }
        Kind::Number { min, max } | Kind::Slider { min, max, .. } => {
            for n in [min, max] {
                assert!(values.write(control.setting, json!(n)));
                assert_eq!(values.read(control.setting), json!(n));
            }
        }
        Kind::Text { .. } | Kind::Folder(_) => {
            assert!(control.setting.keys().len() == 1 && values.read(control.setting).is_string() || control.setting.is_secret())
        }
        Kind::Secret => assert!(control.setting.is_secret()),
        Kind::Shortcut => assert_eq!(values.read(control.setting), json!([0, 0])),
        Kind::Button { action, questions, danger, .. } => assert!(!action.is_empty() && (questions.is_empty() || *danger)),
        Kind::Link(url) => assert!(url.starts_with("https://")),
        Kind::List(_) => {}
        Kind::Colour => unreachable!(),
    }
}

#[test]
fn the_first_choice_for_a_value_that_is_not_listed() {
    let control = |name: &str| controls().find(|c| c.name == name).unwrap();
    for (quality, shown) in [(100, 0), (95, 0), (94, 1), (90, 1), (85, 2), (80, 3), (75, 3), (10, 4)] {
        assert_eq!(control("JPG quality").kind.chosen(&json!(quality)), Some(shown), "{quality}");
    }
    assert_eq!(control("Preview duration").kind.chosen(&json!(9.5)), Some(2));
    assert_eq!(control("Recording FPS").kind.chosen(&json!(20)), Some(2));
    assert_eq!(control("Default capture tool").kind.chosen(&json!(1)), Some(2));
    assert_eq!(control("OCR language").kind.chosen(&json!("nl-NL")), None);
    assert_eq!(control("Interface language").kind.chosen(&json!("en")), Some(1));
}

#[test]
fn rows_come_and_go() {
    let is_shown = |json: &str, system: System, facts: &[Fact], title: &str| {
        let here = Here { system, facts: facts.to_vec() };
        let values = from(json);
        let groups = pages().iter().flat_map(|p| &p.groups).filter(|g| g.shown.holds(&values, &here));
        groups.flat_map(|g| &g.rows).any(|r| r.title == title && r.shown.holds(&values, &here))
    };
    use System::*;
    for (json, system, facts, title, shown) in [
        ("{}", Windows, &[][..], "Look", false),
        (r#"{"AddBackdrop":true}"#, Windows, &[], "Look", true),
        ("{}", Windows, &[], "Record microphone", true),
        (r#"{"RecordingFormat":0}"#, Windows, &[], "Record microphone", false),
        ("{}", Mac, &[], "Select across all monitors", false),
        ("{}", Linux, &[], "Select across all monitors", true),
        ("{}", Linux, &[], "Older HDR capture method", false),
        ("{}", Mac, &[], "Run on", false),
        ("{}", Windows, &[Fact::StoreVersion], "Create Start Menu shortcut", false),
        ("{}", Windows, &[Fact::NoFfmpeg], "FFmpeg is not installed", true),
        ("{}", Windows, &[], "Test upload", false),
        (r#"{"ImageUploadDestination":20,"ImageUploadSettings":{"AiChatProvider":-1}}"#, Windows, &[], "Test upload", false),
        (r#"{"ImageUploadDestination":20}"#, Windows, &[], "Test upload", true),
        (r#"{"ImageUploadDestination":16}"#, Windows, &[], "Port", true),
        (r#"{"ImageUploadDestination":15}"#, Windows, &[], "Port", false),
        (r#"{"StickerUploadSettings":{"LocalExecutionProvider":1}}"#, Windows, &[], "GPU model", true),
        (r#"{"StickerUploadSettings":{"Provider":1}}"#, Windows, &[], "CPU model", false),
    ] {
        assert_eq!(is_shown(json, system, facts, title), shown, "{title} {json}");
    }
}

#[test]
fn every_service_has_one_part_and_names_are_used_once() {
    let services = controls().find(|c| c.name == "Upload service").unwrap();
    let Kind::Choice { choices, .. } = &services.kind else { panic!() };
    let parts = &pages().iter().find(|p| p.title == "Uploads").unwrap().groups;
    for choice in choices.iter().filter(|c| !matches!(c.value.as_i64(), Some(0 | 21))) {
        let number = choice.value.as_i64().unwrap();
        let part: Vec<_> =
            parts.iter().filter(|g| matches!(g.shown, Rule::Is("ImageUploadDestination", [n]) if *n == number)).collect();
        assert_eq!(part.len(), 1, "{}", choice.label);
        assert!(choice.label.starts_with(part[0].title), "{}", choice.label);
    }

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for control in controls() {
        if let Kind::Button { action, .. } = control.kind {
            *counts.entry(action).or_default() += 1;
        }
        // The frames of a GIF and a video share a control, and the formats are in a rule for it.
        control
            .setting
            .keys()
            .into_iter()
            .filter(|key| *key != "AfterCapture" && *key != "RecordingFormat")
            .for_each(|key| *counts.entry(key).or_default() += 1);
    }
    rows()
        .filter_map(|r| r.live)
        .for_each(|live| *counts.entry(Box::leak(format!("live {live}").into_boxed_str())).or_default() += 1);
    assert_eq!(counts.iter().filter(|(_, n)| **n > 1).collect::<Vec<_>>(), []);
}

/// Texts are found by their English words, so one letter less and a page is not translated.
#[test]
fn every_text_is_in_the_language_files() {
    let known: BTreeMap<String, Value> =
        serde_json::from_str(source!("Localization/en.json").trim_start_matches('\u{feff}')).unwrap();
    let mut texts: Vec<&str> = Vec::new();
    for page in pages() {
        texts.push(page.title);
        texts.extend(page.words);
        texts.extend(page.tab);
        for group in &page.groups {
            texts.extend([group.title, group.description, group.fold.unwrap_or("")]);
            texts.extend(group.badges);
        }
    }
    for row in rows() {
        texts.extend([row.title, row.description]);
        texts.extend(row.instead.iter().map(|(_, text)| *text));
    }
    for control in controls() {
        texts.extend([control.name, control.hint]);
        match &control.kind {
            Kind::Choice { choices, .. } => texts.extend(choices.iter().filter(|c| !c.is_name).map(|c| c.label.as_str())),
            Kind::Button { label, later, .. } => {
                texts.push(label);
                texts.extend(*later);
            }
            Kind::Text { placeholder, tags, .. } => {
                texts.push(placeholder);
                texts.extend(tags.iter().map(|(_, name)| *name));
            }
            Kind::Folder(label) => texts.push(label),
            _ => {}
        }
        texts.extend(
            questions(control).iter().chain([&crate::REPLACE, &crate::FUNCTION_KEY]).flat_map(|q| [q.title, q.text, q.yes, q.no]),
        );
    }
    texts.extend([crate::NEEDS_MODIFIER.0, crate::NEEDS_MODIFIER.1, crate::DRAG_HERE, crate::DROP_HERE]);
    texts.extend(crate::words::ALL);
    texts.extend(crate::SPOTS.map(|(_, name)| name));
    texts.extend(crate::BUTTONS.iter().map(|b| b.label));
    texts.extend(crate::tools::all().map(|t| t.label));
    let missing: BTreeSet<&str> = texts
        .into_iter()
        .filter(|t| {
            !t.is_empty()
                && !known.contains_key(*t)
                && !t.split("\n\n").all(|part| known.contains_key(part) || SAME_EVERYWHERE.contains(&part))
        })
        .collect();
    assert_eq!(missing, BTreeSet::new());
}

/// Mostly names and numbers. The C# app does not translate them either, also not the few that are words.
const SAME_EVERYWHERE: &[&str] = &[
    "1 MB",
    "10 MB",
    "100 MB",
    "100%",
    "1080p",
    "110%",
    "120%",
    "130%",
    "140%",
    "1440p",
    "15",
    "16:9",
    "2160p",
    "24",
    "25 MB",
    "30",
    "3:2",
    "480p",
    "4:3",
    "5 MB",
    "50 MB",
    "500 MB",
    "60",
    "720p",
    "80%",
    "90%",
    "9:16",
    "Aspect",
    "BMP",
    "Catbox",
    "ChatGPT",
    "Date",
    "Day",
    "FFmpeg",
    "FPS",
    "FTP",
    "GPL-3.0",
    "GitHub",
    "Gofile",
    "Gyazo",
    "Hour",
    "ImgBB",
    "JPG",
    "Jane Doe, *@gmail.com, 555-0134",
    "Ko-fi",
    "Litterbox",
    "MKV",
    "MP4",
    "Milliseconds",
    "Minute",
    "Month",
    "OddSnap",
    "OneDrive",
    "PNG",
    "PayPal",
    "Python",
    "Random",
    "Remove",
    "Remove.bg",
    "Replace",
    "Replace it?",
    "SFTP",
    "Second",
    "Time",
    "Uguu",
    "Use it anyway?",
    "WebDAV",
    "WebM",
    "WebP",
    "Year",
    "e.g. https://s3.us-east-1.amazonaws.com or https://your-id.r2.cloudflarestorage.com",
    "file.io",
    "imgpile",
    "tmpfiles.org",
];
