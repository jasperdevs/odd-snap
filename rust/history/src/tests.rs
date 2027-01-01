//! The cases of the C# tests, with made-up data in folders of their own.

use crate::entry::{Entry, Kind, Note, NoteKind};
use crate::moment::{utc_ticks, whole_days, Moment, Now};
use crate::store::{self, Changes};
use crate::*;
use rusqlite::{params, Connection};
use sha2::Digest;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub(crate) struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!("oddsnap-history-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self, name: &str) -> String {
        paths::text(&self.0.join(name))
    }

    pub fn file(&self, name: &str, content: &str) -> String {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        paths::text(&path)
    }

    fn database(&self) -> PathBuf {
        self.0.join("history/history.db")
    }

    fn history(&self) -> History {
        self.history_with(|_| panic!("nothing goes to the recycle bin here"), vec![])
    }

    fn history_with(&self, recycle: impl Fn(&Path) -> std::io::Result<bool> + Send + Sync + 'static, earlier: Vec<PathBuf>) -> History {
        let places = Places { folder: self.0.join("history"), drawings: self.0.join("drawings"), earlier };
        let history = History::new(places, Host { now: Box::new(now), recycle: Box::new(recycle), log: Box::new(|_| {}) });
        history.load().unwrap();
        history
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(windows)]
pub(crate) fn missing_drive() -> String {
    ('D'..='Z').rev().map(|letter| format!(r"{letter}:\")).find(|root| !Path::new(root).exists()).unwrap()
}

fn now() -> Now {
    Now { utc: SystemTime::now(), offset_minutes: 60 }
}

fn entry(path: &str, days_ago: u64) -> Entry {
    Entry {
        file_name: paths::file_name(path).into(),
        path: path.into(),
        captured_at: Moment::local(SystemTime::now() - Duration::from_secs(days_ago * 86_400)),
        width: 0,
        height: 0,
        size: 0,
        kind: Kind::Image,
        upload_url: None,
        upload_provider: None,
        upload_error: None,
    }
}

fn note(text: &str, format: &str, captured_at: Moment) -> Note {
    Note { text: text.into(), format: format.into(), captured_at, id: None }
}

fn track(history: &History, path: &str) -> Arc<Entry> {
    history.track(path, 1, 1, Kind::Image, None).unwrap()
}

fn paths_of(entries: &[Arc<Entry>]) -> Vec<&str> {
    entries.iter().map(|entry| entry.path.as_str()).collect()
}

fn sql(database: &Path, sql: &str) {
    Connection::open(database).unwrap().execute_batch(sql).unwrap();
}

fn value(database: &Path, sql: &str) -> String {
    Connection::open(database).unwrap().query_row(sql, [], |row| store::text(row, 0)).unwrap()
}

fn names(folder: &str) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|file| paths::text(Path::new(&file.unwrap().file_name()))).collect();
    names.sort();
    names
}

fn index(folder: &Folder) -> SearchIndex {
    let index = SearchIndex::new(folder.0.join("index.db"), "engine", Box::new(|_| {}));
    index.load(None).unwrap();
    index
}

const ALL: Sources = Sources { name: true, text: true };

#[test]
fn everything_comes_back_as_it_was_saved() {
    let folder = Folder::new();
    let path = folder.file("capture.png", "data");
    let database = folder.0.join("history.db");
    // As .NET writes a local time: 2026-07-30 18:45 at UTC+2.
    let at = Moment::parse("2026-07-30T18:45:00+02:00").unwrap();
    let saved = Entry {
        captured_at: at,
        width: 1440,
        height: 900,
        size: 4,
        upload_url: Some("https://example.test/capture.png".into()),
        upload_provider: Some("test".into()),
        upload_error: Some("previous failure".into()),
        ..entry(&path, 0)
    };
    store::create(&database).unwrap();
    let notes = [vec![note("日本語", "", at)], vec![note("#123456", "", at)], vec![note("https://example.test", "QR_CODE", at)]];
    store::write(&database, &Changes { all: Some(vec![saved.clone()]), notes: notes.clone().map(Some), ..Changes::default() }).unwrap();

    let loaded = store::load(&database, "").unwrap();
    assert_eq!(loaded.entries, [saved]);
    for (loaded, saved) in loaded.notes.into_iter().zip(notes) {
        assert_eq!(loaded.into_iter().map(|note| Note { id: None, ..note }).collect::<Vec<_>>(), saved);
    }
    assert!(loaded.gone.is_empty() && loaded.corrected.is_empty());
    assert_eq!(value(&database, "SELECT captured_at_ticks FROM history_entries"), at.0.to_string());
    assert_eq!(value(&database, "PRAGMA journal_mode"), "wal");
}

#[test]
fn a_missing_file_is_forgotten_and_a_wrong_kind_corrected() {
    let folder = Folder::new();
    let (missing, gif, text) = (folder.path("missing.png"), folder.file("a.gif", ""), folder.file("a.txt", ""));
    let other = folder.file("other.png", "keep me");
    let database = folder.0.join("history.db");
    store::create(&database).unwrap();
    store::write(&database, &Changes { written: vec![entry(&missing, 0), entry(&gif, 1), entry(&text, 2)], ..Changes::default() }).unwrap();

    let loaded = store::load(&database, "").unwrap();
    assert_eq!(loaded.gone, [missing, text]);
    assert_eq!(loaded.corrected, [Entry { kind: Kind::Gif, ..loaded.entries[0].clone() }]);
    assert_eq!(std::fs::read_to_string(other).unwrap(), "keep me");
}

#[cfg(windows)]
#[test]
fn a_drive_that_is_not_connected_keeps_its_captures() {
    let folder = Folder::new();
    let (unplugged, deleted) = (missing_drive() + r"shots\a.png", folder.path("deleted.png"));
    let database = folder.0.join("history.db");
    store::create(&database).unwrap();
    store::write(&database, &Changes { written: vec![entry(&unplugged, 0), entry(&deleted, 0)], ..Changes::default() }).unwrap();
    let loaded = store::load(&database, "").unwrap();
    assert_eq!((loaded.entries.len(), loaded.entries[0].path.as_str()), (1, unplugged.as_str()));
    assert_eq!(loaded.gone, [deleted]);
}

