//! Names and places of saved files. The placeholders are those of `FileNameTemplate.cs`.

use std::path::{Path, PathBuf};

pub const DEFAULT: &str = "{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}";
const LEGACY_DEFAULT: &str = "oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}";

/// Local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

impl Time {
    /// `seconds` since 1970, already moved to the time zone it is for.
    pub fn from_seconds(seconds: i64, millisecond: u16) -> Self {
        let (days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
        // Howard Hinnant's civil_from_days. Years start in March, so the leap day is the last.
        let days = days + 719_468;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let day = day - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = year + era * 400 + i64::from(month <= 2);
        let [month, day, hour, minute, second] = [month, day, second / 3600, second / 60 % 60, second % 60].map(|part| part as u16);
        Self { year: year as u16, month, day, hour, minute, second, millisecond }
    }
}

pub struct Facts<'a> {
    pub time: Time,
    pub random: &'a str,
    pub width: i32,
    pub height: i32,
    /// The app that was in front.
    pub process: &'a str,
}

pub fn random() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Every RandomState has its own keys, from the random numbers of the system.
    let number = std::hash::RandomState::new().build_hasher().finish();
    format!("{:04x}", number & 0xFFFF)
}

/// Without the ending.
pub fn format(template: &str, facts: &Facts) -> String {
    let t = facts.time;
    let template = match template.trim() {
        "" => DEFAULT.to_owned(),
        LEGACY_DEFAULT if template == LEGACY_DEFAULT => template.to_owned(),
        _ => with_braces(&with_braces(template, "rand"), "datetime"),
    };
    let date = format!("{:04}{:02}{:02}", t.year, t.month, t.day);
    let time = format!("{:02}{:02}{:02}", t.hour, t.minute, t.second);
    let size = |n: i32| if n > 0 { n.to_string() } else { String::new() };
    let process = facts.process.trim();
    let values = [
        ("{datetime}", format!("{date}_{time}")),
        ("{date}", date),
        ("{time}", time),
        ("{year}", format!("{:04}", t.year)),
        ("{month}", format!("{:02}", t.month)),
        ("{day}", format!("{:02}", t.day)),
        ("{hour}", format!("{:02}", t.hour)),
        ("{min}", format!("{:02}", t.minute)),
        ("{sec}", format!("{:02}", t.second)),
        ("{ms}", format!("{:03}", t.millisecond)),
        ("{process}", if process.is_empty() { "unknown".into() } else { process.into() }),
        ("{w}", size(facts.width)),
        ("{h}", size(facts.height)),
        ("{aspect}", aspect(facts.width, facts.height)),
        ("{rand}", facts.random.into()),
    ];
    let mut name = values.iter().fold(template, |name, (key, value)| name.replace(key, value));
    // Those of Windows on every system, so files can be moved between them.
    name = name.replace(|c: char| c < ' ' || r#"<>:"/\|?*"#.contains(c), "_");
    while name.contains("__") {
        name = name.replace("__", "_");
    }
    let name = name.trim_matches(['_', '-', '.', ' ']);
    if name.trim().is_empty() || name.eq_ignore_ascii_case("oddsnap") {
        return format!(
            "oddsnap_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}_{}",
            t.year, t.month, t.day, t.hour, t.minute, t.second, facts.random
        );
    }
    name.to_owned()
}

/// Early versions had `(rand)`, `[rand]` or just the word instead of `{rand}`.
fn with_braces(template: &str, word: &str) -> String {
    let lower = template.to_ascii_lowercase(); // keeps every byte in its place
    let (mut result, mut done) = (String::new(), 0);
    for (at, _) in lower.match_indices(word) {
        let end = at + word.len();
        if at < done {
            continue;
        }
        let before = lower[done..at].trim_end();
        let after = lower[end..].trim_start();
        let (mut from, mut to) = (at, end);
        let wrapped = [('(', ')'), ('[', ']')].iter().any(|(open, close)| before.ends_with(*open) && after.starts_with(*close));
        if wrapped {
            from = done + before.len() - 1;
            to = lower.len() - after.len() + 1;
        } else {
            let part = |c: Option<char>, braces: &str| c.is_some_and(|c| c.is_ascii_alphanumeric() || braces.contains(c));
            if part(lower[..at].chars().next_back(), "{[(") || part(lower[end..].chars().next(), "}])") {
                continue;
            }
        }
        result += &template[done..from];
        result += &format!("{{{word}}}");
        done = to;
    }
    result + &template[done..]
}

fn aspect(width: i32, height: i32) -> String {
    if width <= 0 || height <= 0 {
        return String::new();
    }
    let (mut a, mut b) = (width, height);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    format!("{}x{}", width / a, height / a)
}

pub fn folder(root: &Path, monthly: bool, time: Time) -> PathBuf {
    if monthly { root.join(format!("{:04}-{:02}", time.year, time.month)) } else { root.to_owned() }
}

/// Never the name of a file that is already there.
pub fn available(folder: &Path, name: &str, ending: &str) -> PathBuf {
    available_beside(folder, name, ending, &|_| false)
}

/// No system has names of more than 255 letters or bytes, and there has to be room for a number and the ending.
fn not_too_long(name: &str) -> &str {
    let mut end = name.len().min(200);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim_end()
}

const FEW: u32 = 20;

/// `is_taken`: something else is about to get this name.
pub fn available_beside(folder: &Path, name: &str, ending: &str, is_taken: &dyn Fn(&Path) -> bool) -> PathBuf {
    let is_free = |path: &Path| !path.exists() && !is_taken(path);
    let name = not_too_long(name);
    let first = folder.join(format!("{name}.{ending}"));
    if is_free(&first) {
        return first;
    }
    let numbered = |i: u32| format!("{name} ({i}).{ending}");
    let first = (2..FEW).map(|i| folder.join(numbered(i))).find(|path| is_free(path));
    // Asking for thousands of files one by one takes seconds. The whole list comes at once.
    let list = || std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.file_name().to_string_lossy().to_lowercase());
    let from_list = || {
        let there: std::collections::HashSet<String> = list().collect();
        (FEW..10_000).map(numbered).filter(|name| !there.contains(&name.to_lowercase())).map(|name| folder.join(name)).find(|path| is_free(path))
    };
    first
        .or_else(from_list)
        .unwrap_or_else(|| folder.join(format!("{name} ({}{}).{ending}", random(), random())))
}

