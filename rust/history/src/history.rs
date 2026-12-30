use crate::entry::{kind_for_path, Entry, Kind, Note, NoteKind};
use crate::files::{facts, CaptureFiles};
use crate::moment::{utc_ticks, whole_days, Moment, Now};
use crate::paths::{self, key};
use crate::store::{self, Changes};
use crate::{drawings, lock, migrate, repair, Error, Log};
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MOST_NOTES: usize = 200;

#[derive(Clone, Debug)]
pub struct Places {
    /// With the database, the captures that are only in history, and the thumbnails.
    pub folder: PathBuf,
    /// The drawings of captures, which are deleted with them.
    pub drawings: PathBuf,
    /// History folders of earlier versions. What is in them moves here. None for a portable copy.
    pub earlier: Vec<PathBuf>,
}

/// Moves a file to the recycle bin. `false` when its drive has none, and then it must still be there.
pub type Recycle = Box<dyn Fn(&Path) -> io::Result<bool> + Send + Sync>;

/// What only the system knows or can do.
pub struct Host {
    pub now: Box<dyn Fn() -> Now + Send + Sync>,
    pub recycle: Recycle,
    /// What went wrong without stopping anything.
    pub log: Box<dyn Fn(&str) + Send + Sync>,
}

/// How long history is kept. The numbers are those in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    Always,
    OneDay,
    SevenDays,
    ThirtyDays,
    NinetyDays,
}

impl Retention {
    pub fn from_number(number: u64) -> Self {
        *[Self::Always, Self::OneDay, Self::SevenDays, Self::ThirtyDays, Self::NinetyDays].get(number as usize).unwrap_or(&Self::Always)
    }

    fn days(self) -> Option<i64> {
        [None, Some(1), Some(7), Some(30), Some(90)][self as usize]
    }
}

/// What is left to do with files, away from whoever waits for the change.
enum Job {
    /// The user picked these.
    Recycle(Vec<String>),
    /// These left history on their own or all together. Only its own files are deleted: those in other folders belong
    /// to the user, and are recycled when that was asked for.
    Clear { paths: Vec<String>, recycle: bool },
    Thumbnails(Vec<String>),
}

#[derive(Default)]
struct State {
    /// Newest first.
    entries: Vec<Arc<Entry>>,
    by_path: HashMap<String, Arc<Entry>>,
    notes: [Vec<Note>; 3],
    all_changed: bool,
    notes_changed: [bool; 3],
    written: HashMap<String, Arc<Entry>>,
    deleted: HashMap<String, String>,
    jobs: VecDeque<Job>,
    version: u64,
}

impl State {
    fn set(&mut self, entries: Vec<Entry>, notes: [Vec<Note>; 3]) {
        self.entries = entries.into_iter().map(Arc::new).collect();
        self.by_path = self.entries.iter().map(|entry| (key(&entry.path), entry.clone())).collect();
        self.notes = notes;
        self.version += 1;
    }

    fn change_all(&mut self) {
        self.all_changed = true;
        self.notes_changed = [true; 3];
        self.written.clear();
        self.deleted.clear();
    }

    fn write(&mut self, entry: &Arc<Entry>) {
        if !self.all_changed {
            self.deleted.remove(&key(&entry.path));
            self.written.insert(key(&entry.path), entry.clone());
        }
    }

    fn delete(&mut self, path: &str) {
        if !self.all_changed {
            self.written.remove(&key(path));
            self.deleted.insert(key(path), path.to_owned());
        }
    }

    /// Only from the list. The files are left to the caller.
    fn remove(&mut self, which: impl Fn(&Entry) -> bool) -> Vec<String> {
        let mut removed = vec![];
        self.entries.retain(|entry| {
            let remove = which(entry);
            if remove {
                removed.push(entry.path.clone());
            }
            !remove
        });
        for path in &removed {
            self.by_path.remove(&key(path));
            self.delete(path);
        }
        self.version += u64::from(!removed.is_empty());
        removed
    }

    fn put_first(&mut self, entry: Entry) -> Arc<Entry> {
        let entry = Arc::new(entry);
        if let Some(old) = self.by_path.insert(key(&entry.path), entry.clone()) {
            self.entries.retain(|other| !Arc::ptr_eq(other, &old));
        }
        self.entries.insert(0, entry.clone());
        self.write(&entry);
        self.version += 1;
        entry
    }

