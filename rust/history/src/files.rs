//! Tells captures that were deleted from those on a drive that is not connected right now.

use crate::lock;
use crate::moment::utc_ticks;
use crate::paths::{self, key};
use oddsnap_core::at_once::each;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

const MANY_IN_ONE_FOLDER: usize = 8;
const OTHERS_PER_CAPTURE: usize = 8;
const MOST_THREADS: usize = 8;

/// Folders with too many other files, and how many captures they had. Windows needs a while for even the first name in
/// a very large one, so that is not tried every time.
static CROWDED: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

/// Size and `LastWriteTimeUtc.Ticks`.
pub(crate) type Facts = (u64, i64);

pub(crate) struct CaptureFiles {
    // Asking an offline network drive about every file on it would take minutes.
    connected: HashSet<String>,
    disconnected: HashSet<String>,
    // Those seen in the list of their folder, which says nothing about the ones that are not in here.
    listed: HashMap<String, Facts>,
}

impl CaptureFiles {
    /// Takes the captures it will be asked about. A folder with many of them is listed once, which takes a fraction of
    /// the time of asking about every file.
    pub fn new<'a>(captures: impl IntoIterator<Item = &'a str>) -> Self {
        let mut files = Self { connected: HashSet::new(), disconnected: HashSet::new(), listed: HashMap::new() };
        // On Linux and macOS asking is the fast way.
        if !cfg!(windows) {
            return files;
        }
        // Only the same spelling counts: whether another one is the same file depends on the system and the folder.
        let mut folders = HashMap::<&str, HashMap<&str, &str>>::new();
        for path in captures {
            let split = Path::new(path);
            if let (Some(folder), Some(name)) = (split.parent().and_then(Path::to_str), split.file_name().and_then(|n| n.to_str())) {
                folders.entry(folder).or_default().entry(name).or_insert(path);
            }
        }
        let mut many = vec![];
        for (folder, names) in folders {
            let before = lock(&CROWDED).as_ref().and_then(|crowded| crowded.get(folder).copied()).unwrap_or(0);
            // Windows drops a dot or space at the end, so another folder would be listed.
            if names.len() >= MANY_IN_ONE_FOLDER
                && names.len() > before * 2
                && Path::new(folder).is_absolute()
                && !folder.ends_with(['.', ' '])
                && files.is_connected(folder)
            {
                many.push((folder, names));
            }
        }
        // More than one at a time, because most of it is waiting for the system.
        let threads = many.len().min(MOST_THREADS);
        for (i, (found, result)) in each(many.len(), threads, |i| list(many[i].0, &many[i].1)).into_iter().enumerate() {
            files.listed.extend(found);
            if result.is_err() {
                // The rest is asked about one by one, unless the drive is gone by now.
                files.connected.remove(&root_key(many[i].0));
            }
        }
        files
    }

    /// Whether the drive of the file is there. Asks about each drive once.
    fn is_connected(&mut self, path: &str) -> bool {
        let root = root_key(path);
        if self.disconnected.contains(&root) {
            return false;
        }
        if self.connected.contains(&root) {
            return true;
        }
        let connected = root.is_empty() || paths::is_root_there(path);
        if connected { &mut self.connected } else { &mut self.disconnected }.insert(root);
        connected
    }

    /// Nothing when it is not there.
    pub fn find(&mut self, path: &str) -> Option<Facts> {
        if let Some(facts) = self.listed.get(path) {
            return Some(*facts);
        }
        self.is_connected(path).then(|| facts(path))?
    }

    pub fn exists(&self, path: &str) -> bool {
        self.listed.contains_key(path) || !self.disconnected.contains(&root_key(path)) && paths::exists(path)
    }

    /// Not when its drive is away: then it is still there, as far as anyone knows.
    pub fn is_deleted(&mut self, path: &str) -> bool {
        if self.exists(path) {
            return false;
        }
        let root = root_key(path);
        if root.is_empty() || !self.disconnected.contains(&root) && paths::is_root_there(path) {
            return true;
        }
        self.disconnected.insert(root);
        false
    }
}