#[test]
fn what_a_later_version_added_stays() {
    let folder = Folder::new();
    let path = folder.file("a.png", "");
    {
        let history = folder.history();
        track(&history, &path);
        history.add_note(NoteKind::Text, "old", "");
        history.add_note(NoteKind::Text, "older", "");
    }
    sql(
        &folder.database(),
        "ALTER TABLE history_entries ADD COLUMN stars INTEGER; UPDATE history_entries SET stars = 5, kind = 9;
         ALTER TABLE ocr_entries ADD COLUMN language TEXT; UPDATE ocr_entries SET language = 'nl';
         CREATE TABLE later(a); INSERT INTO later VALUES(1);",
    );
    {
        let history = folder.history();
        let loaded = history.entries();
        assert_eq!(loaded[0].kind, Kind::Other(9));
        assert!(history.update(Entry { upload_url: Some("https://example.test".into()), ..Entry::clone(&loaded[0]) }));
        history.add_note(NoteKind::Text, "new", "");
        history.delete_notes(NoteKind::Text, &history.notes(NoteKind::Text)[1..2]);
    }
    let entries = "SELECT upload_url || stars || kind FROM history_entries";
    let notes = "SELECT group_concat(text || coalesce(language, '-')) FROM (SELECT * FROM ocr_entries ORDER BY captured_at_ticks)";
    assert_eq!(value(&folder.database(), entries), "https://example.test59");
    assert_eq!(value(&folder.database(), notes), "oldnl,new-");
    // Also when everything is written again, and after a repair.
    folder.history().repair().unwrap();
    assert_eq!(value(&folder.database(), entries), "https://example.test59");
    assert_eq!(value(&folder.database(), notes), "oldnl,new-");
    // A table it does not know is not copied, so the old database is kept.
    assert_eq!(value(&folder.0.join("history/history.damaged.db"), "SELECT a FROM later"), "1");
}

// What System.Text.Json makes of the C# models: indented, with everything but ASCII escaped, kinds as numbers and
// local times with their offset.
#[test]
fn lists_of_the_first_versions_are_taken_over() {
    let folder = Folder::new();
    let (first, second) = (folder.file("history/één.png", "1234"), folder.file("history/stickers/cat.png", "12"));
    let index = format!(
        r#"[
  {{
    "FileName": "\u00E9\u00E9n.png",
    "FilePath": {},
    "CapturedAt": "2025-04-01T12:00:00.1234567+02:00",
    "Width": 640,
    "Height": 480,
    "FileSizeBytes": 4,
    "Kind": 0,
    "UploadUrl": "https://example.test/a?b=1\u0026c=2",
    "UploadProvider": "Test",
    "UploadError": null,
    "Unknown": {{ "Later": true }}
  }},
  {{
    "FileName": "cat.png",
    "FilePath": "C:\\moved away\\cat.png",
    "CapturedAt": "2025-04-02T12:00:00Z",
    "Width": 5,
    "Height": 6,
    "FileSizeBytes": 2,
    "Kind": 2,
    "UploadUrl": null,
    "UploadProvider": null
  }},
  {{
    "FileName": "gone.png",
    "FilePath": "C:\\moved away\\gone.png",
    "CapturedAt": "2025-04-02T12:00:00Z",
    "Kind": 0
  }}
]"#,
        serde_json::to_string(&first).unwrap()
    );
    folder.file("history/index.json", &index);
    folder.file("history/ocr_index.json", "\u{feff}[{\"Text\":\"\\u65E5\\u672C\\u8A9E\\r\\nline\",\"CapturedAt\":\"2025-04-01T12:00:00+02:00\"},{\"Text\":\"newer\",\"CapturedAt\":\"2025-04-01T13:00:00+02:00\"}]");
    folder.file("history/color_index.json", r##"[{"Hex":"#123456","CapturedAt":"2025-04-01T12:00:00+02:00"}]"##);
    folder.file("history/code_index.json", "[ half");

    for _ in 0..2 {
        let history = folder.history();
        let entries = history.entries();
        assert_eq!(paths_of(&entries), [paths::full(&second).unwrap(), paths::full(&first).unwrap()]);
        assert_eq!(
            *entries[1],
            Entry {
                file_name: "één.png".into(),
                path: paths::full(&first).unwrap(),
                captured_at: Moment::parse("2025-04-01T10:00:00.1234567+00:00").unwrap(),
                width: 640,
                height: 480,
                size: 4,
                kind: Kind::Image,
                upload_url: Some("https://example.test/a?b=1&c=2".into()),
                upload_provider: Some("Test".into()),
                upload_error: None,
            }
        );
        assert_eq!((entries[0].kind, entries[0].width), (Kind::Sticker, 5));
        assert_eq!(history.notes(NoteKind::Text).iter().map(|note| note.text.as_str()).collect::<Vec<_>>(), ["newer", "日本語\r\nline"]);
        assert_eq!(history.notes(NoteKind::Color)[0].text, "#123456");
        assert!(history.notes(NoteKind::Code).is_empty());
    }
    assert_eq!(std::fs::read_to_string(folder.path("history/index.json.migrated")).unwrap(), index);
    assert!(!Path::new(&folder.path("history/index.json")).exists());
    // The broken one stays where it is.
    assert!(Path::new(&folder.path("history/code_index.json")).exists());
}

fn source(folder: &Folder, name: &str) -> migrate::Source {
    migrate::Source { folder: folder.0.join(name), is_earlier: true }
}