    fn take_changes(&mut self) -> Option<Changes> {
        if !self.all_changed && self.notes_changed == [false; 3] && self.written.is_empty() && self.deleted.is_empty() {
            return None;
        }
        let notes_changed = std::mem::take(&mut self.notes_changed);
        Some(Changes {
            all: std::mem::take(&mut self.all_changed).then(|| self.entries.iter().map(|entry| Entry::clone(entry)).collect()),
            written: self.written.drain().map(|(_, entry)| Arc::unwrap_or_clone(entry)).collect(),
            deleted: self.deleted.drain().map(|(_, path)| path).collect(),
            notes: std::array::from_fn(|i| notes_changed[i].then(|| self.notes[i].clone())),
        })
    }

    /// They could not be written, so they are still new. What changed in the meantime is newer.
    fn return_changes(&mut self, changes: Changes) {
        for (changed, notes) in self.notes_changed.iter_mut().zip(&changes.notes) {
            *changed |= notes.is_some();
        }
        if changes.all.is_some() {
            self.all_changed = true;
            self.written.clear();
            self.deleted.clear();
        }
        if self.all_changed {
            return;
        }
        for path in changes.deleted {
            if !self.written.contains_key(&key(&path)) {
                self.deleted.entry(key(&path)).or_insert(path);
            }
        }
        for entry in changes.written {
            if !self.deleted.contains_key(&key(&entry.path)) {
                self.written.entry(key(&entry.path)).or_insert_with(|| Arc::new(entry));
            }
        }
    }
}

/// Changes are made in memory and seen right away; [`Self::flush`] writes them. Any thread can use it, and only
/// `load`, `repair` and `flush` wait for the database.
pub struct History {
    places: Places,
    host: Host,
    state: Mutex<State>,
    /// Held while something is written, before `state` when both are needed. Otherwise something older could be written
    /// over something newer.
    writing: Mutex<()>,
    cleaning: Mutex<()>,
    abandoned: bool,
}

impl History {
    /// Call [`Self::load`] before anything else.
    pub fn new(places: Places, host: Host) -> Self {
        Self { places, host, state: Mutex::default(), writing: Mutex::default(), cleaning: Mutex::default(), abandoned: false }
    }

    pub fn database(&self) -> PathBuf {
        self.places.folder.join("history.db")
    }

    fn stickers(&self) -> PathBuf {
        self.places.folder.join("stickers")
    }

    fn log(&self) -> &Log {
        &self.host.log
    }

    /// Reads the database, takes over what earlier versions left, and repairs what is damaged.
    pub fn load(&self) -> Result<(), Error> {
        let _writing = lock(&self.writing);
        let database = self.database();
        repair::finish(&database)?;
        if repair::is_needed(&database) {
            self.repair_database()?;
        }
        match self.load_once() {
            Err(error) if error.is_damage() => {
                (self.log())(&format!("history.load-damaged: {error}"));
                self.repair_database()?;
                self.load_once()
            }
            result => result,
        }
    }

    fn repair_database(&self) -> Result<(), Error> {
        let complete = repair::run(&self.database())?;
        (self.log())(&format!("history.repair: The database was damaged and has been made again. complete={complete}"));
        Ok(())
    }

    /// For damage in the part that belongs to the search. Everything in history is written again from memory.
    pub fn repair(&self) -> Result<(), Error> {
        let _writing = lock(&self.writing);
        self.repair_database()?;
        lock(&self.state).change_all();
        self.write_changes()
    }

    fn load_once(&self) -> Result<(), Error> {
        self.create_folders()?;
        let database = self.database();
        store::create(&database)?;
        let loaded = store::load(&database, &paths::text(&self.stickers()))?;
        {
            let mut state = lock(&self.state);
            state.set(loaded.entries.clone(), loaded.notes.clone());
            loaded.gone.iter().for_each(|path| state.delete(path));
            loaded.corrected.into_iter().for_each(|entry| state.write(&Arc::new(entry)));
        }

        let mut sources = vec![migrate::Source { folder: self.places.folder.clone(), is_earlier: false }];
        sources.extend(self.places.earlier.iter().map(|folder| migrate::Source { folder: folder.clone(), is_earlier: true }));
        let plan = match migrate::prepare(loaded.entries, loaded.notes, &self.places.folder, &sources, (self.host.now)(), self.log()) {
            Ok(plan) => Some(plan).filter(migrate::Plan::found_any),
            Err(error) => {
                (self.log())(&format!("history.migrate: Undone, and tried again at the next start. {error}"));
                None
            }
        };
        if let Some(plan) = &plan {
            let mut state = lock(&self.state);
            state.set(plan.entries.clone(), plan.notes.clone());
            state.change_all();
        }

        for folder in [".thumbs", "Videos/.thumbs"].map(|name| self.places.folder.join(name)) {
            if folder.is_dir() {
                if let Err(error) = std::fs::remove_dir_all(&folder) {
                    (self.log())(&format!("history.old-thumbnails: {error}"));
                }
            }
        }
        if let Err(error) = self.write_changes() {
            if let Some(plan) = plan {
                plan.roll_back(self.log());
            }
            return Err(error);
        }
        if let Err(error) = store::remove_search_text_without_capture(&database) {
            (self.log())(&format!("history.search-text: {error}"));
        }
        if let Some(plan) = plan {
            plan.commit(self.log());
        }
        Ok(())
    }

