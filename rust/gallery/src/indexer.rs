//! Reads the text of screenshots in the background, so that they can be found by it.

use crate::dates::Dates;
use oddsnap_history::{normalize, path_key, score, Entry, Error, Kind, Moment, Record, SearchIndex, Sources};
use oddsnap_languages::Texts;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// At once. More would make the PC slow while it is in use.
const READERS: usize = 2;
/// The window hears of it after so many. Each time it draws again.
const STEP: usize = 12;

/// What the system does for it. Everything is called from other threads.
pub trait Reads: Send + Sync {
    /// Opens a picture and reads it. No text is an empty text, and an error is tried again later.
    fn read(&self, path: &Path, language: &str) -> Result<String, String>;
    fn now(&self) -> SystemTime;
    /// There is something new in the index or in `progress`.
    fn changed(&self);
    fn failed(&self, why: &Error);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Ready,
    Reading { done: usize, total: usize },
    Read(usize),
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub status: Status,
}

impl Progress {
    pub fn is_running(&self) -> bool {
        matches!(self.status, Status::Reading { .. })
    }

    pub fn text(&self, texts: &Texts) -> String {
        match self.status {
            Status::Ready => texts.translate("Search index ready").into_owned(),
            Status::Reading { done, total } => format!("{} {done}/{total}", texts.translate("Indexing screenshots")),
            Status::Read(1) => "Indexed 1 screenshot".into(),
            Status::Read(count) => format!("Indexed {count} screenshots"),
            Status::Failed => texts.translate("Indexing failed. Existing search data is still available.").into_owned(),
        }
    }
}

struct Request {
    /// All of history: one that is newer has everything of an older one.
    entries: Vec<Arc<Entry>>,
    language: String,
    only_changed: bool,
}

#[derive(Default)]
struct State {
    waiting: Option<Request>,
    progress: Progress,
    is_busy: bool,
}

struct Shared {
    index: Arc<SearchIndex>,
    reads: Box<dyn Reads>,
    state: Mutex<State>,
    news: Condvar,
    ends: AtomicBool,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn say(&self, status: Status) {
        self.state().progress.status = status;
        self.reads.changed();
    }
}

pub struct Indexer(Arc<Shared>);

impl Indexer {
    pub fn new(index: Arc<SearchIndex>, reads: impl Reads + 'static) -> Self {
        let shared = Arc::new(Shared { index, reads: Box::new(reads), state: Mutex::default(), news: Condvar::new(), ends: AtomicBool::new(false) });
        let own = shared.clone();
        std::thread::spawn(move || work(&own));
        Self(shared)
    }

    pub fn index(&self) -> &Arc<SearchIndex> {
        &self.0.index
    }

    pub fn progress(&self) -> Progress {
        self.0.state().progress
    }

    /// `entries` is all of history. With `only_changed` just the newest files are looked at, and those that the index
    /// does not know: for after a capture. The language is that of the setting.
    pub fn request(&self, entries: Vec<Arc<Entry>>, language: &str, only_changed: bool) {
        self.add(Request { entries, language: language.into(), only_changed });
    }

    /// Everything is read again from the beginning. When that fails, everything is as it was.
    pub fn read_again(&self, entries: Vec<Arc<Entry>>, language: &str) -> Result<(), Error> {
        let images: Vec<_> = entries.iter().filter(|e| e.kind == Kind::Image).cloned().collect();
        self.0.index.forget(&images)?;
        self.add(Request { entries, language: language.into(), only_changed: false });
        Ok(())
    }

    fn add(&self, new: Request) {
        let mut state = self.0.state();
        let before = state.waiting.take();
        let all = before.is_some_and(|before| !before.only_changed);
        // A check of everything that still waits is not lost.
        state.waiting = Some(Request { only_changed: new.only_changed && !all, ..new });
        drop(state);
        self.0.news.notify_all();
    }

    /// How many are not read yet. Looks at every file, so not on the thread of the windows.
    pub fn count_unread(&self, entries: &[Arc<Entry>], language: &str) -> usize {
        self.0.index.to_read(entries, language, false, self.0.reads.now()).len()
    }