#[test]
fn an_earlier_folder_is_moved_without_writing_over_anything() {
    let folder = Folder::new();
    let own = folder.file("history/shot.png", "current");
    let shot = folder.file("yoink/shot.png", "legacy shot");
    let sticker = folder.file("yoink/stickers/sticker.png", "legacy sticker");
    let listed = folder.file("yoink/from-json.png", "legacy json");
    folder.file("yoink/orphan.gif", "legacy orphan");
    let thumbnail = folder.file("yoink/cache/thumb.png", "thumbnail");
    let old = folder.0.join("yoink/history.db");
    let at = Moment::parse("2025-04-01T12:00:00+02:00").unwrap();
    store::create(&old).unwrap();
    let shot = Entry { width: 1280, height: 720, captured_at: at, upload_provider: Some("Legacy provider".into()), ..entry(&shot, 0) };
    let sticker = Entry { kind: Kind::Sticker, ..entry(&sticker, 500) };
    let notes = [vec![note("database OCR", "", at)], vec![note("#123456", "", at)], vec![note("CODE", "QR_CODE", at)]];
    store::write(&old, &Changes { written: vec![shot.clone(), sticker], notes: notes.map(Some), ..Changes::default() }).unwrap();
    folder.file("yoink/index.json", &serde_json::json!([{ "FileName": "from-json.png", "FilePath": listed, "CapturedAt": "2025-04-01T12:02:00+02:00", "Width": 640, "Height": 480, "Kind": 0 }]).to_string());
    folder.file(
        "yoink/ocr_index.json",
        r#"[{"Text":"database OCR","CapturedAt":"2025-04-01T12:00:00+02:00"},{"Text":"JSON OCR","CapturedAt":"2025-04-01T12:02:00+02:00"}]"#,
    );

    // The database of today already has the capture under its old path, and knows more about it.
    let database = folder.database();
    folder.history();
    let newer = Entry { width: 1920, upload_error: Some("Preserved error".into()), ..shot };
    store::write(&database, &Changes { written: vec![newer, entry(&own, 1)], notes: [Some(vec![note("current OCR", "", now().moment())]), None, None], ..Changes::default() }).unwrap();

    for _ in 0..2 {
        let history = folder.history_with(|_| Ok(true), vec![folder.0.join("yoink"), folder.0.join("never there")]);
        let entries = history.entries();
        let find = |name: &str| entries.iter().find(|entry| entry.file_name == name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(entries.len(), 5);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "current");
        let moved = find("shot (1).png");
        assert_eq!(std::fs::read_to_string(&moved.path).unwrap(), "legacy shot");
        assert_eq!((moved.width, moved.upload_error.as_deref(), moved.upload_provider.as_deref(), moved.captured_at), (1920, Some("Preserved error"), Some("Legacy provider"), at));
        assert_eq!(find("sticker.png").kind, Kind::Sticker);
        assert!(find("sticker.png").path.contains("stickers"));
        assert_eq!(find("from-json.png").width, 640);
        assert_eq!(find("orphan.gif").kind, Kind::Gif);
        assert_eq!(NoteKind::ALL.map(|kind| history.notes(kind).len()), [3, 1, 1]);
    }
    assert_eq!(names(&folder.path("yoink")), ["cache", "history.db.migrated", "index.json.migrated", "ocr_index.json.migrated", "stickers"]);
    assert!(Path::new(&thumbnail).exists());
}

#[test]
fn a_move_that_was_not_saved_is_undone() {
    let folder = Folder::new();
    let (path, list) = (folder.file("source/capture.png", "capture"), folder.file("source/index.json", "[]"));
    let log: Log = Box::new(|_| {});
    let plan = migrate::prepare(vec![], Default::default(), &folder.0.join("new"), &[source(&folder, "source")], now(), &log).unwrap();
    assert!(!Path::new(&path).exists() && Path::new(&plan.entries[0].path).exists());
    plan.roll_back(&log);
    assert!(Path::new(&path).exists() && Path::new(&list).exists());
    assert!(!folder.0.join("new/capture.png").exists());
}

#[test]
fn a_database_from_before_the_schema_of_today_is_read() {
    let folder = Folder::new();
    let path = folder.file("old/old.png", "old capture");
    let database = folder.0.join("old/history.db");
    sql(
        &database,
        "CREATE TABLE history_entries (file_path TEXT PRIMARY KEY, file_name TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL, width INTEGER NOT NULL,
            height INTEGER NOT NULL, file_size_bytes INTEGER NOT NULL, kind INTEGER NOT NULL, upload_url TEXT NULL, upload_provider TEXT NULL);
         CREATE TABLE ocr_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL);
         CREATE TABLE color_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, hex TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL);",
    );
    let at = entry(&path, 365).captured_at.0;
    Connection::open(&database).unwrap().execute("INSERT INTO history_entries VALUES(?1, 'old.png', ?2, 320, 200, 11, 0, NULL, 'Old schema');", params![path, at]).unwrap();

    let plan = migrate::prepare(vec![], Default::default(), &folder.0.join("new"), &[source(&folder, "old")], now(), &(Box::new(|_: &str| {}) as Log)).unwrap();
    assert_eq!((plan.entries.len(), plan.entries[0].width, plan.entries[0].upload_provider.as_deref()), (1, 320, Some("Old schema")));
}

#[test]
fn clearing_deletes_its_own_files_and_none_of_the_users() {
    let folder = Folder::new();
    let saved = folder.file("saved.png", "picture");
    let (own, kept, thumbnails);
    {
        let history = folder.history();
        own = history.save_capture(b"picture", "png", 8, 8).unwrap();
        kept = history.save_sticker(b"picture", 8, 8, Some("local")).unwrap();
        track(&history, &saved);
        assert!(own.file_name.starts_with("oddsnap_2") && own.path.contains(&now().names().0));
        assert!(kept.file_name.starts_with("oddsnap_sticker_2") && kept.path.contains("stickers"));
        let video = Path::new(&folder.path("history/cache/video-thumbs")).join(stable_key(&own.path) + ".jpg");
        thumbnails = [history.thumbnail(&own).unwrap(), video, history.thumbnail(&kept).unwrap()];
        thumbnails.iter().for_each(|path| std::fs::write(path, "").unwrap());

        history.clear(&[Kind::Image], false);
        assert!(history.entries_of(&[Kind::Image]).is_empty());
    }
    assert_eq!([&own.path, &saved, &kept.path].map(|path| paths::exists(path)), [false, true, true]);
    assert_eq!(thumbnails.map(|path| path.exists()), [false, false, true]);
    assert_eq!(*folder.history().entries()[0], *kept);
}