    fn create_folders(&self) -> io::Result<()> {
        [self.stickers(), self.video_thumbnails(), self.thumbnails()].iter().try_for_each(std::fs::create_dir_all)
    }

    /// Writes what is new. After an error it is still new, and written the next time.
    pub fn flush(&self) -> Result<(), Error> {
        let _writing = lock(&self.writing);
        self.write_changes()
    }

    fn write_changes(&self) -> Result<(), Error> {
        // The database can be in use for seconds, and saving a capture must not wait for it.
        let Some(changes) = lock(&self.state).take_changes() else { return Ok(()) };
        let result = self.create_folders().map_err(Error::from).and_then(|()| repair::finish(&self.database())).and_then(|()| store::write(&self.database(), &changes));
        if let Err(error) = &result {
            repair::repair_next_time(&self.database(), error);
            lock(&self.state).return_changes(changes);
        }
        result
    }

    /// Counts up with every change, so a window knows when to look again.
    pub fn version(&self) -> u64 {
        lock(&self.state).version
    }

    /// Newest first.
    pub fn entries(&self) -> Vec<Arc<Entry>> {
        lock(&self.state).entries.clone()
    }

    pub fn entries_of(&self, kinds: &[Kind]) -> Vec<Arc<Entry>> {
        lock(&self.state).entries.iter().filter(|entry| kinds.contains(&entry.kind)).cloned().collect()
    }

    /// Newest first.
    pub fn notes(&self, kind: NoteKind) -> Vec<Note> {
        lock(&self.state).notes[kind as usize].clone()
    }

    /// Another number when a file was changed or deleted. Only to compare while the app runs.
    pub fn disk_fingerprint(&self) -> u64 {
        let (mut paths, notes) = {
            let state = lock(&self.state);
            (state.entries.iter().map(|entry| entry.path.clone()).collect::<Vec<_>>(), state.notes.each_ref().map(Vec::len))
        };
        paths.sort_by_cached_key(|path| key(path));
        let mut files = CaptureFiles::new(paths.iter().map(String::as_str));
        let mut hash = std::hash::DefaultHasher::new();
        (paths.len(), notes).hash(&mut hash);
        paths.iter().for_each(|path| files.find(path).hash(&mut hash));
        hash.finish()
    }

    /// Adds a recording that is a file already.
    pub fn track_recording(&self, path: &str) -> io::Result<Arc<Entry>> {
        let file = file(path)?;
        let kind = match kind_for_path(path, Kind::Video, "") {
            Kind::Gif => Kind::Gif,
            _ => Kind::Video,
        };
        let mut state = lock(&self.state);
        let old = state.by_path.get(&key(path)).cloned();
        Ok(state.put_first(Entry {
            upload_url: old.as_ref().and_then(|e| e.upload_url.clone()),
            upload_provider: old.as_ref().and_then(|e| e.upload_provider.clone()),
            upload_error: old.as_ref().and_then(|e| e.upload_error.clone()),
            ..entry(path, created(&file), 0, 0, file.len(), kind, None)
        }))
    }

    /// Adds a capture that is a file already, or one that was edited: what was uploaded is not that picture any more.
    pub fn track(&self, path: &str, width: i32, height: i32, kind: Kind, provider: Option<&str>) -> io::Result<Arc<Entry>> {
        let file = file(path)?;
        Ok(lock(&self.state).put_first(entry(path, created(&file), width, height, file.len(), kind, provider)))
    }

    /// Saves a finished picture that is only kept in history. `ending` is without a dot.
    pub fn save_capture(&self, picture: &[u8], ending: &str, width: i32, height: i32) -> io::Result<Arc<Entry>> {
        self.save(&self.places.folder, "oddsnap_", picture, ending, (width, height), Kind::Image, None)
    }