/// Those of the captures that are in the folder. After an error it is what was found until then.
fn list(folder: &str, names: &HashMap<&str, &str>) -> (Vec<(String, Facts)>, std::io::Result<()>) {
    let mut listed = Vec::with_capacity(names.len());
    let (mut left, mut others) = (names.len(), names.len() * OTHERS_PER_CAPTURE);
    let mut look = || {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name();
            match name.to_str().and_then(|name| names.get(name)) {
                // Links are asked about like the rest.
                Some(path) if entry.file_type()?.is_file() => {
                    let facts = entry.metadata()?;
                    listed.push(((*path).to_owned(), (facts.len(), facts.modified().map_or(0, utc_ticks))));
                    left -= 1;
                    if left == 0 {
                        break;
                    }
                }
                // Among very many other files, asking about each capture is faster.
                _ if others == 0 => {
                    lock(&CROWDED).get_or_insert_default().insert(folder.to_owned(), names.len());
                    break;
                }
                _ => others -= 1,
            }
        }
        Ok(())
    };
    let result = look();
    (listed, result)
}

fn root_key(path: &str) -> String {
    if let (true, [letter, b':', b'\\', ..]) = (cfg!(windows), path.as_bytes()) {
        if letter.is_ascii_alphabetic() {
            return format!("{}:\\", letter.to_ascii_uppercase() as char);
        }
    }
    key(&paths::text(&paths::root(path)))
}

pub(crate) fn facts(path: &str) -> Option<Facts> {
    let file = std::fs::metadata(path).ok().filter(|file| !file.is_dir())?;
    Some((file.len(), file.modified().map_or(0, utc_ticks)))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::tests::Folder;

    fn pictures(folder: &Folder, count: usize, prefix: &str) -> Vec<String> {
        (0..count).map(|i| folder.file(&format!(r"shots\{prefix}{i}.png"), "picture")).collect()
    }

    fn all(paths: &[String]) -> CaptureFiles {
        CaptureFiles::new(paths.iter().map(String::as_str))
    }

    fn delete(paths: &[String]) {
        paths.iter().for_each(|path| std::fs::remove_file(path).unwrap());
    }

    #[test]
    fn many_in_one_folder_are_not_asked_about_one_by_one() {
        let folder = Folder::new();
        let paths = pictures(&folder, 40, "p");
        let mut files = all(&paths);
        // Seen before this, so an answer from now would be another one.
        delete(&paths);
        assert!(paths.iter().all(|path| !files.is_deleted(path) && files.find(path).unwrap().0 == 7));
        let mut now = all(&paths);
        assert!(paths.iter().all(|path| now.is_deleted(path)));
    }

    #[test]
    fn other_folders_are_not_listed_to_the_end() {
        for (captures, others) in [(5, 0), (40, 1000)] {
            let folder = Folder::new();
            let paths = pictures(&folder, captures, "z");
            let others = pictures(&folder, others, "a");
            let mut files = all(&paths);
            // A crowded folder is not tried again, even when it is not crowded any more.
            delete(&others);
            let mut again = all(&paths);
            delete(&paths);
            assert!(paths.iter().all(|path| files.is_deleted(path)));
            assert!(paths.iter().all(|path| again.is_deleted(path)));
        }
    }

    #[test]
    fn every_answer_is_what_the_file_itself_says() {
        let folder = Folder::new();
        let mut paths = pictures(&folder, 40, "p");
        std::fs::remove_file(&paths[2]).unwrap();
        std::fs::write(&paths[4], "").unwrap();
        std::fs::create_dir(folder.path(r"shots\folder.png")).unwrap();
        for change in [|p: &str| p.to_uppercase(), |p: &str| format!("{p}."), |p: &str| p.replace('\\', "/"), |p: &str| p.replace("shots", r"shots\..\shots"), |p: &str| p.replace("shots", "none"), |p: &str| p.replace("shots", "shots*"), |p: &str| paths::file_name(p).to_owned()] {
            for i in 0..40 {
                paths.push(change(&paths[i]));
            }
        }
        paths.extend([folder.path(r"shots\folder.png"), String::new(), " ".into(), "C:".into()]);
        let mut files = all(&paths);
        for path in &paths {
            assert_eq!(files.exists(path), paths::exists(path), "{path}");
            assert_eq!(files.is_deleted(path), !paths::exists(path), "{path}");
            assert_eq!(files.find(path), facts(path), "{path}");
        }
    }

    #[test]
    fn a_drive_that_is_not_there_loses_nothing() {
        let drive = crate::tests::missing_drive();
        let paths: Vec<_> = (0..40).map(|i| format!(r"{drive}shots\p{i}.png")).collect();
        let mut files = all(&paths);
        assert!(paths.iter().all(|path| !files.is_deleted(path) && files.find(path).is_none()));
    }
}
