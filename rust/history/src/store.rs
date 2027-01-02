//! The tables of the captures, texts, colors and codes.

use crate::entry::{is_supported, kind_for_path, Entry, Kind, Note, NoteKind};
use crate::files::CaptureFiles;
use crate::moment::Moment;
use crate::Error;
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

const ENTRY_COLUMNS: &str = "file_path, file_name, captured_at_ticks, width, height, file_size_bytes, kind, upload_url, upload_provider, upload_error";

pub(crate) struct Loaded {
    pub entries: Vec<Entry>,
    /// In the order of `NoteKind::ALL`.
    pub notes: [Vec<Note>; 3],
    /// Whose file was deleted.
    pub gone: Vec<String>,
    /// Whose kind was wrong.
    pub corrected: Vec<Entry>,
}

/// What is new since the last time.
#[derive(Default)]
pub(crate) struct Changes {
    /// All of them, when the whole list changed.
    pub all: Option<Vec<Entry>>,
    pub written: Vec<Entry>,
    pub deleted: Vec<String>,
    pub notes: [Option<Vec<Note>>; 3],
}

pub(crate) fn open(database: &Path) -> Result<Connection, Error> {
    let connection = Connection::open(database)?;
    // As long as the C# app waits.
    connection.busy_timeout(Duration::from_secs(30))?;
    connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA secure_delete=ON;")?;
    Ok(connection)
}

/// Waits for others that write now, and not in the middle of it.
pub(crate) fn begin(connection: &mut Connection) -> Result<Transaction<'_>, Error> {
    Ok(connection.transaction_with_behavior(TransactionBehavior::Immediate)?)
}

pub(crate) fn columns(connection: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare(&format!("PRAGMA table_info({table});"))?;
    let names = statement.query_map([], |row| row.get(1))?.collect();
    names
}

// SQLite keeps what it is given, whatever the type of the column, and .NET reads it as the type it wants.
pub(crate) fn text(row: &Row, at: usize) -> rusqlite::Result<String> {
    Ok(optional_text(row, at)?.unwrap_or_default())
}

fn optional_text(row: &Row, at: usize) -> rusqlite::Result<Option<String>> {
    Ok(match row.get_ref(at)? {
        ValueRef::Null => None,
        ValueRef::Integer(number) => Some(number.to_string()),
        ValueRef::Real(number) => Some(number.to_string()),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
    })
}

pub(crate) fn number(row: &Row, at: usize) -> rusqlite::Result<i64> {
    Ok(match row.get_ref(at)? {
        ValueRef::Integer(number) => number,
        ValueRef::Real(number) => number as i64,
        _ => text(row, at)?.trim().parse().unwrap_or(0),
    })
}

pub(crate) fn create(database: &Path) -> Result<(), Error> {
    let connection = open(database)?;
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS history_entries (
            file_path TEXT PRIMARY KEY,
            file_name TEXT NOT NULL,
            captured_at_ticks INTEGER NOT NULL,
            width INTEGER NOT NULL,
            height INTEGER NOT NULL,
            file_size_bytes INTEGER NOT NULL,
            kind INTEGER NOT NULL,
            upload_url TEXT NULL,
            upload_provider TEXT NULL,
            upload_error TEXT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_history_entries_kind_captured_at
            ON history_entries(kind, captured_at_ticks DESC);
        CREATE INDEX IF NOT EXISTS idx_history_entries_upload_provider
            ON history_entries(upload_provider);

        CREATE TABLE IF NOT EXISTS ocr_entries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            captured_at_ticks INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_ocr_entries_captured_at
            ON ocr_entries(captured_at_ticks DESC);

        CREATE TABLE IF NOT EXISTS color_entries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            hex TEXT NOT NULL,
            captured_at_ticks INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_color_entries_captured_at
            ON color_entries(captured_at_ticks DESC);

        CREATE TABLE IF NOT EXISTS code_entries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            format TEXT NOT NULL,
            captured_at_ticks INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_code_entries_captured_at
            ON code_entries(captured_at_ticks DESC);",
    )?;
    if !columns(&connection, "history_entries")?.iter().any(|name| name.eq_ignore_ascii_case("upload_error")) {
        connection.execute_batch("ALTER TABLE history_entries ADD COLUMN upload_error TEXT NULL;")?;
    }
    Ok(())
}