    /// Saves a finished PNG. `provider` is what cut it out.
    pub fn save_sticker(&self, picture: &[u8], width: i32, height: i32, provider: Option<&str>) -> io::Result<Arc<Entry>> {
        self.save(&self.stickers(), "oddsnap_sticker_", picture, "png", (width, height), Kind::Sticker, provider)
    }

    #[allow(clippy::too_many_arguments)]
    fn save(&self, folder: &Path, start: &str, picture: &[u8], ending: &str, (width, height): (i32, i32), kind: Kind, provider: Option<&str>) -> io::Result<Arc<Entry>> {
        let now = (self.host.now)();
        let (month, name) = now.names();
        let folder = folder.join(month);
        std::fs::create_dir_all(&folder)?;
        let path = paths::available(&folder.join(format!("{start}{name}.{ending}")));
        // Under another name first, so there is never half of it.
        let unfinished = folder.join(format!("{start}{name}.{ending}.tmp"));
        if let Err(error) = std::fs::write(&unfinished, picture).and_then(|()| oddsnap_core::patient::rename(&unfinished, &path)) {
            let _ = std::fs::remove_file(&unfinished);
            return Err(error);
        }
        Ok(lock(&self.state).put_first(entry(&paths::text(&path), now.moment(), width, height, picture.len() as u64, kind, provider)))
    }

    /// Changes an entry, for example after an upload. `false` when it was deleted meanwhile.
    pub fn update(&self, entry: Entry) -> bool {
        let mut state = lock(&self.state);
        let entry = Arc::new(entry);
        let Some(old) = state.by_path.get_mut(&key(&entry.path)).map(|old| std::mem::replace(old, entry.clone())) else { return false };
        if let Some(place) = state.entries.iter_mut().find(|other| Arc::ptr_eq(other, &old)) {
            *place = entry.clone();
        }
        state.write(&entry);
        state.version += 1;
        true
    }

    /// The same text or color can be there more than once. The same code moves to the front.
    pub fn add_note(&self, kind: NoteKind, text: &str, format: &str) {
        if kind == NoteKind::Code && text.trim().is_empty() {
            return;
        }
        let mut state = lock(&self.state);
        let notes = &mut state.notes[kind as usize];
        if kind == NoteKind::Code {
            notes.retain(|note| note.text != text || key(&note.format) != key(format));
        }
        notes.insert(0, Note { text: text.to_owned(), format: format.to_owned(), captured_at: (self.host.now)().moment(), id: None });
        notes.truncate(MOST_NOTES);
        state.notes_changed[kind as usize] = true;
        state.version += 1;
    }

    pub fn delete_notes(&self, kind: NoteKind, notes: &[Note]) {
        self.retain_notes(kind, |note| !notes.contains(note));
    }

    pub fn clear_notes(&self, kind: NoteKind) {
        self.retain_notes(kind, |_| false);
    }

    fn retain_notes(&self, kind: NoteKind, keep: impl Fn(&Note) -> bool) {
        let mut state = lock(&self.state);
        let before = state.notes[kind as usize].len();
        state.notes[kind as usize].retain(keep);
        if state.notes[kind as usize].len() < before {
            state.notes_changed[kind as usize] = true;
            state.version += 1;
        }
    }

    /// Deletes for good and right away, for example what was blacked out in the capture made from it.
    pub fn delete_for_good(&self, path: &str) {
        lock(&self.state).remove(|entry| key(&entry.path) == key(path));
        self.delete_file(path);
        self.delete_thumbnails(&[path.to_owned()]);
    }

    /// Deletes what the user picked. [`Self::clean_up`] moves the files to the recycle bin, or deletes them on a drive
    /// that has none.
    pub fn delete(&self, picked: &[Arc<Entry>]) {
        let keys: HashSet<_> = picked.iter().map(|entry| key(&entry.path)).collect();
        let mut state = lock(&self.state);
        let removed = state.remove(|entry| keys.contains(&key(&entry.path)));
        if !removed.is_empty() {
            state.jobs.push_back(Job::Recycle(removed));
        }
    }

    /// Empties a part of history. `recycle` also moves files outside of its folder to the recycle bin, which are
    /// otherwise left where they are.
    pub fn clear(&self, kinds: &[Kind], recycle: bool) {
        let mut state = lock(&self.state);
        let paths = state.remove(|entry| kinds.contains(&entry.kind));
        if !paths.is_empty() {
            state.jobs.push_back(Job::Clear { paths, recycle });
        }
    }

