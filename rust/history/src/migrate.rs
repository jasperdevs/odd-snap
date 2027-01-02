//! Takes over what earlier versions kept: lists in JSON, and folders under other names.

use crate::entry::{is_supported, kind_for_path, Entry, Kind, Note, NoteKind};
use crate::history::created;
use crate::moment::{Moment, Now};
use crate::paths::{self, key};
use crate::{store, Error, Log};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) struct Source {
    pub folder: PathBuf,
    /// Whether everything in it moves to the folder of today. Its database is read then, too.
    pub is_earlier: bool,
}

pub(crate) struct Plan {
    pub entries: Vec<Entry>,
    pub notes: [Vec<Note>; 3],
    moved: Vec<(PathBuf, PathBuf)>,
    finished: Vec<PathBuf>,
}

impl Plan {
    /// Whether anything was found. If so, it has to be saved before `commit`.
    pub fn found_any(&self) -> bool {
        !self.moved.is_empty() || !self.finished.is_empty()
    }

    /// Everything is saved, so the old lists are put aside.
    pub fn commit(self, log: &Log) {
        for path in &self.finished {
            let mut aside = path.as_os_str().to_owned();
            aside.push(".migrated");
            if path.exists() {
                if let Err(error) = std::fs::rename(path, aside) {
                    log(&format!("history.migrate.retire: {}: {error}", path.display()));
                }
            }
        }
    }

    /// Everything goes back to where it was, for the next try.
    pub fn roll_back(self, log: &Log) {
        for (from, to) in self.moved.iter().rev() {
            if !to.exists() || from.exists() {
                continue;
            }
            if let Err(error) = move_file(to, from) {
                log(&format!("history.migrate.rollback: {}: {error}", from.display()));
            }
        }
    }
}

#[derive(Default)]
struct Found {
    /// In the order they were found, and where.
    entries: Vec<(String, Entry)>,
    places: HashMap<String, usize>,
    notes: [Vec<Note>; 3],
    finished: Vec<PathBuf>,
}

impl Found {
    fn add(&mut self, path: String, mut entry: Entry, replace: bool) {
        entry.path.clone_from(&path);
        entry.file_name = paths::file_name(&path).to_owned();
        match self.places.get(&key(&path)) {
            Some(at) if replace => self.entries[*at].1 = entry,
            Some(_) => {}
            None => {
                self.places.insert(key(&path), self.entries.len());
                self.entries.push((path, entry));
            }
        }
    }
}

/// Moves the files right away. When this fails, they are back where they were.
pub(crate) fn prepare(entries: Vec<Entry>, notes: [Vec<Note>; 3], folder: &Path, sources: &[Source], now: Now, log: &Log) -> Result<Plan, Error> {
    let stickers = folder.join("stickers");
    let mut found = Found::default();
    for source in sources {
        read_source(source, &paths::text(&stickers), &mut found, log);
    }
    let mut plan = Plan { entries, notes, moved: vec![], finished: std::mem::take(&mut found.finished) };
    let earlier: Vec<_> = sources.iter().filter(|source| source.is_earlier).map(|source| source.folder.as_path()).collect();
    // Nothing from an earlier version, as at nearly every start.
    if found.entries.is_empty() && plan.finished.is_empty() && !earlier.iter().any(|folder| folder.is_dir()) {
        return Ok(plan);
    }
    if let Err(error) = merge(&mut plan, found, folder, &stickers, &earlier, now) {
        plan.roll_back(log);
        return Err(error.into());
    }
    Ok(plan)
}

