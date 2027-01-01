//! Makes a damaged database again from everything in it that can still be read. The captures are files of their own and
//! are not touched. The text for the search is left out: it is read from the pictures again.

use crate::{store, Error};
use rusqlite::{Connection, ErrorCode, Transaction};
use std::path::{Path, PathBuf};

const MAX_ROWS_TO_TRY_ONE_BY_ONE: i64 = 100_000;
const TABLES: [&str; 4] = ["history_entries", "ocr_entries", "color_entries", "code_entries"];

pub(crate) fn is_damage(error: &rusqlite::Error) -> bool {
    matches!(error.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase))
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(end);
    path.into()
}

fn marker(database: &Path) -> PathBuf {
    with_end(database, ".damaged")
}

/// Damage found while OddSnap is running is repaired the next time history is loaded.
pub(crate) fn repair_next_time(database: &Path, error: &Error) {
    if error.is_damage() {
        let _ = std::fs::write(marker(database), "");
    }
}

pub(crate) fn is_needed(database: &Path) -> bool {
    marker(database).exists()
}

/// Puts the repaired database in place when that was interrupted, or a virus scanner held it. It is finished then: the
/// damaged one is only moved away after that. A new database in its place would lose everything.
pub(crate) fn finish(database: &Path) -> Result<(), Error> {
    let repaired = with_end(database, ".repaired");
    if !database.exists() && repaired.exists() {
        oddsnap_core::patient::rename(repaired, database)?;
        remove(&marker(database))?;
    }
    Ok(())
}

/// The first name that is free, because what an earlier repair could not read must stay. When only the changes of the
/// database have that name, a repair was interrupted before it moved the database itself, and they are put back.
fn place_for_damaged(database: &Path) -> std::io::Result<PathBuf> {
    for number in 1.. {
        let name = if number == 1 { "history.damaged.db".into() } else { format!("history.damaged-{number}.db") };
        let place = database.with_file_name(name);
        if place.exists() {
            continue;
        }
        if !with_end(database, "-wal").exists() {
            move_if_there(&place, database, "-wal")?;
        }
        if with_end(&place, "-wal").exists() {
            continue;
        }
        remove(&with_end(&place, "-shm"))?;
        return Ok(place);
    }
    unreachable!()
}

fn move_if_there(from: &Path, to: &Path, end: &str) -> std::io::Result<()> {
    let from = with_end(from, end);
    if from.exists() { oddsnap_core::patient::rename(from, with_end(to, end)) } else { Ok(()) }
}

/// Whether all of it could be read. If not, the damaged database is kept as `history.damaged.db`. This can be interrupted
/// at any point, and goes on the next time history is loaded.
pub(crate) fn run(database: &Path) -> Result<bool, Error> {
    std::fs::write(marker(database), "")?;
    let repaired = with_end(database, ".repaired");
    delete(&repaired)?;
    let damaged = place_for_damaged(database)?;
    store::create(&repaired)?;
    let mut complete = true;
    {
        let mut target = store::open(&repaired)?;
        for table in TABLES {
            let transaction = store::begin(&mut target)?;
            complete &= copy_table(database, &transaction, table);
            transaction.commit()?;
        }
        complete &= !has_other_tables(database);
        target.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    }

    // The new one must not be read together with the changes that belong to the damaged one.
    if let Err(error) = ["-wal", "-shm", ""].iter().try_for_each(|end| move_if_there(database, &damaged, end)) {
        if database.exists() && !damaged.exists() {
            let _ = move_if_there(&damaged, database, "-wal");
            let _ = remove(&with_end(&damaged, "-shm"));
        }
        return Err(error.into());
    }
    oddsnap_core::patient::rename(&repaired, database)?;
    delete(&repaired)?;
    if complete {
        delete(&damaged)?;
    }
    remove(&marker(database))?;
    Ok(complete)
}

/// Of a later version. They are not known here, so the old database is kept for them.
fn has_other_tables(database: &Path) -> bool {
    let count = || -> rusqlite::Result<i64> {
        Connection::open(database)?.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT IN ('history_entries', 'ocr_entries', 'color_entries', 'code_entries')
             AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND name NOT LIKE 'image\\_search\\_%' ESCAPE '\\';",
            [],
            |row| row.get(0),
        )
    };
    count().unwrap_or(0) > 0
}

/// From the first row until the damage, from the last row back to it, and then what is left in between.
fn copy_table(database: &Path, target: &Transaction, table: &str) -> bool {
    let copy = || -> rusqlite::Result<bool> {
        let source = Connection::open(database)?;
        let known = store::columns(target, table)?;
        let mut columns = store::columns(&source, table)?;
        columns.retain(|name| name != "id"); // that is the rowid
        for name in columns.iter().filter(|name| !known.contains(name)) {
            target.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {};", quoted(name)))?;
        }
        if columns.is_empty() {
            return Ok(false);
        }
        let names = columns.iter().map(|name| quoted(name)).collect::<Vec<_>>().join(", ");
        let mut insert = target.prepare(&format!("INSERT OR IGNORE INTO {table}(rowid, {names}) VALUES(?{});", ", ?".repeat(columns.len())))?;

        let mut copy = |which: &str| -> (bool, Option<i64>) {
            let mut last = None;
            let mut left_out = false;
            let mut rows = || -> rusqlite::Result<()> {
                let mut select = source.prepare(&format!("SELECT rowid, {names} FROM {table} NOT INDEXED WHERE 1 {which};"))?;
                let mut rows = select.query([])?;
                while let Some(row) = rows.next()? {
                    for i in 0..=columns.len() {
                        insert.raw_bind_parameter(i + 1, row.get_ref(i)?)?;
                    }
                    last = Some(row.get(0)?);
                    // A damaged row can miss what every row has. It is only in the old database then.
                    match insert.raw_execute() {
                        Err(error) if is_damage(&error) => return Err(error),
                        result => left_out |= !matches!(result, Ok(1)),
                    }
                }
                Ok(())
            };
            let complete = rows().is_ok();
            (complete && !left_out, last)
        };

        let (complete, last) = copy("ORDER BY rowid");
        if complete {
            return Ok(true);
        }
        let (_, first) = copy("ORDER BY rowid DESC");
        if let (Some(from), Some(to)) = (last, first) {
            if to.saturating_sub(from) <= MAX_ROWS_TO_TRY_ONE_BY_ONE {
                for id in from + 1..to {
                    copy(&format!("AND rowid = {id}"));
                }
            }
        }
        Ok(false)
    };
    copy().unwrap_or(false)
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn delete(database: &Path) -> std::io::Result<()> {
    ["", "-wal", "-shm"].iter().try_for_each(|end| remove(&with_end(database, end)))
}