    pub fn has_files_in_other_folders(&self, entries: &[Arc<Entry>]) -> bool {
        entries.iter().any(|entry| !self.is_own(&entry.path))
    }

    fn is_own(&self, path: &str) -> bool {
        paths::is_within(path, &paths::text(&self.places.folder))
    }

    /// Removes what is too old. Runs after every capture. For `recycle` see [`Self::clear`].
    pub fn prune(&self, retention: Retention, recycle: bool) {
        let Some(days) = retention.days() else { return };
        let now = (self.host.now)();
        let cutoff = utc_ticks(now.utc) - whole_days(days);
        let is_old = |moment: Moment| moment.utc_ticks(now.offset_minutes) < cutoff;
        let mut state = lock(&self.state);
        let paths = state.remove(|entry| is_old(entry.captured_at));
        if !paths.is_empty() {
            state.jobs.push_back(Job::Clear { paths, recycle });
        }
        drop(state);
        for kind in NoteKind::ALL {
            self.retain_notes(kind, |note| !is_old(note.captured_at));
        }
    }

    /// Forgets captures whose file is gone, but not those on a drive that is not connected.
    pub fn prune_missing(&self) {
        // Looking at thousands of files takes a while, and saving a capture must not wait for it.
        let entries = self.entries();
        let mut files = CaptureFiles::new(entries.iter().map(|entry| entry.path.as_str()));
        let missing: Vec<_> = entries.into_iter().filter(|entry| files.is_deleted(&entry.path)).collect();
        if missing.is_empty() {
            return;
        }
        let mut state = lock(&self.state);
        // It may have been saved again in the meantime.
        let gone: HashSet<_> = missing.iter().filter(|entry| files.is_deleted(&entry.path)).map(|entry| key(&entry.path)).collect();
        let removed = state.remove(|entry| gone.contains(&key(&entry.path)));
        if !removed.is_empty() {
            state.jobs.push_back(Job::Thumbnails(removed));
        }
    }

    /// Does what is left to do with the files of deleted captures. The recycle bin takes a while for each, so this
    /// belongs in the background, and must not be called from the callback for the recycle bin.
    pub fn clean_up(&self) {
        self.clean_up_for(Duration::MAX);
    }

    pub(crate) fn clean_up_for(&self, patience: Duration) {
        let began = Instant::now();
        let has_time = || began.elapsed() < patience;
        let _cleaning = lock(&self.cleaning);
        loop {
            // Not in the condition: the lock would be held until the end of the job.
            let Some(job) = lock(&self.state).jobs.pop_front().filter(|_| has_time()) else { return };
            match job {
                Job::Recycle(paths) => {
                    for path in paths.iter().take_while(|_| has_time()).filter(|path| paths::exists(path) && !self.has(path)) {
                        if let Err(error) = self.recycle_or_delete(path) {
                            (self.log())(&format!("history.file-delete: {}: {error}", paths::file_name(path)));
                        }
                    }
                    self.delete_thumbnails(&paths);
                }
                Job::Clear { paths, recycle } => {
                    let (own, others): (Vec<_>, Vec<_>) = paths.iter().partition(|path| self.is_own(path));
                    own.into_iter().take_while(|_| has_time()).filter(|path| !self.has(path)).for_each(|path| self.delete_file(path));
                    self.delete_thumbnails(&paths);
                    if !recycle {
                        continue;
                    }
                    for path in others.into_iter().take_while(|_| has_time()).filter(|path| !self.has(path) && paths::exists(path)) {
                        if let Err(error) = (self.host.recycle)(Path::new(path)) {
                            (self.log())(&format!("history.recycle: {}: {error}", paths::file_name(path)));
                        }
                    }
                }
                Job::Thumbnails(paths) => self.delete_thumbnails(&paths),
            }
        }
    }

    /// Under the name of a deleted capture there can be a new one by now, which must not be deleted.
    fn has(&self, path: &str) -> bool {
        lock(&self.state).by_path.contains_key(&key(path))
    }

    fn recycle_or_delete(&self, path: &str) -> io::Result<()> {
        let drawings = drawings::files_for(&self.places.drawings, path);
        if !(self.host.recycle)(Path::new(path))? {
            std::fs::remove_file(path)?;
        }
        self.delete_drawings(drawings);
        Ok(())
    }