pub(crate) fn load(database: &Path, stickers: &str) -> Result<Loaded, Error> {
    let connection = open(database)?;
    let mut statement = connection.prepare(&format!("SELECT {ENTRY_COLUMNS} FROM history_entries ORDER BY captured_at_ticks DESC;"))?;
    let saved = statement
        .query_map([], |row| {
            Ok(Entry {
                path: text(row, 0)?,
                file_name: text(row, 1)?,
                captured_at: Moment(number(row, 2)?),
                width: number(row, 3)? as i32,
                height: number(row, 4)? as i32,
                size: number(row, 5)?,
                kind: Kind::from_number(number(row, 6)? as i32),
                upload_url: optional_text(row, 7)?,
                upload_provider: optional_text(row, 8)?,
                upload_error: optional_text(row, 9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut loaded = Loaded { entries: vec![], notes: Default::default(), gone: vec![], corrected: vec![] };
    let mut files = CaptureFiles::new(saved.iter().map(|entry| entry.path.as_str()));
    loaded.entries.reserve(saved.len());
    for mut entry in saved {
        if files.is_deleted(&entry.path) || !is_supported(&entry.path) {
            loaded.gone.push(entry.path);
            continue;
        }
        let kind = kind_for_path(&entry.path, entry.kind, stickers);
        if entry.kind != kind {
            entry.kind = kind;
            loaded.corrected.push(entry.clone());
        }
        loaded.entries.push(entry);
    }

    for (kind, notes) in NoteKind::ALL.into_iter().zip(&mut loaded.notes) {
        let (table, value) = kind.table();
        let format = if kind == NoteKind::Code { "format" } else { "''" };
        let mut statement = connection.prepare(&format!("SELECT id, {value}, {format}, captured_at_ticks FROM {table} ORDER BY captured_at_ticks DESC;"))?;
        *notes = statement
            .query_map([], |row| Ok(Note { id: Some(number(row, 0)?), text: text(row, 1)?, format: text(row, 2)?, captured_at: Moment(number(row, 3)?) }))?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(loaded)
}

/// All of it or nothing. Rows that stay are changed and not made again, for columns of later versions.
pub(crate) fn write(database: &Path, changes: &Changes) -> Result<(), Error> {
    let mut connection = open(database)?;
    let transaction = begin(&mut connection)?;
    let mut deleted = changes.deleted.clone();
    if let Some(all) = &changes.all {
        let kept: HashSet<_> = all.iter().map(|entry| entry.path.as_str()).collect();
        let mut statement = transaction.prepare("SELECT file_path FROM history_entries;")?;
        let paths = statement.query_map([], |row| text(row, 0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        deleted = paths.into_iter().filter(|path| !kept.contains(path.as_str())).collect();
    }
    {
        let mut delete = transaction.prepare("DELETE FROM history_entries WHERE file_path = ?1;")?;
        for path in &deleted {
            delete.execute([path])?;
        }
        let mut write = transaction.prepare(&format!(
            "INSERT INTO history_entries({ENTRY_COLUMNS}) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(file_path) DO UPDATE SET
                file_name = excluded.file_name,
                captured_at_ticks = excluded.captured_at_ticks,
                width = excluded.width,
                height = excluded.height,
                file_size_bytes = excluded.file_size_bytes,
                kind = excluded.kind,
                upload_url = excluded.upload_url,
                upload_provider = excluded.upload_provider,
                upload_error = excluded.upload_error;"
        ))?;
        for e in changes.all.as_ref().unwrap_or(&changes.written) {
            write.execute(params![e.path, e.file_name, e.captured_at.0, e.width, e.height, e.size, e.kind.number(), e.upload_url, e.upload_provider, e.upload_error])?;
        }
    }
    if changes.all.is_some() || !deleted.is_empty() {
        remove_search_text(&transaction)?;
    }
    for (kind, notes) in NoteKind::ALL.into_iter().zip(&changes.notes) {
        if let Some(notes) = notes {
            write_notes(&transaction, kind, notes)?;
        }
    }
    Ok(transaction.commit()?)
}

fn write_notes(transaction: &Transaction, kind: NoteKind, notes: &[Note]) -> Result<(), Error> {
    let (table, value) = kind.table();
    let kept: HashSet<_> = notes.iter().filter_map(|note| note.id).collect();
    let ids = transaction.prepare(&format!("SELECT id FROM {table};"))?.query_map([], |row| row.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut delete = transaction.prepare(&format!("DELETE FROM {table} WHERE id = ?1;"))?;
    for id in ids.iter().filter(|id| !kept.contains(id)) {
        delete.execute([id])?;
    }
    // Those written since loading have no id here, so they are made again each time.
    let code = kind == NoteKind::Code;
    let mut write = transaction.prepare(&format!(
        "INSERT INTO {table}(id, {value}, captured_at_ticks{}) VALUES(?1, ?2, ?3{})
         ON CONFLICT(id) DO UPDATE SET {value} = excluded.{value}, captured_at_ticks = excluded.captured_at_ticks{};",
        if code { ", format" } else { "" },
        if code { ", ?4" } else { "" },
        if code { ", format = excluded.format" } else { "" },
    ))?;
    for note in notes {
        if code {
            write.execute(params![note.id, note.text, note.captured_at.0, note.format])?;
        } else {
            write.execute(params![note.id, note.text, note.captured_at.0])?;
        }
    }
    Ok(())
}

/// Removes the text that was read from captures that are not in history any more, and says how many there were.
pub(crate) fn remove_search_text_without_capture(database: &Path) -> Result<usize, Error> {
    let mut connection = open(database)?;
    let transaction = begin(&mut connection)?;
    let removed = remove_search_text(&transaction)?;
    transaction.commit()?;
    Ok(removed)
}

fn remove_search_text(transaction: &Transaction) -> rusqlite::Result<usize> {
    // Image search makes its tables when it is first used.
    let tables: i64 = transaction.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('image_search_records', 'image_search_fts');", [], |row| row.get(0))?;
    if tables < 2 {
        return Ok(0);
    }
    const GONE: &str = "filePath NOT IN (SELECT file_path FROM history_entries)";
    let gone = transaction
        .prepare(&format!("SELECT rowid, filePath FROM image_search_records WHERE {GONE};"))?
        .query_map([], |row| Ok((row.get(0)?, text(row, 1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    if gone.is_empty() {
        return Ok(0);
    }
    for (row, path) in &gone {
        if !remove_from_text_index(transaction, *row, path)? {
            transaction.execute(&format!("DELETE FROM image_search_fts WHERE {GONE};"), [])?;
            break;
        }
    }
    transaction.execute(&format!("DELETE FROM image_search_records WHERE {GONE};"), [])
}

/// The text index has no key for the path, so looking for one reads all of it. What this app writes has the same row
/// there as in the records. False when something else is in that row: then it has to be looked for.
pub(crate) fn remove_from_text_index(transaction: &Transaction, row: i64, path: &str) -> rusqlite::Result<bool> {
    let found = transaction.prepare_cached("SELECT filePath FROM image_search_fts WHERE rowid = ?1;")?.query_row([row], |row| text(row, 0)).optional()?;
    if found.as_deref() != Some(path) {
        return Ok(false);
    }
    transaction.prepare_cached("DELETE FROM image_search_fts WHERE rowid = ?1;")?.execute([row])?;
    Ok(true)
}