#[test]
fn clearing_recordings_leaves_the_files_of_the_user_unless_asked() {
    let folder = Folder::new();
    let (gif, video, own) = (folder.file("saved.gif", ""), folder.file("saved.mp4", ""), folder.file("history/own.mp4", ""));
    for recycle in [false, true] {
        let recycled = Arc::new(Mutex::new(vec![]));
        let bin = recycled.clone();
        let history = folder.history_with(
            move |path| {
                bin.lock().unwrap().push(paths::text(path));
                Ok(true)
            },
            vec![],
        );
        let own = if recycle { None } else { Some(own.as_str()) };
        for path in [Some(gif.as_str()), Some(&video), own].into_iter().flatten() {
            history.track_recording(path).unwrap();
        }
        let recordings = history.entries_of(&[Kind::Gif, Kind::Video]);
        assert!(history.has_files_in_other_folders(&recordings));
        history.clear(&[Kind::Gif, Kind::Video], recycle);
        drop(history);
        let mut recycled = recycled.lock().unwrap().clone();
        recycled.sort();
        assert_eq!(recycled, if recycle { vec![gif.clone(), video.clone()] } else { vec![] });
    }
    assert_eq!([gif, video, own].map(|path| paths::exists(&path)), [true, true, false]);
}

#[test]
fn a_cleared_file_that_is_in_history_again_is_kept() {
    let folder = Folder::new();
    let (first, second) = (folder.file("first.png", ""), folder.file("second.png", ""));
    let history = Arc::new(std::sync::OnceLock::<History>::new());
    let count = Arc::new(AtomicU32::new(0));
    let (again, counted, both) = (history.clone(), count.clone(), [first.clone(), second.clone()]);
    // While the recycle bin is busy with one, the other is saved again.
    let recycle = move |path: &Path| {
        counted.fetch_add(1, Ordering::Relaxed);
        track(again.get().unwrap(), if path == Path::new(&both[0]) { &both[1] } else { &both[0] });
        Ok(true)
    };
    let service = history.get_or_init(|| folder.history_with(recycle, vec![]));
    track(service, &first);
    track(service, &second);
    service.clear(&[Kind::Image], true);
    service.clean_up();
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

#[test]
fn picked_captures_are_recycled_or_deleted_where_there_is_no_bin() {
    let folder = Folder::new();
    let (first, second) = (folder.file("first.png", ""), folder.file("no-bin.png", ""));
    let recycle = |path: &Path| if path.ends_with("first.png") { std::fs::remove_file(path).map(|()| true) } else { Ok(false) };
    let history = folder.history_with(recycle, vec![]);
    track(&history, &first);
    track(&history, &second);
    history.delete(&history.entries());
    assert!(history.entries().is_empty() && paths::exists(&first));
    history.clean_up();
    assert!(!paths::exists(&first) && !paths::exists(&second));
}

#[test]
fn a_slow_recycle_bin_does_not_keep_the_end_waiting() {
    let folder = Folder::new();
    let count = Arc::new(AtomicU32::new(0));
    let counted = count.clone();
    let recycle = move |_: &Path| {
        counted.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(60));
        Ok(true)
    };
    let history = folder.history_with(recycle, vec![]);
    (0..30).for_each(|n| _ = track(&history, &folder.file(&format!("{n}.png"), "")));
    history.delete(&history.entries());
    history.clean_up_for(Duration::from_millis(100));
    let done = count.load(Ordering::Relaxed);
    assert!((1..=3).contains(&done), "{done}");
}

#[test]
fn an_upload_that_ends_after_its_capture_was_deleted_does_not_bring_it_back() {
    let folder = Folder::new();
    let history = folder.history();
    let saved = history.save_capture(b"picture", "png", 8, 8).unwrap();
    history.delete_for_good(&saved.path);
    assert!(!paths::exists(&saved.path));
    assert!(!history.update(Entry { upload_url: Some("https://example.com/a.png".into()), ..Entry::clone(&saved) }));
    history.flush().unwrap();
    history.load().unwrap();
    assert!(history.entries().is_empty());
}

#[test]
fn an_edited_capture_moves_to_the_front_without_its_upload() {
    let folder = Folder::new();
    let (first, second, video) = (folder.file("first.png", "1"), folder.file("second.png", "2"), folder.file("a.mp4", "3"));
    let history = folder.history();
    for path in [&first, &second] {
        history.update(Entry { upload_url: Some("https://example.com".into()), ..Entry::clone(&track(&history, path)) });
    }
    let recording = history.track_recording(&video).unwrap();
    history.update(Entry { upload_url: Some("https://example.com".into()), ..Entry::clone(&recording) });
    history.track(&first, 7, 8, Kind::Image, Some("editor")).unwrap();
    history.track_recording(&video).unwrap();
    let entries = history.entries();
    assert_eq!(paths_of(&entries), [&video, &first, &second]);
    assert_eq!(entries.iter().map(|entry| entry.upload_url.is_some()).collect::<Vec<_>>(), [false, false, true]);
    assert_eq!((entries[1].width, entries[1].upload_provider.as_deref()), (7, Some("editor")));
    assert!(history.track(&folder.path("none.png"), 1, 1, Kind::Image, None).is_err());
}