    fn delete_file(&self, path: &str) {
        if !paths::exists(path) {
            return;
        }
        let drawings = drawings::files_for(&self.places.drawings, path);
        match std::fs::remove_file(path) {
            Ok(()) => self.delete_drawings(drawings),
            Err(error) => (self.log())(&format!("history.file-delete: {}: {error}", paths::file_name(path))),
        }
    }

    fn delete_drawings(&self, drawings: Vec<PathBuf>) {
        for path in drawings {
            if let Err(error) = std::fs::remove_file(path) {
                (self.log())(&format!("drawings.delete: {error}"));
            }
        }
    }

    fn thumbnails(&self) -> PathBuf {
        self.places.folder.join("cache").join("thumbs")
    }

    fn video_thumbnails(&self) -> PathBuf {
        self.places.folder.join("cache").join("video-thumbs")
    }

    /// Where the small picture of a capture is or belongs. An edited capture gets a new one, and none is for a file
    /// that is not there.
    pub fn thumbnail(&self, entry: &Entry) -> Option<PathBuf> {
        let name = paths::stable_key(&entry.path);
        if entry.kind == Kind::Video {
            return Some(self.video_thumbnails().join(format!("{name}.jpg")));
        }
        let (size, written) = facts(&entry.path)?;
        Some(self.thumbnails().join(format!("{name}-{size:016X}-{written:016X}.png")))
    }

    /// Looks through the folders once for all of them, which with thousands takes seconds when done for each.
    fn delete_thumbnails(&self, captures: &[String]) {
        let keys: HashSet<_> = captures.iter().map(|path| paths::stable_key(path)).collect();
        for (folder, ending) in [(self.video_thumbnails(), "jpg"), (self.thumbnails(), "png")] {
            for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = paths::text(Path::new(&file.file_name()));
                // Pictures have their size and date after the key.
                if paths::ending(&name) == ending && keys.contains(paths::stem(&name).split('-').next().unwrap_or("")) {
                    if let Err(error) = std::fs::remove_file(file.path()) {
                        (self.log())(&format!("history.thumbnail-delete: {name}: {error}"));
                    }
                }
            }
        }
    }

    /// Lets go without saving anything, for one that could not be loaded.
    pub fn abandon(mut self) {
        self.abandoned = true;
    }
}

const PATIENCE_AT_THE_END: Duration = Duration::from_secs(10);

impl Drop for History {
    fn drop(&mut self) {
        if self.abandoned {
            return;
        }
        if let Err(error) = self.flush() {
            (self.log())(&format!("history.close: {error}"));
        }
        // What is not deleted now is not in history any more, so nothing would delete it later. But a recycle bin that
        // takes very long must not keep the app from ending.
        self.clean_up_for(PATIENCE_AT_THE_END);
    }
}

/// Throws a recording away that is not in history. Waits up to `patience` for the editor that was just closed, which
/// may still be reading it.
pub fn delete_recording(path: &Path, recycle: impl Fn(&Path) -> io::Result<bool>, patience: Duration) -> io::Result<()> {
    let start = Instant::now();
    while is_in_use(path) {
        if start.elapsed() >= patience {
            return Err(io::Error::new(io::ErrorKind::ResourceBusy, "Another app is still using this recording."));
        }
        std::thread::sleep(Duration::from_millis(100).min(patience));
    }
    if path.is_file() && !recycle(path)? {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(windows)]
fn is_in_use(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    // Fails when anyone else has it open.
    path.is_file() && std::fs::File::options().read(true).share_mode(0).open(path).is_err()
}

/// Elsewhere a file that is being read can be moved.
#[cfg(not(windows))]
fn is_in_use(_: &Path) -> bool {
    false
}

fn file(path: &str) -> io::Result<std::fs::Metadata> {
    std::fs::metadata(path).and_then(|file| if file.is_dir() { Err(io::ErrorKind::NotFound.into()) } else { Ok(file) })
}

pub(crate) fn created(file: &std::fs::Metadata) -> Moment {
    Moment::local(file.created().or_else(|_| file.modified()).unwrap_or(std::time::UNIX_EPOCH))
}

fn entry(path: &str, captured_at: Moment, width: i32, height: i32, size: u64, kind: Kind, provider: Option<&str>) -> Entry {
    Entry {
        file_name: paths::file_name(path).to_owned(),
        path: path.to_owned(),
        captured_at,
        width,
        height,
        size: size as i64,
        kind,
        upload_url: None,
        upload_provider: provider.map(str::to_owned),
        upload_error: None,
    }
}
