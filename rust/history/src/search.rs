//! The text that was read from pictures, and finding them by it. Reading the text is up to the app.

use crate::entry::{Entry, Kind};
use crate::files::{facts, CaptureFiles};
use crate::matching::{has_similar, index_query, normalize, phrase_query, score, KnownWord};
use crate::moment::{minutes, utc_ticks, Moment};
use crate::paths::{self, key};
use crate::store::{self, number, text};
use crate::{lock, repair, Error, Log};
use rusqlite::types::ValueRef;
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
    INSERT INTO image_search_fts(rowid, filePath, fileName, ocrText)
        SELECT rowid, filePath, fileName, ocrText FROM image_search_records;";

/// Nobody types a longer word.
const SHORT_ENOUGH: &str = "length(term) < 32";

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
        let before = self.noting_damage(write_record(&self.database, &record, text, now))?;
        state.records.insert(key(path), record);
        let version = state.version;
        state.version += 1;
        // Reading all of them again for the next search takes much longer than counting the new ones.
        if let Some((_, mut words)) = state.words.take().filter(|(known, _)| *known == version) {
            if count_words(&mut words, before.as_ref().map(|(name, text)| (&**name, &**text)), (paths::stem(path), text)).unwrap_or(false) {
                state.words = Some((state.version, words));
            }
        }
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
        found.sort_by_cached_key(|(score, entry)| std::cmp::Reverse((*score, entry.captured_at.utc_ticks(0))));
        Ok(found.into_iter().map(|(_, entry)| entry.clone()).collect())
    }

    fn scores(&self, query: &str, sources: Sources, exact: bool) -> Result<HashMap<String, i32>, Error> {
        // Which pictures have the words next to each other, in this order. The index knows that: reading the whole text
        // of every match took three times as long as the search itself.
        let together = || {
            let find = || -> Result<HashSet<String>, Error> {
                let connection = store::open(&self.database)?;
                let mut statement = connection.prepare("SELECT filePath FROM image_search_fts WHERE image_search_fts MATCH ?1 LIMIT 5000;")?;
                let paths = statement.query_map([phrase_query(query, exact)], |row| Ok(key(&text(row, 0)?)))?.collect::<rusqlite::Result<_>>()?;
                Ok(paths)
            };
            // After an error the order is only what the index makes of it.
            find().unwrap_or_else(|error| {
                (self.log)(&format!("history.search-phrase: {error}"));
                HashSet::new()
            })
        };
        // At the same time, because someone is typing.
        std::thread::scope(|scope| {
            let together = sources.text.then(|| scope.spawn(together));
            let mut found = self.ranked(query, sources, exact)?;
            let together = together.map(|thread| thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).unwrap_or_default();
            found.iter_mut().filter(|(path, _)| together.contains(*path)).for_each(|(_, points)| *points += 650);
            Ok(found)
        })
    }

    fn ranked(&self, query: &str, sources: Sources, exact: bool) -> Result<HashMap<String, i32>, Error> {
        let connection = store::open(&self.database)?;
        let mut statement = connection.prepare(
            "SELECT filePath, fileName, bm25(image_search_fts, 2.0, 1.2) AS rank
             FROM image_search_fts WHERE image_search_fts MATCH ?1 ORDER BY rank LIMIT 5000;",
        )?;
        // Shorter ones are only looked for as they are typed.
        let words = if exact || !query.split(' ').any(has_similar) { Arc::default() } else { self.words(&connection)? };
        let mut rows = statement.query([index_query(query, sources, exact, &words)])?;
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
        let mut statement = connection.prepare(&format!("SELECT term, doc FROM temp.image_search_words WHERE {SHORT_ENOUGH};"))?;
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

/// The words of one picture, split up by SQLite itself so they are the same as in the index.
fn words_of((name, text): (&str, &str)) -> rusqlite::Result<Vec<String>> {
    let connection = Connection::open_in_memory()?;
    connection.execute_batch(
        "CREATE VIRTUAL TABLE one USING fts5(fileName, ocrText, content = '', tokenize = 'unicode61');
         CREATE VIRTUAL TABLE words USING fts5vocab('one', 'row');",
    )?;
    connection.execute("INSERT INTO one(rowid, fileName, ocrText) VALUES(1, ?1, ?2);", [name, text])?;
    let mut statement = connection.prepare(&format!("SELECT term FROM words WHERE {SHORT_ENOUGH};"))?;
    let words = statement.query_map([], |row| store::text(row, 0))?.collect();
    words
}

/// Counts a picture that was read, and what was known of it before. False when that does not fit.
fn count_words(known: &mut Arc<Vec<KnownWord>>, before: Option<(&str, &str)>, now: (&str, &str)) -> rusqlite::Result<bool> {
    let (old, new) = (before.map_or(Ok(vec![]), words_of)?, words_of(now)?);
    let known = Arc::make_mut(known);
    for word in old {
        // In the order of the index.
        let Ok(i) = known.binary_search_by(|other| other.text.as_bytes().cmp(word.as_bytes())) else { return Ok(false) };
        known[i].pictures -= 1;
    }
    for word in new {
        match known.binary_search_by(|other| other.text.as_bytes().cmp(word.as_bytes())) {
            Ok(i) => known[i].pictures += 1,
            Err(i) => known.insert(i, KnownWord::new(word, 1)),
        }
    }
    known.retain(|word| word.pictures > 0);
    Ok(true)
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
        "SELECT filePath, ocrText, indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
                fileLengthBytes, lastWriteTimeUtcTicks, ocrLanguageTag, ocrEngineId, ocrCompleted, lastError
         FROM image_search_records;",
    )?;
    let records = statement.query_map([], |row| {
        let path = text(row, 0)?;
        let record = Record {
            // Looked at where it is: together the texts are tens of megabytes.
            has_text: !matches!(row.get_ref(1)?, ValueRef::Null) && row.get_ref(1)?.as_bytes().map_or(true, |text| text.iter().any(|c| *c != b' ')),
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

/// Gives the name and text that were there before.
fn write_record(database: &Path, record: &Record, text: &str, now: SystemTime) -> Result<Option<(String, String)>, Error> {
    let mut connection = store::open(database)?;
    let transaction = store::begin(&mut connection)?;
    let name = paths::stem(&record.path);
    // Finding a row in the text index by its path reads all of it. A new picture has none, and the path is a key in the
    // other table.
    let find = "SELECT rowid, fileName, ocrText FROM image_search_records WHERE filePath = ?1;";
    let (known, before) = transaction.query_row(find, [&record.path], |row| Ok((row.get::<_, i64>(0)?, (store::text(row, 1)?, store::text(row, 2)?)))).optional()?.unzip();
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
    let row = match known {
        Some(row) => {
            if !store::remove_from_text_index(&transaction, row, &record.path)? {
                transaction.execute("DELETE FROM image_search_fts WHERE filePath = ?1;", [&record.path])?;
            }
            row
        }
        None => transaction.last_insert_rowid(),
    };
    // The same row, so it is found the next time. When another app put something else there, any row will do.
    let is_taken = transaction.query_row("SELECT 1 FROM image_search_fts WHERE rowid = ?1;", [row], |_| Ok(())).optional()?.is_some();
    transaction.execute(
        "INSERT INTO image_search_fts(rowid, filePath, fileName, ocrText) VALUES(?1, ?2, ?3, ?4);",
        params![(!is_taken).then_some(row), record.path, name, text],
    )?;
    transaction.commit()?;
    Ok(before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Folder;

    fn count(connection: &Connection, query: &str) -> i64 {
        connection.query_row(query, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn counting_new_words_is_the_same_as_reading_all_of_them() {
        let folder = Folder::new();
        let database = PathBuf::from(folder.path("index.db"));
        let index = SearchIndex::new(database.clone(), "engine", Box::new(|_| {}));
        index.load(None).unwrap();
        let connection = store::open(&database).unwrap();
        let save = |name: &str, text: &str| index.save_reading(&folder.path(name), "en", Ok(text), SystemTime::now()).unwrap();
        save("first one.png", "Hello world, hello \"ÉTÉ\" 2026 don't हिन्दी 漢字");
        index.words(&connection).unwrap();
        let long = "x".repeat(40);
        for (name, text) in [("second.png", "hello again été"), ("first one.png", "world"), ("second.png", ""), ("third world.png", long.as_str()), ("first one.png", "zebra a apple world")] {
            save(name, text);
            let words = |index: &SearchIndex| index.words(&connection).unwrap().iter().map(|word| (word.text.clone(), word.pictures)).collect::<Vec<_>>();
            assert!(lock(&index.state).words.is_some(), "{name}");
            let counted = words(&index);
            index.trim_memory();
            assert_eq!(counted, words(&index), "{name}");
        }
    }

    #[test]
    fn a_picture_is_once_in_the_text_index_whoever_wrote_it() {
        let folder = Folder::new();
        let database = PathBuf::from(folder.path("index.db"));
        let index = SearchIndex::new(database.clone(), "engine", Box::new(|_| {}));
        index.load(None).unwrap();
        let connection = store::open(&database).unwrap();
        let save = |name: &str, text: &str| index.save_reading(&folder.path(name), "en", Ok(text), SystemTime::now()).unwrap();
        let apart = "SELECT COUNT(*) FROM image_search_records r LEFT JOIN image_search_fts f ON f.rowid = r.rowid WHERE f.filePath IS NOT r.filePath;";
        for name in ["a.png", "b.png", "c.png"] {
            save(name, "first");
        }
        assert_eq!(count(&connection, apart), 0);
        // The C# app takes whatever row comes next.
        for name in ["a.png", "b.png"] {
            connection.execute("DELETE FROM image_search_fts WHERE filePath = ?1;", [folder.path(name)]).unwrap();
            connection.execute("INSERT INTO image_search_fts(filePath, fileName, ocrText) VALUES(?1, 'x', 'second');", [folder.path(name)]).unwrap();
        }
        assert_eq!(count(&connection, apart), 2);
        connection.execute("UPDATE image_search_fts SET rowid = 1 WHERE filePath = ?1;", [folder.path("b.png")]).unwrap();
        for name in ["a.png", "d.png", "b.png", "a.png", "d.png"] {
            save(name, "third");
            let twice = "SELECT COUNT(*) - COUNT(DISTINCT filePath) FROM image_search_fts;";
            assert_eq!(count(&connection, twice), 0, "{name}");
        }
        assert_eq!(count(&connection, apart), 0);
        assert_eq!(count(&connection, "SELECT COUNT(*) FROM image_search_fts WHERE image_search_fts MATCH 'third';"), 3);
        // None of them is in history.
        assert_eq!(store::remove_search_text_without_capture(&database).is_err(), !connection.table_exists(None, "history_entries").unwrap());
    }
}