    /// False when it still works after this time.
    pub fn wait(&self, longest: Duration) -> bool {
        let (until, mut state) = (Instant::now() + longest, self.0.state());
        while state.is_busy || (state.waiting.is_some() && !self.0.ends.load(Ordering::Relaxed)) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self.0.news.wait_timeout(state, left).unwrap_or_else(|broken| broken.into_inner()).0;
        }
        true
    }
}

impl Drop for Indexer {
    /// A picture that is just being read may still be saved, but the app does not wait for long.
    fn drop(&mut self) {
        self.0.ends.store(true, Ordering::Relaxed);
        self.0.news.notify_all();
        self.wait(Duration::from_millis(250));
    }
}

fn work(shared: &Shared) {
    loop {
        let request = {
            let mut state = shared.state();
            loop {
                if shared.ends.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(request) = state.waiting.take() {
                    state.is_busy = true;
                    break request;
                }
                state = shared.news.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        if let Err(why) = run(shared, &request) {
            shared.reads.failed(&why);
            shared.say(Status::Failed);
        }
        shared.state().is_busy = false;
        shared.news.notify_all();
    }
}

fn run(shared: &Shared, request: &Request) -> Result<(), Error> {
    let images: Vec<_> = request.entries.iter().filter(|e| e.kind == Kind::Image).cloned().collect();
    let pending = shared.index.to_read(&images, &request.language, request.only_changed, shared.reads.now());
    if pending.is_empty() {
        shared.say(Status::Ready);
        return Ok(());
    }
    let (total, before) = (images.len(), images.len() - pending.len());
    shared.say(Status::Reading { done: before, total });
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let broken = Mutex::new(None);
    let read = || {
        while let Some(entry) = pending.get(next.fetch_add(1, Ordering::Relaxed)) {
            let reading = shared.reads.read(Path::new(&entry.path), &request.language);
            if shared.ends.load(Ordering::Relaxed) {
                return;
            }
            let reading = reading.as_ref().map(|text| &**text).map_err(|why| &**why);
            if let Err(why) = shared.index.save_reading(&entry.path, &request.language, reading, shared.reads.now()) {
                next.store(pending.len(), Ordering::Relaxed);
                *broken.lock().unwrap_or_else(|b| b.into_inner()) = Some(why);
                return;
            }
            let count = done.fetch_add(1, Ordering::Relaxed) + 1;
            let status = Status::Reading { done: before + count, total };
            if count < pending.len() && count.is_multiple_of(STEP) {
                shared.say(status);
            } else {
                shared.state().progress.status = status;
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..READERS.min(pending.len()) {
            scope.spawn(read);
        }
    });
    if let Some(why) = broken.into_inner().unwrap_or_else(|b| b.into_inner()) {
        return Err(why);
    }
    if !shared.ends.load(Ordering::Relaxed) {
        shared.say(Status::Read(done.into_inner()));
    }
    Ok(())
}

/// Everything that is known about a screenshot, for those who want to see it. Only in English, as in the C# app.
pub fn diagnostics(record: Option<&Record>, text: &str, name: &str, dates: &dyn Dates, texts: &Texts) -> String {
    let Some(record) = record else { return format!("Status: Pending index\nFile: {name}") };
    let when = |moment| dates.day_and_time(&dates.clock(moment), texts.language.code);
    let short = |text: &str| {
        let text = text.trim();
        if text.chars().count() <= 220 { text.to_owned() } else { text.chars().take(217).collect::<String>() + "..." }
    };
    let mut lines = vec![format!("Status: {}", record.status())];
    lines.extend(record.read_at.map(|at| format!("Indexed: {}", when(at))));
    if record.tries > 0 {
        lines.push(format!("OCR retries: {}", record.tries));
    }
    if record.next_try > 0 {
        lines.push(format!("Next retry: {}", when(Moment::from_utc_ticks(record.next_try))));
    }
    if !text.trim().is_empty() {
        lines.push(format!("OCR: {}", short(text)));
    }
    if !record.last_error.trim().is_empty() {
        lines.push(format!("Last error: {}", short(&record.last_error)));
    }
    lines.join("\n")
}

/// Where a search found something, or nothing.
pub fn match_text(query: &str, text: &str, name: &str, sources: Sources, exact: bool) -> String {
    let query = normalize(query);
    if query.is_empty() {
        return String::new();
    }
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    let mut found = Vec::new();
    if sources.name && score(&query, "", &normalize(name), exact) > 0 {
        found.push("file name");
    }
    if sources.text && score(&query, &normalize(text), "", exact) > 0 {
        found.push("OCR");
    }
    if found.is_empty() { String::new() } else { format!("Match: {}", found.join(" + ")) }
}

/// Whether these are about the same file.
pub(crate) fn is_same(a: &Entry, b: &Entry) -> bool {
    path_key(&a.path) == path_key(&b.path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{dates, entry, texts, Folder};

    const LONG: Duration = Duration::from_secs(20);

    #[derive(Default)]
    struct Seen {
        paths: Vec<String>,
        changes: usize,
        at_once: usize,
        most_at_once: usize,
    }

    struct Made(Arc<Mutex<Seen>>, Arc<Mutex<Duration>>);

    impl Reads for Made {
        fn read(&self, path: &Path, _: &str) -> Result<String, String> {
            {
                let mut seen = self.0.lock().unwrap();
                seen.paths.push(path.file_name().unwrap().to_string_lossy().into_owned());
                seen.at_once += 1;
                seen.most_at_once = seen.most_at_once.max(seen.at_once);
            }
            std::thread::sleep(*self.1.lock().unwrap());
            self.0.lock().unwrap().at_once -= 1;
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            if text == "broken" { Err("Not a picture".into()) } else { Ok(text) }
        }

        fn now(&self) -> SystemTime {
            SystemTime::now()
        }

        fn changed(&self) {
            self.0.lock().unwrap().changes += 1;
        }

        fn failed(&self, why: &Error) {
            panic!("{why:?}");
        }
    }

    type Started = (Indexer, Arc<Mutex<Seen>>, Vec<Arc<Entry>>, Arc<Mutex<Duration>>);

    fn make(folder: &Folder, count: usize) -> Started {
        let index = SearchIndex::new(folder.0.join("history.db"), "test", Box::new(|_| {}));
        index.load(None).unwrap();
        let entries = (0..count)
            .map(|i| {
                let path = folder.0.join(format!("{i}.png"));
                std::fs::write(&path, format!("text number{i}")).unwrap();
                Arc::new(Entry { path: path.to_string_lossy().into_owned(), ..entry(&format!("{i}.png"), Kind::Image, i as i64) })
            })
            .collect();
        let (seen, slow) = (Arc::<Mutex<Seen>>::default(), Arc::<Mutex<Duration>>::default());
        (Indexer::new(Arc::new(index), Made(seen.clone(), slow.clone())), seen, entries, slow)
    }

    #[test]
    fn every_screenshot_is_read_once() {
        let folder = Folder::new();
        let (indexer, seen, entries, _) = make(&folder, 30);
        assert_eq!(indexer.count_unread(&entries, "en"), 30);
        indexer.request(entries.clone(), "en", false);
        assert!(indexer.wait(LONG));
        assert_eq!((seen.lock().unwrap().paths.len(), indexer.progress().status, indexer.count_unread(&entries, "en")), (30, Status::Read(30), 0));
        // The start, after 12, after 24 and the end.
        assert_eq!(seen.lock().unwrap().changes, 4);
        let found = indexer.index().search(&entries, "number7", Sources { name: false, text: true }, true).unwrap();
        assert_eq!(found.iter().map(|e| &*e.file_name).collect::<Vec<_>>(), ["7.png"]);
        indexer.request(entries.clone(), "en", true);
        assert!(indexer.wait(LONG));
        assert_eq!((seen.lock().unwrap().paths.len(), indexer.progress().status), (30, Status::Ready));
        // Another language can find other text, and the button in the settings starts from the beginning.
        indexer.request(entries.clone(), "de", true);
        assert!(indexer.wait(LONG));
        assert_eq!(seen.lock().unwrap().paths.len(), 60);
        indexer.read_again(entries, "de").unwrap();
        assert!(indexer.wait(LONG));
        assert_eq!(seen.lock().unwrap().paths.len(), 90);
    }

    #[test]
    fn two_at_once_and_the_newest_first() {
        let folder = Folder::new();
        let (indexer, seen, entries, slow) = make(&folder, 8);
        *slow.lock().unwrap() = Duration::from_millis(15);
        indexer.request(entries, "en", false);
        assert!(indexer.wait(LONG));
        let seen = seen.lock().unwrap();
        assert_eq!(seen.most_at_once, 2);
        assert!(seen.paths[..2].contains(&"0.png".into()), "{:?}", seen.paths);
    }

    #[test]
    fn a_check_of_everything_survives_a_new_capture() {
        let folder = Folder::new();
        let (indexer, seen, entries, slow) = make(&folder, 40);
        indexer.request(entries.clone(), "en", false);
        assert!(indexer.wait(LONG));
        // One that is old, so only a full check sees that it changed.
        std::fs::write(&entries[39].path, "something longer than before").unwrap();
        std::fs::write(&entries[0].path, "also something longer than before").unwrap();
        *slow.lock().unwrap() = Duration::from_millis(100);
        indexer.request(entries.clone(), "en", true);
        std::thread::sleep(Duration::from_millis(40)); // it reads now, and these two wait together
        indexer.request(entries.clone(), "en", false);
        indexer.request(entries, "en", true);
        assert!(indexer.wait(LONG));
        assert_eq!(seen.lock().unwrap().paths[40..], ["0.png", "39.png"]);
    }

    #[test]
    fn one_that_fails_waits_for_another_try() {
        let folder = Folder::new();
        let (indexer, seen, entries, _) = make(&folder, 2);
        std::fs::write(&entries[1].path, "broken").unwrap();
        for _ in 0..2 {
            indexer.request(entries.clone(), "en", false);
            assert!(indexer.wait(LONG));
        }
        assert_eq!(seen.lock().unwrap().paths.len(), 2);
        let record = indexer.index().record(&entries[1].path).unwrap();
        assert_eq!((record.status(), record.tries, &*record.last_error), ("OCR error", 1, "Not a picture"));
        let says = diagnostics(Some(&record), "", "1.png", &dates(), &texts("en"));
        assert!(says.starts_with("Status: OCR error\nIndexed: ") && says.contains("\nOCR retries: 1\nNext retry: ") && says.ends_with("\nLast error: Not a picture"), "{says}");
    }

    #[test]
    fn closing_does_not_wait_for_long() {
        let folder = Folder::new();
        let (indexer, seen, entries, slow) = make(&folder, 20);
        *slow.lock().unwrap() = Duration::from_millis(600);
        indexer.request(entries, "en", false);
        std::thread::sleep(Duration::from_millis(50));
        let start = Instant::now();
        drop(indexer);
        assert!(start.elapsed() < Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(seen.lock().unwrap().paths.len(), 2);
    }

    #[test]
    fn says_where_it_was_found() {
        let both = Sources { name: true, text: true };
        assert_eq!(match_text("invoice", "The invoice of May", "invoice 7.png", both, false), "Match: file name + OCR");
        assert_eq!(match_text("invoice", "The invoice of May", "7.png", both, true), "Match: OCR");
        assert_eq!(match_text("invoice", "The invoice", "7.png", Sources { name: true, text: false }, false), "");
        assert_eq!(match_text(" ", "a", "a", both, false), "");
        assert_eq!(diagnostics(None, "", "7.png", &dates(), &texts("en")), "Status: Pending index\nFile: 7.png");
        assert_eq!(Progress { status: Status::Reading { done: 3, total: 9 } }.text(&texts("de")), "Screenshots werden indiziert 3/9");
    }
}