fn merge(plan: &mut Plan, mut found: Found, folder: &Path, stickers: &Path, earlier: &[&Path], now: Now) -> std::io::Result<()> {
    let within = |path: &str| earlier.iter().copied().find(|folder| !path.trim().is_empty() && paths::is_within(path, &paths::text(folder)));

    // What is in the database already is newer than what was found.
    let mut entries = Vec::with_capacity(plan.entries.len());
    for entry in std::mem::take(&mut plan.entries) {
        if within(&entry.path).is_some() {
            found.add(paths::full(&entry.path).unwrap_or_else(|| entry.path.clone()), entry, true);
        } else {
            entries.push(entry);
        }
    }
    let mut known: HashSet<_> = entries.iter().filter_map(|entry| paths::full(&entry.path)).map(|path| key(&path)).collect();
    let mut add = |entry: Entry| {
        if known.insert(key(&entry.path)) {
            entries.push(entry);
        }
    };

    let ticks = |entry: &Entry| entry.captured_at.utc_ticks(now.offset_minutes);
    found.entries.sort_by_key(|(_, entry)| ticks(entry));
    for (path, entry) in found.entries {
        if !paths::exists(&path) {
            continue;
        }
        let place = match within(&path) {
            Some(from) => move_capture(&path, entry.kind, from, folder, stickers, &mut plan.moved)?,
            None => path,
        };
        add(describe(&place, Some(entry), stickers)?);
    }

    // And those that were in no list. What was in one is not here any more.
    for from in earlier.iter().filter(|folder| folder.is_dir()) {
        let mut captures = vec![];
        find_captures(from, &mut captures)?;
        for path in captures {
            let kind = kind_for_path(&path, Kind::Image, &paths::text(&from.join("stickers")));
            let place = move_capture(&path, kind, from, folder, stickers, &mut plan.moved)?;
            add(describe(&place, None, stickers)?);
        }
    }

    entries.sort_by_key(|entry| std::cmp::Reverse(ticks(entry)));
    plan.entries = entries;
    for (notes, found) in plan.notes.iter_mut().zip(found.notes) {
        notes.extend(found);
        let mut seen = HashSet::new();
        notes.retain(|note| seen.insert((note.text.clone(), note.format.clone(), note.captured_at.utc_ticks(now.offset_minutes))));
        notes.sort_by_key(|note| std::cmp::Reverse(note.captured_at.utc_ticks(now.offset_minutes)));
    }
    Ok(())
}

fn read_source(source: &Source, stickers: &str, found: &mut Found, log: &Log) {
    let folder = &source.folder;
    if !folder.is_dir() {
        return;
    }
    let database = folder.join("history.db");
    if source.is_earlier && database.exists() {
        match store::create(&database).and_then(|()| store::load(&database, stickers)) {
            Ok(loaded) => {
                for entry in loaded.entries {
                    if let Some(path) = find_file(folder, &entry) {
                        found.add(path, entry, true);
                    }
                }
                for (notes, more) in found.notes.iter_mut().zip(loaded.notes) {
                    // Their rows are in another database.
                    notes.extend(more.into_iter().map(|note| Note { id: None, ..note }));
                }
                found.finished.push(database);
                found.finished.extend(["history.db-wal", "history.db-shm"].map(|name| folder.join(name)).into_iter().filter(|path| path.exists()));
            }
            Err(error) => log(&format!("history.migrate.database: {}: {error}", database.display())),
        }
    }

    for entry in read_list(folder.join("index.json"), read_entry, found, log) {
        if let Some(path) = find_file(folder, &entry) {
            found.add(path, entry, false);
        }
    }
    for (kind, name) in NoteKind::ALL.into_iter().zip(["ocr_index.json", "color_index.json", "code_index.json"]) {
        let notes = read_list(folder.join(name), |fields| read_note(kind, fields), found, log);
        found.notes[kind as usize].extend(notes);
    }
}

fn find_file(folder: &Path, entry: &Entry) -> Option<String> {
    if !entry.path.trim().is_empty() && paths::exists(&entry.path) {
        return paths::full(&entry.path);
    }
    if entry.file_name.trim().is_empty() {
        return None;
    }
    let folder = if entry.kind == Kind::Sticker { folder.join("stickers") } else { folder.to_owned() };
    let path = paths::text(&folder.join(paths::file_name(&entry.file_name)));
    paths::exists(&path).then(|| paths::full(&path))?
}

/// All of the list, or nothing when anything in it is wrong: then the file stays.
fn read_list<T>(path: PathBuf, read: impl Fn(&Map<String, Value>) -> Option<T>, found: &mut Found, log: &Log) -> Vec<T> {
    if !path.exists() {
        return vec![];
    }
    let list = std::fs::read(&path).map_err(|error| error.to_string()).and_then(|bytes| {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        match serde_json::from_str(&String::from_utf8_lossy(bytes)).map_err(|error| error.to_string())? {
            Value::Null => Ok(vec![]),
            Value::Array(items) => items.iter().map(|item| read(item.as_object()?)).collect::<Option<_>>().ok_or("not what was expected".into()),
            _ => Err("not a list".into()),
        }
    });
    match list {
        Ok(list) => {
            found.finished.push(path);
            list
        }
        Err(error) => {
            log(&format!("history.migrate.json: {}: {error}", path.display()));
            vec![]
        }
    }
}

// What is missing has its usual value, and what has another type is wrong.
fn text(fields: &Map<String, Value>, name: &str) -> Option<Option<String>> {
    match fields.get(name) {
        None | Some(Value::Null) => Some(None),
        Some(value) => Some(Some(value.as_str()?.to_owned())),
    }
}