#[test]
fn a_database_that_is_in_use_holds_up_no_capture() {
    let folder = Folder::new();
    let (first, second) = (folder.file("first.png", ""), folder.file("second.png", ""));
    let history = folder.history();
    let other = Connection::open(folder.database()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE;").unwrap();
    track(&history, &first);
    std::thread::scope(|scope| {
        let flush = scope.spawn(|| history.flush());
        std::thread::sleep(Duration::from_millis(200));
        track(&history, &second);
        assert_eq!(history.entries().len(), 2);
        assert!(!flush.is_finished());
        other.execute_batch("ROLLBACK;").unwrap();
        flush.join().unwrap().unwrap();
    });
    drop(history);
    assert_eq!(store::load(&folder.database(), "").unwrap().entries.len(), 2);
}

#[test]
fn what_could_not_be_written_is_written_the_next_time() {
    let folder = Folder::new();
    let (kept, deleted, late) = (folder.file("kept.png", ""), folder.file("deleted.png", ""), folder.file("late.png", ""));
    {
        let history = folder.history();
        track(&history, &deleted);
        track(&history, &kept);
        history.add_note(NoteKind::Color, "112233", "");
        sql(&folder.database(), "ALTER TABLE history_entries RENAME TO away;");
        assert!(history.flush().is_err());
        // Newer than what could not be written.
        std::fs::remove_file(&deleted).unwrap();
        history.prune_missing();
        history.track(&kept, 7, 7, Kind::Image, None).unwrap();
        track(&history, &late);
        sql(&folder.database(), "ALTER TABLE away RENAME TO history_entries;");
    }
    let saved = store::load(&folder.database(), "").unwrap();
    let mut found: Vec<_> = saved.entries.iter().map(|entry| (entry.path.clone(), entry.width)).collect();
    found.sort();
    assert_eq!(found, [(kept, 7), (late, 1)]);
    assert_eq!(value(&folder.database(), "SELECT count(*) FROM history_entries"), "2");
    assert_eq!(saved.notes[1][0].text, "112233");
}

#[test]
fn only_what_is_too_old_is_removed() {
    let folder = Folder::new();
    let (old, recent, other) = (folder.file("history/old.png", ""), folder.file("history/recent.png", ""), folder.file("history/other/keep.png", ""));
    let saved = folder.file("saved.png", "");
    folder.history();
    let notes = |kind: &str| Some(vec![note(&format!("old {kind}"), "", entry("", 8).captured_at), note(kind, "", entry("", 6).captured_at)]);
    let changes = Changes { written: vec![entry(&old, 8), entry(&recent, 6), entry(&saved, 8)], notes: [notes("text"), notes("color"), notes("code")], ..Changes::default() };
    store::write(&folder.database(), &changes).unwrap();
    {
        let history = folder.history();
        for keeps_all in [Retention::Always, Retention::ThirtyDays, Retention::from_number(4), Retention::from_number(99)] {
            history.prune(keeps_all, false);
            assert_eq!(history.entries().len(), 3);
        }
        history.prune(Retention::from_number(2), false);
        assert_eq!(paths_of(&history.entries()), [&recent]);
        assert_eq!(NoteKind::ALL.map(|kind| history.notes(kind)[0].text.clone()), ["text", "color", "code"]);
        assert_eq!(NoteKind::ALL.map(|kind| history.notes(kind).len()), [1; 3]);
    }
    assert_eq!([old, recent, other, saved].map(|path| paths::exists(&path)), [false, true, true, true]);
    assert_eq!(folder.history().entries().len(), 1);
}

#[test]
fn two_hundred_texts_are_kept_and_the_same_code_once() {
    let folder = Folder::new();
    {
        let history = folder.history();
        (0..205).for_each(|i| history.add_note(NoteKind::Text, &i.to_string(), ""));
        history.add_note(NoteKind::Code, "a", "QR_CODE");
        history.add_note(NoteKind::Code, "b", "QR_CODE");
        history.add_note(NoteKind::Code, "a", "qr_code");
        history.add_note(NoteKind::Code, " ", "");
    }
    let history = folder.history();
    let texts = history.notes(NoteKind::Text);
    assert_eq!((texts.len(), texts[0].text.as_str(), texts[199].text.as_str()), (200, "204", "5"));
    assert_eq!(history.notes(NoteKind::Code).iter().map(|note| note.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    history.clear_notes(NoteKind::Text);
    assert!(history.notes(NoteKind::Text).is_empty());
}

/// Overwrites one page of a table, or the start of the file.
fn damage(database: &Path, table: &str) {
    let connection = Connection::open(database).unwrap();
    connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    let size = connection.query_row("PRAGMA page_size;", [], |row| store::number(row, 0)).unwrap() as usize;
    let mut page = 1;
    if table != "sqlite_master" {
        page = connection.query_row("SELECT rootpage FROM sqlite_master WHERE name = ?1;", [table], |row| store::number(row, 0)).unwrap() as usize;
    }
    drop(connection);
    let mut bytes = std::fs::read(database).unwrap();
    if table == "history_entries" {
        // A page in the middle of the list: the root of it names the others.
        let root = &bytes[(page - 1) * size..page * size];
        assert_eq!(root[0], 5); // it has pages below it
        let cell = usize::from(root[20]) << 8 | usize::from(root[21]);
        page = u32::from_be_bytes(root[cell..cell + 4].try_into().unwrap()) as usize;
    }
    bytes[(page - 1) * size..page * size].fill(0xAB);
    std::fs::write(database, bytes).unwrap();
}

#[test]
fn a_damaged_database_is_repaired_and_the_rest_is_kept() {
    const COUNT: usize = 300;
    // The list itself, only the text for the search, and nothing that can be read.
    for (table, loses) in [("history_entries", true), ("image_search_records", false), ("image_search_fts_data", false), ("sqlite_master", true)] {
        let folder = Folder::new();
        let open_index = || SearchIndex::new(folder.database(), "engine", Box::new(|_| {}));
        {
            let history = folder.history();
            for i in 0..COUNT {
                track(&history, &folder.file(&format!("pictures/number {i:04} with a long name {}.png", "x".repeat(60)), ""));
            }
            history.add_note(NoteKind::Color, "112233", "");
            history.flush().unwrap();
            let index = open_index();
            index.load(None).unwrap();
            for (i, entry) in history.entries().iter().take(60).enumerate() {
                let words: Vec<_> = (0..200).map(|word| format!("word{i}{word}")).collect();
                index.save_reading(&entry.path, "", Ok(&words.join(" ")), SystemTime::now()).unwrap();
            }
        }
        damage(&folder.database(), table);

        let history = folder.history();
        let index = open_index();
        if let Err(error) = index.load(None).and_then(|()| index.search(&history.entries(), "word", ALL, false)) {
            assert!(error.is_damage(), "{table}: {error}");
            history.repair().unwrap();
            index.load(None).unwrap();
        }
        let left = history.entries().len();
        match table {
            "history_entries" => assert!((COUNT / 2..COUNT).contains(&left), "{left}"),
            _ => assert_eq!(left, if loses { 0 } else { COUNT }, "{table}"),
        }
        assert_eq!(history.notes(NoteKind::Color).len(), usize::from(table != "sqlite_master"));
        assert_eq!(names(&folder.path("pictures")).len(), COUNT);
        assert_eq!(folder.0.join("history/history.damaged.db").exists(), loses, "{table}");

        // And it works as before.
        track(&history, &folder.file("new.png", ""));
        history.flush().unwrap();
        assert_eq!(value(&folder.database(), "PRAGMA integrity_check;"), "ok");
    }
}

#[cfg(windows)]
#[test]
fn a_repair_waits_for_a_program_that_reads_the_file() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    folder.file("history/history.db", &"this is no database".repeat(200));
    let held = std::fs::File::options().read(true).share_mode(3).open(folder.database()).unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(held);
    });
    let history = folder.history();
    other.join().unwrap();
    track(&history, &folder.file("new.png", ""));
    history.flush().unwrap();
    assert_eq!(value(&folder.database(), "SELECT count(*) FROM history_entries"), "1");
}