/// The file is there as a whole or not at all. Only where that is not possible, like in some folders of a network, a
/// new one is written directly.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let written = std::fs::write(&temporary, bytes);
    let is_written = written.is_ok();
    let result = written.and_then(|()| crate::patient::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    // On a full disk there would be only half of it here too.
    if result.is_ok() || !is_written || path.exists() {
        return result;
    }
    let mut file = std::fs::File::create_new(path)?;
    let result = std::io::Write::write_all(&mut file, bytes);
    drop(file);
    result.inspect_err(|_| drop(std::fs::remove_file(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_too_long_for_a_file() {
        let path = available(&std::env::temp_dir(), &"ä".repeat(300), "png");
        assert!(path.file_name().unwrap().len() <= 204 && path.extension().unwrap() == "png");
    }

    const TIME: Time = Time { year: 2026, month: 4, day: 5, hour: 14, minute: 30, second: 52, millisecond: 627 };

    fn example(template: &str) -> String {
        format(template, &Facts { time: TIME, random: "a3f1", width: 1920, height: 1080, process: "game" })
    }

    #[test]
    fn same_names_as_in_csharp() {
        let fallback = "oddsnap_2026-04-05_14-30-52_a3f1";
        for (template, expected) in [
            (DEFAULT, "2026-04-05-14-30-52-a3f1"),
            (LEGACY_DEFAULT, fallback),
            ("{datetime}", "20260405_143052"),
            ("{date}", "20260405"),
            ("{time}", "143052"),
            ("{ms}", "627"),
            ("{process}", "game"),
            ("{w}x{h}", "1920x1080"),
            ("w{aspect}", "w16x9"),
            ("", "2026-04-05-14-30-52-a3f1"),
            ("   ", "2026-04-05-14-30-52-a3f1"),
            ("{foo}", "{foo}"),
            ("a<b>c:d", "a_b_c_d"),
            ("a::b", "a_b"),
            ("-.shot_ ", "shot"),
            ("shot rand", "shot a3f1"),
            ("(rand)", "a3f1"),
            ("[ Rand ]", "a3f1"),
            ("[datetime]", "20260405_143052"),
            ("brand", "brand"),
            ("é rand é", "é a3f1 é"),
            ("oddsnap", fallback),
            ("ODDSNAP", fallback),
            ("___", fallback),
            ("<>:", fallback),
        ] {
            assert_eq!(example(template), expected, "{template}");
        }
        let nothing = Facts { time: TIME, random: "a3f1", width: 0, height: 0, process: " " };
        assert_eq!(format("shot_{w}{h}{aspect}", &nothing), "shot");
        assert_eq!(format("shot_{process}", &nothing), "shot_unknown");
        assert!((0..20).map(|_| random()).collect::<std::collections::HashSet<_>>().len() > 15);
    }

    #[test]
    fn a_folder_full_of_the_same_name_is_no_problem() {
        let root = std::env::temp_dir().join(format!("oddsnap-rust-{}-{}", std::process::id(), random()));
        std::fs::create_dir_all(&root).unwrap();
        let there = std::iter::once("a.png".to_owned()).chain((2..60).map(|i| format!("A ({i}).PNG")));
        there.for_each(|name| std::fs::write(root.join(name), b"1").unwrap());
        // Where large and small letters are the same, 60 is the first that is free. Elsewhere 2 would be too.
        // That depends on the disk: a Mac can have both.
        let is_same = root.join("A.PNG").exists();
        let next = available_beside(&root, "a", "png", &|path| !is_same && path.ends_with("a (2).png"));
        assert_eq!(next, root.join(if is_same { "a (60).png" } else { "a (3).png" }));
        (60..10_000).for_each(|i| std::fs::write(root.join(format!("a ({i}).png")), b"1").unwrap());
        if is_same {
            let name = available(&root, "a", "png").file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.len() > "a (9999).png".len(), "{name}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn never_writes_over_a_file() {
        let root = std::env::temp_dir().join(format!("oddsnap-rust-{}-{}", std::process::id(), random()));
        let month = folder(&root, true, TIME);
        assert_eq!(month, root.join("2026-04"));
        for expected in ["a.png", "a (2).png", "a (3).png"] {
            let path = available(&month, "a", "png");
            assert_eq!(path, month.join(expected));
            write(&path, expected.as_bytes()).unwrap();
        }
        assert_eq!(std::fs::read(month.join("a.png")).unwrap(), b"a.png");
        assert_eq!(std::fs::read_dir(&month).unwrap().count(), 3);
        // What is there stays as it is when nothing can take its place.
        let taken = month.join("folder.png");
        std::fs::create_dir(&taken).unwrap();
        assert!(write(&taken, b"new").is_err());
        assert!(taken.is_dir() && !month.join("folder.png.tmp").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
