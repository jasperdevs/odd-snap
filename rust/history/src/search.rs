//! The text that was read from pictures, and finding them by it. Reading the text is up to the app.

use crate::entry::{Entry, Kind};
use crate::files::{facts, CaptureFiles};
use crate::matching::{index_query, normalize, phrase_query, score, KnownWord};
use crate::moment::{minutes, utc_ticks, Moment};
use crate::paths::{self, key};
use crate::store::{self, number, text};
use crate::{lock, repair, Error, Log};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const SCHEMA_VERSION: i64 = 4;
const MOST_TRIES: i64 = 4;
const RECENT_ENTRIES_TO_CHECK: usize = 32;

const CREATE_RECORDS: &str = "
    CREATE TABLE IF NOT EXISTS image_search_records (
        filePath TEXT PRIMARY KEY NOT NULL,
        fileName TEXT NOT NULL,
        ocrText TEXT NOT NULL,
        indexedAt TEXT NOT NULL,
        ocrState INTEGER NOT NULL,
        ocrRetryCount INTEGER NOT NULL,
        nextOcrRetryUtcTicks INTEGER NOT NULL,
        fileLengthBytes INTEGER NOT NULL DEFAULT 0,
        lastWriteTimeUtcTicks INTEGER NOT NULL DEFAULT 0,
        ocrLanguageTag TEXT NOT NULL DEFAULT '',
        ocrEngineId TEXT NOT NULL DEFAULT '',
        ocrCompleted INTEGER NOT NULL DEFAULT 0,
        lastError TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX IF NOT EXISTS idx_image_search_records_state_retry
        ON image_search_records(ocrState, nextOcrRetryUtcTicks);
    CREATE INDEX IF NOT EXISTS idx_image_search_records_indexed_at
        ON image_search_records(indexedAt DESC);";

const CREATE_INDEX: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS image_search_fts USING fts5(
        filePath UNINDEXED,
        fileName,
        ocrText,
        tokenize = 'unicode61'
    );";

const FILL_INDEX: &str = "
    INSERT INTO image_search_fts(filePath, fileName, ocrText)
        SELECT filePath, fileName, ocrText FROM image_search_records;";

/// Where to look for the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sources {
    pub name: bool,
    pub text: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadState {
    Pending,
    Read,
    /// Only written by earlier versions.
    NothingYet,
    Error,
    /// Not tried again.
    Failed,
    /// Of a later version.
    Other(i64),
}

impl ReadState {
    fn from_number(number: i64) -> Self {
        [Self::Pending, Self::Read, Self::NothingYet, Self::Error, Self::Failed].into_iter().find(|state| state.number() == number).unwrap_or(Self::Other(number))
    }

    fn number(self) -> i64 {
        match self {
            Self::Pending => 0,
            Self::Read => 1,
            Self::NothingYet => 2,
            Self::Error => 3,
            Self::Failed => 4,
            Self::Other(number) => number,
        }
    }
}

/// What is known about a picture. Its text stays in the database: with thousands of pictures it is tens of megabytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub path: String,
    /// Of the file when it was read, with the date in ticks.
    pub size: i64,
    pub written: i64,
    pub language: String,
    pub engine: String,
    pub completed: bool,
    pub state: ReadState,
    pub tries: i64,
    /// In ticks, or 0.
    pub next_try: i64,
    pub has_text: bool,
    pub read_at: Option<Moment>,
    pub last_error: String,
}

impl Record {
    /// For the cards in History, in English as the key of the translation.
    pub fn status(&self) -> &'static str {
        match self.state {
            ReadState::Pending => "Pending index",
            ReadState::Read if !self.has_text => "No text",
            ReadState::Read => "OCR ready",
            ReadState::NothingYet => "Indexing OCR",
            ReadState::Error => "OCR error",
            ReadState::Failed => "OCR failed",
            ReadState::Other(_) => "Indexed",
        }
    }

    /// Going by the index alone, not by the file. One that failed waits for its next try.
    fn needs_reading(&self, language: &str, engine: &str, now: i64) -> bool {
        if key(&self.language) != key(language) || key(&self.engine) != key(engine) {
            return true;
        }
        match self.state {
            ReadState::NothingYet | ReadState::Error => self.tries < MOST_TRIES && (self.next_try <= 0 || now >= self.next_try),
            ReadState::Read => !self.completed,
            _ => false,
        }
    }
}