#[test]
fn damage_found_while_running_is_repaired_the_next_time() {
    let folder = Folder::new();
    track(&folder.history(), &folder.file("one.png", ""));
    let database = folder.database();
    repair::repair_next_time(&database, &std::io::Error::other("busy").into());
    assert!(!repair::is_needed(&database));
    let malformed = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(11), None);
    repair::repair_next_time(&database, &malformed.into());
    assert!(folder.0.join("history/history.db.damaged").exists());

    let history = folder.history();
    assert!(!repair::is_needed(&database));
    assert_eq!(history.entries().len(), 1);
    assert_eq!(names(&folder.path("history")).iter().filter(|name| name.contains("damaged") || name.contains("repaired")).count(), 0);
}

#[test]
fn a_repair_that_was_interrupted_is_finished() {
    // Before the repaired database was put in place, with and without the file that asks for a repair.
    for marked in [false, true] {
        for running in [false, true] {
            let folder = Folder::new();
            let (one, two) = (folder.file("one.png", ""), folder.file("two.png", ""));
            let database = folder.database();
            track(&folder.history(), &one);
            let interrupt = || {
                std::fs::rename(&database, folder.0.join("history/history.db.repaired")).unwrap();
                folder.file("history/history.damaged.db", "what could not be read");
                if marked {
                    folder.file("history/history.db.damaged", "");
                }
            };
            if running {
                let history = folder.history();
                interrupt();
                track(&history, &two);
                history.flush().unwrap();
            } else {
                interrupt();
            }
            assert_eq!(folder.history().entries().len(), 1 + usize::from(running), "{marked} {running}");
            assert!(folder.0.join("history/history.damaged.db").exists());
            assert!(!repair::is_needed(&database));
        }
    }
}

#[test]
fn a_repair_that_leaves_out_a_row_keeps_the_old_database() {
    let folder = Folder::new();
    folder.history().add_note(NoteKind::Text, "whole", "");
    let database = folder.database();
    sql(&database, "DROP TABLE code_entries; CREATE TABLE code_entries(id INTEGER PRIMARY KEY, text TEXT, format TEXT, captured_at_ticks INTEGER); INSERT INTO code_entries VALUES(1, NULL, 'QR_CODE', 5), (2, 'code', 'QR_CODE', 6);");
    folder.file("history/history.db.damaged", "");
    let history = folder.history();
    assert_eq!((history.notes(NoteKind::Text).len(), history.notes(NoteKind::Code).len()), (1, 1));
    assert_eq!(value(&folder.0.join("history/history.damaged.db"), "SELECT count(*) FROM code_entries"), "2");
}

#[test]
fn a_second_repair_keeps_what_the_first_could_not_read() {
    let folder = Folder::new();
    folder.file("history/history.damaged.db", "the first one");
    for name in ["history.damaged-2.db", "history.damaged-3.db"] {
        folder.file("history/history.db", &"this is no database".repeat(200));
        folder.history();
        assert!(folder.0.join("history").join(name).exists(), "{name}");
    }
    assert_eq!(std::fs::read_to_string(folder.0.join("history/history.damaged.db")).unwrap(), "the first one");
    assert!(!repair::is_needed(&folder.database()));
    // One that leaves nothing out cleans up after itself, and only that.
    track(&folder.history(), &folder.file("one.png", ""));
    folder.file("history/history.db.damaged", "");
    assert_eq!(folder.history().entries().len(), 1);
    assert_eq!(names(&folder.path("history")).iter().filter(|name| name.contains("damaged")).count(), 3);
}

#[test]
fn a_repair_that_stopped_halfway_gives_the_changes_back() {
    let folder = Folder::new();
    track(&folder.history(), &folder.file("one.png", ""));
    let database = folder.database();
    // Written, but only in the changes beside the database.
    let other = Connection::open(&database).unwrap();
    other.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; INSERT INTO color_entries(hex, captured_at_ticks) VALUES('112233', 5);").unwrap();
    let (main, changes) = (std::fs::read(&database).unwrap(), std::fs::read(format!("{}-wal", database.display())).unwrap());
    drop(other);
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", database.display()));
    }
    std::fs::write(&database, main).unwrap();
    std::fs::write(folder.0.join("history/history.damaged.db-wal"), changes).unwrap();
    folder.file("history/history.db.damaged", "");
    assert_eq!(folder.history().notes(NoteKind::Color).len(), 1);
    assert!(!folder.0.join("history/history.damaged.db-wal").exists());
}