fn number(fields: &Map<String, Value>, name: &str) -> Option<i64> {
    fields.get(name).map_or(Some(0), Value::as_i64)
}

fn moment(fields: &Map<String, Value>) -> Option<Moment> {
    fields.get("CapturedAt").map_or(Some(Moment(0)), |value| Moment::parse(value.as_str()?))
}

fn read_entry(fields: &Map<String, Value>) -> Option<Entry> {
    Some(Entry {
        file_name: text(fields, "FileName")?.unwrap_or_default(),
        path: text(fields, "FilePath")?.unwrap_or_default(),
        captured_at: moment(fields)?,
        width: number(fields, "Width")?.try_into().ok()?,
        height: number(fields, "Height")?.try_into().ok()?,
        size: number(fields, "FileSizeBytes")?,
        kind: Kind::from_number(number(fields, "Kind")?.try_into().ok()?),
        upload_url: text(fields, "UploadUrl")?,
        upload_provider: text(fields, "UploadProvider")?,
        upload_error: text(fields, "UploadError")?,
    })
}

fn read_note(kind: NoteKind, fields: &Map<String, Value>) -> Option<Note> {
    let value = if kind == NoteKind::Color { "Hex" } else { "Text" };
    let format = if kind == NoteKind::Code { text(fields, "Format")?.unwrap_or_default() } else { String::new() };
    Some(Note { text: text(fields, value)?.unwrap_or_default(), format, captured_at: moment(fields)?, id: None })
}

fn move_capture(path: &str, kind: Kind, from: &Path, folder: &Path, stickers: &Path, moved: &mut Vec<(PathBuf, PathBuf)>) -> std::io::Result<String> {
    let is_sticker = kind == Kind::Sticker || paths::is_within(path, &paths::text(&from.join("stickers")));
    let place = paths::available(&if is_sticker { stickers } else { folder }.join(paths::file_name(path)));
    move_file(Path::new(path), &place)?;
    moved.push((path.into(), place.clone()));
    let place = paths::text(&place);
    Ok(paths::full(&place).unwrap_or(place))
}

fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // To another drive.
    let result = std::fs::copy(from, to).and_then(|_| {
        // The date of the file is when it was captured, for one that is in no list.
        if let (Ok(file), Ok(old)) = (std::fs::File::options().write(true).open(to), std::fs::metadata(from)) {
            let _ = file.set_times(times(&old));
        }
        std::fs::remove_file(from)
    });
    if result.is_err() && from.exists() {
        let _ = std::fs::remove_file(to);
    }
    result
}

fn times(file: &std::fs::Metadata) -> std::fs::FileTimes {
    let mut times = std::fs::FileTimes::new();
    if let Ok(modified) = file.modified() {
        times = times.set_modified(modified);
    }
    #[cfg(windows)]
    if let Ok(created) = file.created() {
        times = std::os::windows::fs::FileTimesExt::set_created(times, created);
    }
    times
}

fn describe(path: &str, entry: Option<Entry>, stickers: &Path) -> std::io::Result<Entry> {
    let file = std::fs::metadata(path)?;
    let known = entry.as_ref();
    let kind = known.map(|e| e.kind).filter(|kind| !matches!(kind, Kind::Other(_))).unwrap_or(Kind::Image);
    Ok(Entry {
        file_name: paths::file_name(path).to_owned(),
        path: path.to_owned(),
        captured_at: known.map_or_else(|| created(&file), |e| e.captured_at),
        width: known.map_or(0, |e| e.width),
        height: known.map_or(0, |e| e.height),
        size: file.len() as i64,
        kind: kind_for_path(path, kind, &paths::text(stickers)),
        upload_url: known.and_then(|e| e.upload_url.clone()),
        upload_provider: known.and_then(|e| e.upload_provider.clone()),
        upload_error: known.and_then(|e| e.upload_error.clone()),
    })
}

/// Not the thumbnails, which are made again.
fn find_captures(folder: &Path, captures: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if ["cache", ".thumbs"].iter().any(|skipped| name.eq_ignore_ascii_case(skipped)) {
            continue;
        }
        let path = paths::text(&entry.path());
        if entry.file_type()?.is_dir() {
            find_captures(&entry.path(), captures)?;
        } else if is_supported(&path) && paths::exists(&path) {
            captures.push(paths::full(&path).unwrap_or(path));
        }
    }
    Ok(())
}