#[derive(Default)]
struct State {
    records: HashMap<String, Record>,
    version: u64,
    words: Option<(u64, Arc<Vec<KnownWord>>)>,
}

pub struct SearchIndex {
    database: PathBuf,
    /// The text recognition of today, such as `winocr-v2`. What another one read is read again.
    engine: String,
    log: Log,
    state: Mutex<State>,
}

impl SearchIndex {
    /// `database` is that of [`crate::History`]. Call [`Self::load`] before anything else.
    pub fn new(database: PathBuf, engine: &str, log: Box<dyn Fn(&str) + Send + Sync>) -> Self {
        Self { database, engine: engine.to_owned(), log, state: Mutex::default() }
    }

    /// `earlier` is the history folder in AppData, where the index of the first versions was. It is made again, so
    /// that one is deleted.
    pub fn load(&self, earlier: Option<&Path>) -> Result<(), Error> {
        let mut state = lock(&self.state);
        if let Some(folder) = self.database.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut connection = store::open(&self.database)?;
        connection.execute_batch(&format!(
            "{CREATE_RECORDS}{CREATE_INDEX}
             CREATE TABLE IF NOT EXISTS image_search_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);"
        ))?;
        let version = connection
            .query_row("SELECT value FROM image_search_meta WHERE key = 'schemaVersion' LIMIT 1;", [], |row| number(row, 0))
            .optional()?;
        if version.is_none_or(|version| version < SCHEMA_VERSION) {
            update(&mut connection)?;
        }
        state.records = read_records(&connection)?;
        state.version += 1;
        drop(state);