#[test]
fn a_deleted_picture_takes_its_drawings_along_and_no_others() {
    let folder = Folder::new();
    folder.file("drawings/other.drawing", "");
    let kept = |content: &str, ending: &str| format!("{}.{ending}", paths::hex(&sha2::Sha256::digest(content), true));
    let history = folder.history();
    for (content, has_drawings) in [("a picture", true), ("GIF", true), ("", true), ("GIF89a..........", false), ("\0\0\0\u{18}ftypmp42....", false)] {
        // A picture can have any name.
        let path = folder.file("a.mp4", content);
        for ending in ["drawing", "sticker"] {
            folder.file(&format!("drawings/{}", kept(content, ending)), "");
        }
        track(&history, &path);
        history.delete_for_good(&path);
        assert!(!paths::exists(&path));
        let left = names(&folder.path("drawings"));
        assert_eq!(left.contains(&kept(content, "drawing")), !has_drawings, "{content}");
        assert_eq!(left.contains(&kept(content, "sticker")), !has_drawings, "{content}");
        assert!(left.contains(&"other.drawing".into()));
    }
}

#[cfg(windows)]
#[test]
fn a_recording_in_use_is_waited_for() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    let path = folder.file("a.mp4", "");
    let gone = |path: &Path| std::fs::remove_file(path).map(|()| true);
    let reader = std::fs::File::options().read(true).share_mode(1).open(&path).unwrap();
    assert!(delete_recording(Path::new(&path), gone, Duration::ZERO).is_err());
    std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(reader);
        });
        delete_recording(Path::new(&path), gone, Duration::from_secs(20)).unwrap();
    });
    assert!(!paths::exists(&path));
    delete_recording(Path::new(&path), gone, Duration::ZERO).unwrap();
}

#[test]
fn the_fingerprint_changes_with_the_files() {
    let folder = Folder::new();
    let path = folder.file("a.png", "1");
    let history = folder.history();
    let empty = history.disk_fingerprint();
    track(&history, &path);
    let one = history.disk_fingerprint();
    assert_eq!(one, history.disk_fingerprint());
    folder.file("a.png", "22");
    let changed = history.disk_fingerprint();
    assert!(empty != one && one != changed);
}

#[test]
fn a_deleted_capture_takes_its_text_along() {
    let folder = Folder::new();
    let database = folder.0.join("index.db");
    store::create(&database).unwrap();
    assert_eq!(store::remove_search_text_without_capture(&database).unwrap(), 0); // image search was never used
    let index = index(&folder);
    store::write(&database, &Changes { written: vec![entry("kept.png", 0), entry("deleted.png", 0)], ..Changes::default() }).unwrap();
    for path in ["kept.png", "deleted.png", "old1.png", "old2.png"] {
        index.save_reading(path, "", Ok("text"), SystemTime::now()).unwrap();
    }
    assert_eq!(store::remove_search_text_without_capture(&database).unwrap(), 2);
    store::write(&database, &Changes { deleted: vec!["deleted.png".into()], ..Changes::default() }).unwrap();
    for table in ["image_search_records", "image_search_fts"] {
        assert_eq!(value(&database, &format!("SELECT group_concat(filePath) FROM {table}")), "kept.png");
    }
}

#[test]
fn an_index_of_an_earlier_version_keeps_its_text() {
    let base = "filePath TEXT PRIMARY KEY NOT NULL, fileName TEXT NOT NULL, ocrText TEXT NOT NULL, searchText TEXT NOT NULL,
        indexedAt TEXT NOT NULL, ocrState INTEGER NOT NULL, ocrRetryCount INTEGER NOT NULL, nextOcrRetryUtcTicks INTEGER NOT NULL";
    let last = "fileLengthBytes INTEGER NOT NULL DEFAULT 0, lastWriteTimeUtcTicks INTEGER NOT NULL DEFAULT 0, ocrLanguageTag TEXT NOT NULL DEFAULT '',
        ocrEngineId TEXT NOT NULL DEFAULT '', ocrCompleted INTEGER NOT NULL DEFAULT 0, lastError TEXT NOT NULL DEFAULT ''";
    // Version 3, and the first ones.
    for is_last in [true, false] {
        let folder = Folder::new();
        let path = folder.file("invoice.png", "picture");
        let old = folder.file("image_search_index.json", "{}");
        let database = folder.0.join("index.db");
        let columns = if is_last { format!("{base}, {last}") } else { base.to_owned() };
        sql(
            &database,
            &format!(
                "CREATE TABLE image_search_records ({columns});
                 CREATE VIRTUAL TABLE image_search_fts USING fts5(filePath UNINDEXED, fileName, ocrText, searchText, tokenize = 'unicode61');"
            ),
        );
        let connection = Connection::open(&database).unwrap();
        connection
            .execute(
                "INSERT INTO image_search_records(filePath, fileName, ocrText, searchText, indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks)
                 VALUES(?1, 'invoice', 'total amount due', 'invoice total amount due', '2026-12-01T10:00:00.0000000Z', 1, 0, 0);",
                [&path],
            )
            .unwrap();
        if is_last {
            let (size, written) = files::facts(&path).unwrap();
            connection
                .execute("UPDATE image_search_records SET fileLengthBytes = ?1, lastWriteTimeUtcTicks = ?2, ocrLanguageTag = 'en-US', ocrEngineId = 'engine', ocrCompleted = 1;", params![size as i64, written])
                .unwrap();
            connection
                .execute_batch("CREATE TABLE image_search_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL); INSERT INTO image_search_meta VALUES('schemaVersion', '3');")
                .unwrap();
        }
        drop(connection);

        let index = index(&folder);
        let entries = [Arc::new(entry(&path, 0))];
        let record = index.record(&path.to_uppercase()).unwrap();
        assert!(record.completed && record.has_text);
        assert_eq!(record.status(), "OCR ready");
        assert_eq!(index.to_read(&entries, "en-US", false, SystemTime::now()).len(), usize::from(!is_last));
        assert_eq!(index.text(&path).unwrap(), "total amount due");
        assert_eq!(index.search(&entries, "Amount", ALL, false).unwrap().len(), 1);
        assert_eq!(value(&database, "SELECT value FROM image_search_meta WHERE key = 'schemaVersion'"), "4");
        assert_eq!(value(&database, "SELECT count(*) FROM pragma_table_info('image_search_records') WHERE name = 'searchText'"), "0");
        assert!(!paths::exists(&old));
    }
}

#[test]
fn a_picture_that_is_read_again_is_in_the_index_once() {
    let folder = Folder::new();
    let index = index(&folder);
    for text in ["secret number", "nothing left"] {
        index.save_reading("one.png", "", Ok(text), SystemTime::now()).unwrap();
    }
    for table in ["image_search_records", "image_search_fts"] {
        assert_eq!(value(&folder.0.join("index.db"), &format!("SELECT group_concat(ocrText) FROM {table}")), "nothing left");
    }
}

#[test]
fn search_puts_the_best_first() {
    let folder = Folder::new();
    let index = index(&folder);
    // Newer pictures come first when nothing else decides.
    let all = ["a.png", "b.png", "c.png", "learn.png"].map(|name| Arc::new(entry(name, if name == "a.png" { 0 } else { 1 })));
    let [misread, right, _, named] = &all;
    for (entry, text) in all.iter().zip(["leam rnore", "learn more", "lemon mare", ""]) {
        index.save_reading(&entry.path, "", Ok(text), SystemTime::now()).unwrap();
    }
    let search = |query: &str, sources, exact| index.search(&all, query, sources, exact).unwrap();
    let text = Sources { name: false, text: true };
    assert_eq!(search("learn", text, false), [right.clone(), misread.clone()]);
    assert_eq!(search("LEARN!", ALL, false), [named.clone(), right.clone(), misread.clone()]);
    assert_eq!(search("learn", ALL, true), [named.clone(), right.clone()]);
    // Not next to each other in this order in either, so the newer one is first.
    assert_eq!(search("more learn", text, false), [misread.clone(), right.clone()]);
    assert!(search("nothing", ALL, false).is_empty());
    assert_eq!(search(" ! ", ALL, false).len(), 4);
    assert_eq!(search("learn", Sources { name: false, text: false }, false)[0], *misread);
    assert_eq!(index.search(&all[..1], "learn", ALL, false).unwrap(), all[..1]);
    index.trim_memory();
    assert_eq!(search("learn", text, false).len(), 2);
}

#[test]
fn readings_of_another_engine_are_noticed_without_loading_the_index() {
    let folder = Folder::new();
    let database = folder.0.join("index.db");
    let older = |engine| SearchIndex::has_older_readings(&database, engine).unwrap();
    assert!(!older("engine")); // no history yet
    index(&folder).save_reading("one.png", "", Ok(""), SystemTime::now()).unwrap();
    assert!(!older("engine"));
    assert!(older("newer"));
}

#[test]
fn a_reading_that_failed_is_tried_again_later_and_not_forever() {
    let folder = Folder::new();
    let index = index(&folder);
    let entries = [Arc::new(entry(&folder.file("a.png", ""), 0))];
    let mut time = SystemTime::now();
    let waits = |time| index.to_read(&entries, "", false, time).is_empty();
    assert!(!waits(time));
    for minutes in [2, 10, 30] {
        index.save_reading(&entries[0].path, "", Err("no luck"), time).unwrap();
        assert_eq!(index.record(&entries[0].path).unwrap().status(), "OCR error");
        assert!(waits(time + Duration::from_secs(minutes * 60 - 1)));
        time += Duration::from_secs(minutes * 60 + 1);
        assert!(!waits(time));
        // The tries are counted in the database.
        index.load(None).unwrap();
    }
    index.save_reading(&entries[0].path, "", Err("no luck"), time).unwrap();
    assert_eq!(index.record(&entries[0].path).unwrap().state, ReadState::Failed);
    assert!(waits(time + Duration::from_secs(86_400)));
    index.save_reading(&entries[0].path, "", Ok(" "), time).unwrap();
    let record = index.record(&entries[0].path).unwrap();
    assert_eq!((record.status(), record.tries, record.next_try), ("No text", 0, 0));
}

#[test]
fn after_a_capture_only_new_and_recent_pictures_are_looked_at() {
    let folder = Folder::new();
    let index = index(&folder);
    let all: Vec<_> = (0..60).map(|i| Arc::new(Entry { captured_at: Moment::local(SystemTime::now() - Duration::from_secs(i)), ..entry(&folder.file(&format!("{i}.png"), "1"), 0) })).collect();
    for (i, entry) in all.iter().enumerate().filter(|(i, _)| *i != 40) {
        index.save_reading(&entry.path, if i == 41 { "de" } else { "en-US" }, Ok("text"), SystemTime::now()).unwrap();
    }
    let read = |only_changed| paths_of(&index.to_read(&all, "en-us", only_changed, SystemTime::now())).into_iter().map(|path| paths::stem(path).to_owned()).collect::<Vec<_>>();
    assert_eq!(read(true), ["40", "41"]);
    // Edited pictures move to the front, so another one that was changed is only seen when all are looked at.
    folder.file("3.png", "22");
    folder.file("50.png", "22");
    assert_eq!(read(true), ["3", "40", "41"]);
    assert_eq!(read(false), ["3", "40", "41", "50"]);
}

#[test]
fn forgetting_leaves_pictures_that_are_not_there() {
    let folder = Folder::new();
    let index = index(&folder);
    let entries = [Arc::new(entry(&folder.file("here.png", ""), 0)), Arc::new(entry("away.png", 0))];
    entries.iter().for_each(|entry| index.save_reading(&entry.path, "", Ok("text"), SystemTime::now()).unwrap());
    index.forget(&entries).unwrap();
    for table in ["image_search_records", "image_search_fts"] {
        assert_eq!(value(&folder.0.join("index.db"), &format!("SELECT group_concat(filePath) FROM {table}")), "away.png");
    }
    assert!(index.record(&entries[0].path).is_none());
}

#[test]
fn dates_of_files_are_kept_as_dotnet_does() {
    let folder = Folder::new();
    let before = utc_ticks(SystemTime::now()) - whole_days(1);
    let tracked = track(&folder.history(), &folder.file("a.png", ""));
    assert!(tracked.captured_at.0 < 0, "a local time has the highest bit");
    assert!(tracked.captured_at.utc_ticks(0) > before);
}