        let mut old = vec![self.database.with_file_name("image_search_index.json")];
        if let Some(folder) = earlier {
            old.extend(["image_search_index.db", "image_search_index.db-shm", "image_search_index.db-wal", "image_search_index.json"].map(|name| folder.join(name)));
        }
        for path in old.iter().filter(|path| path.exists()) {
            if let Err(error) = std::fs::remove_file(path) {
                (self.log)(&format!("image-search.old-index: {}: {error}", path.display()));
            }
        }
        Ok(())
    }

    /// Whether another text recognition read any of the pictures. Doesn't load the index.
    pub fn has_older_readings(database: &Path, engine: &str) -> Result<bool, Error> {
        if !database.exists() {
            return Ok(false);
        }
        let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        // An index from before the engine was written down is brought up to date when History opens.
        if !store::columns(&connection, "image_search_records")?.iter().any(|name| name == "ocrEngineId") {
            return Ok(false);
        }
        Ok(connection.query_row("SELECT EXISTS(SELECT 1 FROM image_search_records WHERE ocrEngineId <> ?1);", [engine], |row| row.get(0))?)
    }

    pub fn record(&self, path: &str) -> Option<Record> {
        lock(&self.state).records.get(&key(path)).cloned()
    }

    /// The text that was read from a picture. Empty when there is none.
    pub fn text(&self, path: &str) -> Result<String, Error> {
        let connection = store::open(&self.database)?;
        let found = connection.query_row("SELECT ocrText FROM image_search_records WHERE filePath = ?1;", [path], |row| text(row, 0)).optional()?;
        Ok(found.unwrap_or_default())
    }

    /// The pictures whose text has to be read, or read again, newest first. After a change in history, `only_changed`
    /// leaves the files alone of those that are in the index: that can be thousands. A picture that was edited moves to
    /// the front, so the first ones are always looked at.
    pub fn to_read(&self, entries: &[Arc<Entry>], language: &str, only_changed: bool, now: SystemTime) -> Vec<Arc<Entry>> {
        let now = utc_ticks(now);
        let images: Vec<_> = entries.iter().filter(|entry| entry.kind == Kind::Image).collect();
        // Not held while the disk is asked, so a search never has to wait for that.
        let known: Vec<_> = {
            let state = lock(&self.state);
            images
                .into_iter()
                .enumerate()
                .map(|(i, entry)| {
                    let facts = state.records.get(&key(&entry.path)).filter(|r| !r.needs_reading(language, &self.engine, now)).map(|r| (r.size, r.written));
                    (i, entry, facts)
                })
                .filter(|(i, _, facts)| !only_changed || *i < RECENT_ENTRIES_TO_CHECK || facts.is_none())
                .collect()
        };
        let mut files = CaptureFiles::new(known.iter().map(|(_, entry, _)| entry.path.as_str()));
        let mut result: Vec<_> = known
            .into_iter()
            .filter(|(_, entry, known)| files.find(&entry.path).is_some_and(|(size, written)| *known != Some((size as i64, written))))
            .map(|(_, entry, _)| entry.clone())
            .collect();
        result.sort_by_cached_key(|entry| (std::cmp::Reverse(entry.captured_at.utc_ticks(0)), key(&entry.path)));
        result
    }

    /// Keeps what was read from a picture, or what went wrong. After an error it is tried again 2, 10 and 30 minutes
    /// later.
    pub fn save_reading(&self, path: &str, language: &str, reading: Result<&str, &str>, now: SystemTime) -> Result<(), Error> {
        let (size, written) = facts(path).map_or((0, 0), |(size, written)| (size as i64, written));
        let mut state = lock(&self.state);
        let mut record = Record {
            path: path.to_owned(),
            size,
            written,
            language: language.to_owned(),
            engine: self.engine.clone(),
            completed: true,
            state: ReadState::Read,
            tries: 0,
            next_try: 0,
            has_text: false,
            read_at: Some(Moment::local(now)),
            last_error: String::new(),
        };
        let text = reading.unwrap_or("").trim();
        record.has_text = !text.is_empty();
        if let Err(error) = reading {
            let before = state.records.get(&key(path)).map_or(0, |record| record.tries);
            record.completed = false;
            record.last_error = error.to_owned();
            record.tries = (before + 1).min(MOST_TRIES);
            if record.tries >= MOST_TRIES {
                record.state = ReadState::Failed;
            } else {
                record.state = ReadState::Error;
                record.next_try = utc_ticks(now) + minutes([2, 10, 30][before.clamp(0, 2) as usize]);
            }
        }
        self.noting_damage(write_record(&self.database, &record, text, now))?;
        state.records.insert(key(path), record);
        state.version += 1;
        Ok(())
    }

    /// Forgets what was read from these pictures, so all of them are read again. Those that are not there keep it.
    pub fn forget(&self, entries: &[Arc<Entry>]) -> Result<(), Error> {
        let mut files = CaptureFiles::new(entries.iter().map(|entry| entry.path.as_str()));
        let there: Vec<_> = entries.iter().filter(|entry| entry.kind == Kind::Image && files.find(&entry.path).is_some()).collect();
        let mut state = lock(&self.state);
        let delete = || -> Result<(), Error> {
            let mut connection = store::open(&self.database)?;
            let transaction = store::begin(&mut connection)?;
            {
                let mut delete = transaction.prepare("DELETE FROM image_search_records WHERE filePath = ?1;")?;
                for entry in &there {
                    delete.execute([&entry.path])?;
                }
            }
            // Making the text index again from what is left is faster than taking rows out of it.
            transaction.execute_batch(&format!("DROP TABLE IF EXISTS image_search_fts;{CREATE_INDEX}{FILL_INDEX}"))?;
            Ok(transaction.commit()?)
        };
        self.noting_damage(delete())?;
        for entry in there {
            state.records.remove(&key(&entry.path));
        }
        state.version += 1;
        Ok(())
    }

    /// The best match first. Without words, or anywhere to look for them, all of them with the newest first.
    pub fn search(&self, entries: &[Arc<Entry>], query: &str, sources: Sources, exact: bool) -> Result<Vec<Arc<Entry>>, Error> {
        let query = normalize(query);
        let scores = if query.is_empty() || !sources.name && !sources.text { None } else { Some(self.noting_damage(self.scores(&query, sources, exact))?) };
        let mut found: Vec<_> = entries
            .iter()
            .filter_map(|entry| Some((scores.as_ref().map_or(Some(0), |scores| scores.get(&key(&entry.path)).copied())?, entry)))
            .collect();
        found.sort_by_key(|(score, entry)| std::cmp::Reverse((*score, entry.captured_at.utc_ticks(0))));
        Ok(found.into_iter().map(|(_, entry)| entry.clone()).collect())
    }

    fn scores(&self, query: &str, sources: Sources, exact: bool) -> Result<HashMap<String, i32>, Error> {
        let connection = store::open(&self.database)?;
        // Which pictures have the words next to each other, in this order. The index knows that: reading the whole text
        // of every match took three times as long as the search itself.
        let mut together = HashSet::new();
        if sources.text {
            let find = || -> rusqlite::Result<HashSet<String>> {
                let mut statement = connection.prepare("SELECT filePath FROM image_search_fts WHERE image_search_fts MATCH ?1 LIMIT 5000;")?;
                let paths = statement.query_map([phrase_query(query, exact)], |row| Ok(key(&text(row, 0)?)))?.collect();
                paths
            };
            match find() {
                Ok(paths) => together = paths,
                // Then the order is only what the index makes of it.
                Err(error) => (self.log)(&format!("history.search-phrase: {error}")),
            }
        }

        let mut statement = connection.prepare(
            "SELECT filePath, fileName, bm25(image_search_fts, 2.0, 1.2) AS rank
             FROM image_search_fts WHERE image_search_fts MATCH ?1 ORDER BY rank LIMIT 5000;",
        )?;
        let mut rows = statement.query([index_query(query, sources, exact, &self.words(&connection)?)])?;
        let mut scores = HashMap::new();
        while let Some(row) = rows.next()? {
            let path = key(&text(row, 0)?);
            let rank: f64 = row.get::<_, Option<f64>>(2)?.unwrap_or(0.0);
            let (factor, most) = if exact { (120.0, 1800.0) } else { (80.0, 1200.0) };
            // The index has matched and ranked it. Matching names come first, then the words next to each other.
            let mut points = 1 + (-rank * factor).round_ties_even().clamp(0.0, most) as i32;
            if sources.name {
                points += score(query, "", &normalize(&text(row, 1)?), exact);
            }
            if together.contains(&path) {
                points += 650;
            }
            scores.insert(path, points);
        }
        Ok(scores)
    }

    /// Every word in the index, reread only after it changed.
    fn words(&self, connection: &Connection) -> Result<Arc<Vec<KnownWord>>, Error> {
        let version = {
            let state = lock(&self.state);
            match &state.words {
                Some((version, words)) if *version == state.version => return Ok(words.clone()),
                _ => state.version,
            }
        };
        connection.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS temp.image_search_words USING fts5vocab('main', 'image_search_fts', 'row');")?;
        let mut statement = connection.prepare("SELECT term, doc FROM temp.image_search_words WHERE length(term) < 32;")?;
        let words = statement.query_map([], |row| Ok(KnownWord::new(text(row, 0)?, number(row, 1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let words = Arc::new(words);
        lock(&self.state).words = Some((version, words.clone()));
        Ok(words)
    }

    /// Lets go of what only makes the next search faster.
    pub fn trim_memory(&self) {
        lock(&self.state).words = None;
    }

    fn noting_damage<T>(&self, result: Result<T, Error>) -> Result<T, Error> {
        if let Err(error) = &result {
            repair::repair_next_time(&self.database, error);
        }
        result
    }
}

/// Makes the tables of an earlier version again from the text they hold, so no picture has to be read again. All or
/// nothing: when it is interrupted, the next start finds the old tables and tries again.
fn update(connection: &mut Connection) -> Result<(), Error> {
    let transaction = store::begin(connection)?;
    let columns = store::columns(&transaction, "image_search_records")?;
    // The first versions did not have all of these. Versions up to 3 also kept the name and text a second time.
    let or_else = |column: &str, otherwise: &str| {
        if columns.iter().any(|name| name.eq_ignore_ascii_case(column)) { format!("COALESCE({column}, {otherwise})") } else { otherwise.to_owned() }
    };
    transaction.execute_batch(&format!(
        "DROP INDEX IF EXISTS idx_image_search_records_state_retry;
         DROP INDEX IF EXISTS idx_image_search_records_indexed_at;
         DROP TABLE IF EXISTS image_search_records_old;
         ALTER TABLE image_search_records RENAME TO image_search_records_old;
         {CREATE_RECORDS}
         INSERT INTO image_search_records
             SELECT filePath, fileName, ocrText, indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
                    {}, {}, {}, {}, {}, {}
             FROM image_search_records_old;
         DROP TABLE image_search_records_old;
         DROP TABLE IF EXISTS image_search_fts;
         {CREATE_INDEX}
         {FILL_INDEX}
         INSERT INTO image_search_meta(key, value) VALUES('schemaVersion', '{SCHEMA_VERSION}')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
        or_else("fileLengthBytes", "0"),
        or_else("lastWriteTimeUtcTicks", "0"),
        or_else("ocrLanguageTag", "''"),
        or_else("ocrEngineId", "''"),
        or_else("ocrCompleted", "ocrState = 1"),
        or_else("lastError", "''"),
    ))?;
    Ok(transaction.commit()?)
}

fn read_records(connection: &Connection) -> Result<HashMap<String, Record>, Error> {
    let mut statement = connection.prepare(
        "SELECT filePath, trim(ocrText) <> '', indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
                fileLengthBytes, lastWriteTimeUtcTicks, ocrLanguageTag, ocrEngineId, ocrCompleted, lastError
         FROM image_search_records;",
    )?;
    let records = statement.query_map([], |row| {
        let path = text(row, 0)?;
        let record = Record {
            has_text: number(row, 1)? != 0,
            read_at: Moment::parse(&text(row, 2)?),
            state: ReadState::from_number(number(row, 3)?),
            tries: number(row, 4)?,
            next_try: number(row, 5)?,
            size: number(row, 6)?,
            written: number(row, 7)?,
            language: text(row, 8)?,
            engine: text(row, 9)?,
            completed: number(row, 10)? != 0,
            last_error: text(row, 11)?,
            path: path.clone(),
        };
        Ok((key(&path), record))
    })?;
    Ok(records.collect::<rusqlite::Result<_>>()?)
}

fn write_record(database: &Path, record: &Record, text: &str, now: SystemTime) -> Result<(), Error> {
    let mut connection = store::open(database)?;
    let transaction = store::begin(&mut connection)?;
    let name = paths::stem(&record.path);
    // Finding a row in the text index by its path reads all of it. A new picture has none, and the path is a key in the
    // other table.
    let is_known = transaction.query_row("SELECT 1 FROM image_search_records WHERE filePath = ?1;", [&record.path], |_| Ok(())).optional()?.is_some();
    transaction.execute(
        "INSERT INTO image_search_records(filePath, fileName, ocrText, indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
             fileLengthBytes, lastWriteTimeUtcTicks, ocrLanguageTag, ocrEngineId, ocrCompleted, lastError)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(filePath) DO UPDATE SET
             fileName = excluded.fileName,
             ocrText = excluded.ocrText,
             indexedAt = excluded.indexedAt,
             ocrState = excluded.ocrState,
             ocrRetryCount = excluded.ocrRetryCount,
             nextOcrRetryUtcTicks = excluded.nextOcrRetryUtcTicks,
             fileLengthBytes = excluded.fileLengthBytes,
             lastWriteTimeUtcTicks = excluded.lastWriteTimeUtcTicks,
             ocrLanguageTag = excluded.ocrLanguageTag,
             ocrEngineId = excluded.ocrEngineId,
             ocrCompleted = excluded.ocrCompleted,
             lastError = excluded.lastError;",
        params![
            record.path, name, text, Moment::utc_text(now), record.state.number(), record.tries, record.next_try,
            record.size, record.written, record.language, record.engine, record.completed, record.last_error
        ],
    )?;
    if is_known {
        transaction.execute("DELETE FROM image_search_fts WHERE filePath = ?1;", [&record.path])?;
    }
    transaction.execute("INSERT INTO image_search_fts(filePath, fileName, ocrText) VALUES(?1, ?2, ?3);", [record.path.as_str(), name, text])?;
    Ok(transaction.commit()?)
}
