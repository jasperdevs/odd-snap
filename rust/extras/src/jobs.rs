//! Installs and removals that go on while the user does something else. How each one ended is kept in a file, the same
//! one as in the C# app, so the settings still know it after a restart.

use crate::threads::Threads;
use crate::{lock, Log, Message, Result};
use oddsnap_uploads::{Stop, Translate};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Cancel takes the place of Install, so the second half of a double-click lands on it.
pub(crate) const DOUBLE_CLICK: Duration = Duration::from_millis(700);
const LONGEST_STATUS: usize = 120;
const LONGEST_DETAIL: usize = 260;
const LONGEST_ERROR: usize = 160;

/// What a job is called and what is said about it, in English.
#[derive(Clone, Debug, Default)]
pub struct Job {
    pub key: String,
    pub label: String,
    pub starting: String,
    pub success_title: String,
    pub success_text: String,
    pub failure_title: String,
    /// "Ready" when it is empty.
    pub success_status: String,
    /// True for installs, false for removals, which must finish.
    pub can_cancel: bool,
    /// Keeps the error in one short line.
    pub short_error: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub key: String,
    pub label: String,
    pub is_running: bool,
    pub status: String,
    /// Nothing while it runs and after it was canceled.
    pub succeeded: Option<bool>,
    pub error: Option<String>,
}

/// Told on the thread of the job, or on the one that started it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Changed(String),
    /// After `Changed`.
    Ended(String),
    Message(Message),
    Log(Log),
}

struct State {
    shown: Snapshot,
    running: Option<(Stop, bool, Instant)>,
}

struct Inner {
    path: PathBuf,
    translate: Arc<Translate>,
    report: Box<dyn Fn(News) + Send + Sync>,
    threads: Threads,
    all: Mutex<BTreeMap<String, State>>,
    /// Whoever writes the file has this. It is true when the user was told that it does not work.
    file: Mutex<bool>,
}

#[derive(Clone)]
pub struct Jobs(Arc<Inner>);

impl Jobs {
    /// `data` is the folder of the settings.
    pub fn new(data: &Path, translate: Arc<Translate>, threads: Threads, report: impl Fn(News) + Send + Sync + 'static) -> Self {
        let jobs = Self(Arc::new(Inner {
            path: data.join("runtime-jobs.json"),
            translate,
            report: Box::new(report),
            threads,
            all: Mutex::default(),
            file: Mutex::new(false),
        }));
        jobs.load();
        jobs
    }

    /// False when it runs already, or the app is about to end. `work` gets a way to say how far it is.
    pub fn start(&self, job: Job, work: impl FnOnce(&mut (dyn FnMut(&str) + Send), &Stop) -> Result<()> + Send + 'static) -> bool {
        let stop = Stop::default();
        let key = job.key.clone();
        let mut all = lock(&self.0.all);
        if all.get(&key).is_some_and(|state| state.shown.is_running) {
            return false;
        }
        let shown = Snapshot {
            key: key.clone(), label: job.label.clone(), is_running: true, status: job.starting.clone(), succeeded: None, error: None,
        };
        let before = all.insert(key.clone(), State { shown, running: Some((stop.clone(), job.can_cancel, Instant::now())) });
        let jobs = self.clone();
        let started = self.0.threads.start(&stop.clone(), move || jobs.run(&job, work, &stop));
        if !started {
            match before {
                Some(before) => all.insert(key, before),
                None => all.remove(&key),
            };
            return false;
        }
        drop(all);
        self.tell(News::Changed(key));
        true
    }

    fn run(&self, job: &Job, work: impl FnOnce(&mut (dyn FnMut(&str) + Send), &Stop) -> Result<()>, stop: &Stop) {
        self.save();
        self.log(false, "runtime-jobs.start", format!("{}: {}", job.key, job.starting));
        let mut progress = |text: &str| {
            let status = shorter(&one_line(text, &job.starting), LONGEST_STATUS);
            let changed = lock(&self.0.all).get_mut(&job.key).is_some_and(|state| std::mem::replace(&mut state.shown.status, status.clone()) != status);
            if changed {
                self.save();
                self.tell(News::Changed(job.key.clone()));
            }
        };
        let result = work(&mut progress, stop);
        let ready = if job.success_status.is_empty() { "Ready" } else { &job.success_status };
        let (status, succeeded, error) = match result {
            Ok(()) => (ready, Some(true), None),
            // An installer that was stopped reports all kinds of errors. Stopping it was a choice, not a failure.
            Err(_) if stop.is_over() => ("Not installed", None, None),
            Err(error) => {
                let error = error.to_string();
                ("Failed. Retry from Settings.", Some(false), Some(if job.short_error { short_error(&error) } else { error }))
            }
        };
        if let Some(state) = lock(&self.0.all).get_mut(&job.key) {
            state.running = None;
            state.shown = Snapshot { is_running: false, status: status.to_owned(), succeeded, error: error.clone(), ..state.shown.clone() };
        }
        self.save();
        self.tell(News::Changed(job.key.clone()));
        self.tell(News::Ended(job.key.clone()));
        match (succeeded, error) {
            (Some(true), _) => {
                self.log(false, "runtime-jobs.complete", format!("{}: {ready}", job.key));
                self.tell(News::Message(Message::new(&job.success_title, &job.success_text)));
            }
            (None, _) => self.log(false, "runtime-jobs.cancelled", job.key.clone()),
            (_, error) => {
                let error = error.unwrap_or_default();
                self.log(true, "runtime-jobs.complete", format!("{}: {error}", job.key));
                let text = self.failure_text(job, &error);
                self.tell(News::Message(Message { is_error: true, job: Some(job.key.clone()), ..Message::new(&job.failure_title, &text) }));
            }
        }
    }

    fn failure_text(&self, job: &Job, error: &str) -> String {
        let advice = if job.failure_title.to_lowercase().contains("uninstall") {
            "Close anything using {0}, then retry from Settings."
        } else {
            "Check Settings and retry {0}."
        };
        let advice = (self.0.translate)(advice).replace("{0}", &job.label);
        let detail = one_line(error, "Unknown error.");
        let short = shorter(&detail, LONGEST_DETAIL);
        let more = if short == detail { "" } else { "\nDetails were shortened; check Settings or logs for the full output." };
        format!("{advice}\n{short}{more}")
    }

    pub fn are_running(&self) -> bool {
        lock(&self.0.all).values().any(|state| state.shown.is_running)
    }

    pub fn can_cancel(&self, key: &str) -> bool {
        lock(&self.0.all).get(key).is_some_and(|state| matches!(&state.running, Some((stop, true, _)) if !stop.is_over()))
    }

    /// Stops an install. False when there is nothing to stop.
    pub fn cancel(&self, key: &str) -> bool {
        let all = lock(&self.0.all);
        let Some(Some((stop, true, started))) = all.get(key).map(|state| &state.running) else { return false };
        let stop = (started.elapsed() >= DOUBLE_CLICK).then(|| stop.clone());
        drop(all);
        if let Some(stop) = stop {
            stop.cancel();
        }
        true
    }

    pub fn snapshot(&self, key: &str) -> Option<Snapshot> {
        lock(&self.0.all).get(key).map(|state| state.shown.clone())
    }

    fn tell(&self, news: News) {
        (self.0.report)(news);
    }

    fn log(&self, is_error: bool, about: &'static str, text: String) {
        self.tell(News::Log(Log { is_error, about, text }));
    }

    fn load(&self) {
        let path = &self.0.path;
        let read = match fs::read_to_string(path) {
            Ok(text) => read(text.trim_start_matches('\u{feff}')),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => None,
        };
        let Some(mut read) = read else {
            let mut bad = path.clone().into_os_string();
            bad.push(".bad");
            let moved = fs::rename(path, bad);
            self.log(true, "runtime-jobs.load", format!("The states of jobs could not be read. Moved away: {}.", moved.is_ok()));
            return;
        };
        let mut was_interrupted = false;
        for state in read.iter_mut().filter(|state| state.is_running) {
            was_interrupted = true;
            state.is_running = false;
            state.succeeded = Some(false);
            state.status = "Interrupted. Retry from Settings.".to_owned();
            let label = if state.label.trim().is_empty() { "runtime setup" } else { &state.label };
            let text = "{0} was interrupted because OddSnap closed before it finished. Retry from Settings.";
            state.error = Some((self.0.translate)(text).replace("{0}", label));
        }
        *lock(&self.0.all) = read.into_iter().map(|shown| (shown.key.clone(), State { shown, running: None })).collect();
        if was_interrupted {
            self.save();
        }
    }

    fn save(&self) {
        // Before looking at the states, so the last one that writes has the newest.
        let mut was_told = lock(&self.0.file);
        let all: Vec<Value> = lock(&self.0.all).values().map(|state| write(&state.shown)).collect();
        match replace(&self.0.path, &format!("{:#}", Value::Array(all))) {
            Ok(()) => *was_told = false,
            Err(error) => {
                self.log(true, "runtime-jobs.persist", error.to_string());
                if !std::mem::replace(&mut *was_told, true) {
                    let text = "Runtime setup can continue, but its status may not survive restart. Check Settings and retry if needed.";
                    self.tell(News::Message(Message { is_error: true, ..Message::new("Runtime status not saved", text) }));
                }
            }
        }
    }
}

fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let done = fs::write(&temporary, text).and_then(|()| oddsnap_core::patient::rename(&temporary, path));
    if done.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    done
}

fn write(state: &Snapshot) -> Value {
    json!({
        "Key": state.key,
        "Label": state.label,
        "IsRunning": state.is_running,
        "Status": state.status,
        "LastSucceeded": state.succeeded,
        "LastError": state.error,
    })
}

/// Nothing when it is not a file of these.
fn read(text: &str) -> Option<Vec<Snapshot>> {
    let all: Value = serde_json::from_str(text).ok()?;
    if all.is_null() {
        return Some(Vec::new());
    }
    let text = |value: &Value| match value {
        Value::Null => Some(None),
        Value::String(text) => Some(Some(text.clone())),
        _ => None,
    };
    let is = |value: &Value| if value.is_null() { Some(None) } else { value.as_bool().map(Some) };
    let read = |item: &Value| {
        item.as_object()?;
        Some(Snapshot {
            key: text(&item["Key"])?.unwrap_or_default(),
            label: text(&item["Label"])?.unwrap_or_default(),
            is_running: is(&item["IsRunning"])?.unwrap_or_default(),
            status: text(&item["Status"])?.unwrap_or_default(),
            succeeded: is(&item["LastSucceeded"])?,
            error: text(&item["LastError"])?,
        })
    };
    let all: Option<Vec<Snapshot>> = all.as_array()?.iter().map(read).collect();
    Some(all?.into_iter().filter(|state| !state.key.trim().is_empty()).collect())
}

fn one_line(text: &str, usual: &str) -> String {
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = if text.trim().is_empty() { words(usual) } else { words(text) };
    if line.is_empty() { "Working...".to_owned() } else { line }
}

pub(crate) fn shorter(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.to_owned();
    }
    let start: String = text.chars().take(longest - 3).collect();
    format!("{}...", start.trim_end())
}

fn short_error(error: &str) -> String {
    shorter(&one_line(error, "Unknown error"), LONGEST_ERROR)
}

fn first_failure<'a>(all: &[Option<&'a Snapshot>]) -> Option<(&'a Snapshot, &'a str)> {
    all.iter().flatten().filter(|state| state.succeeded == Some(false)).find_map(|state| {
        let error = state.error.as_deref()?.trim();
        (!error.is_empty()).then_some((*state, error))
    })
}

/// The error of the first one that failed.
pub fn failure(all: &[Option<&Snapshot>]) -> Option<String> {
    first_failure(all).map(|(_, error)| error.to_owned())
}

/// The same with more about it, to copy.
pub fn failure_details(all: &[Option<&Snapshot>]) -> Option<String> {
    let new_line = if cfg!(windows) { "\r\n" } else { "\n" };
    first_failure(all).map(|(state, error)| [&format!("{} failed", state.label), &format!("Status: {}", state.status), "Details:", error].join(new_line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{wait_for, Folder};
    use crate::{other, Error};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;

    fn job(can_cancel: bool) -> Job {
        let [key, label, starting, success_title, success_text, failure_title] = ["runtime:x", "Thing", "Installing", "Ready", "Installed", "Failed"].map(str::to_owned);
        Job { key, label, starting, success_title, success_text, failure_title, can_cancel, ..Job::default() }
    }

    /// Waits for the last write before the folder is deleted.
    struct Closing(Jobs);

    impl std::ops::Deref for Closing {
        type Target = Jobs;

        fn deref(&self) -> &Jobs {
            &self.0
        }
    }

    impl Drop for Closing {
        fn drop(&mut self) {
            self.0 .0.threads.close(Duration::from_secs(10));
        }
    }

    fn jobs(folder: &Folder) -> (Closing, Arc<Mutex<Vec<News>>>) {
        let news: Arc<Mutex<Vec<News>>> = Arc::default();
        let all = news.clone();
        (Closing(Jobs::new(&folder.0, Arc::new(oddsnap_uploads::english), Threads::default(), move |one| lock(&all).push(one))), news)
    }

    fn end(jobs: &Jobs) -> Snapshot {
        wait_for("the end of the job", || !jobs.snapshot("runtime:x").unwrap().is_running);
        jobs.snapshot("runtime:x").unwrap()
    }

    fn message(news: &Mutex<Vec<News>>) -> Option<Message> {
        let find = || lock(news).iter().find_map(|news| if let News::Message(message) = news { Some(message.clone()) } else { None });
        wait_for("a message", || find().is_some());
        find()
    }

    #[test]
    fn an_install_can_be_canceled_and_is_not_a_failure() {
        let folder = Folder::new();
        let (jobs, news) = jobs(&folder);
        let work = |_: &mut (dyn FnMut(&str) + Send), stop: &Stop| {
            wait_for("a stop", || stop.is_over());
            Err(other("the installer was stopped"))
        };
        assert!(jobs.start(job(true), work));
        assert!(!jobs.start(job(true), work));
        // The second half of a double-click on Install does not cancel.
        assert!(jobs.cancel("runtime:x") && jobs.can_cancel("runtime:x"));
        std::thread::sleep(DOUBLE_CLICK);
        assert!(jobs.cancel("runtime:x") && !jobs.can_cancel("runtime:x"));
        let ended = end(&jobs);
        assert_eq!((ended.succeeded, ended.error, ended.status.as_str()), (None, None, "Not installed"));
        assert!(!jobs.cancel("runtime:x"));
        assert!(lock(&news).iter().all(|news| !matches!(news, News::Message(_))));
    }

    #[test]
    fn removing_something_cannot_be_canceled() {
        let folder = Folder::new();
        let (jobs, news) = jobs(&folder);
        let (go_on, wait) = channel();
        jobs.start(job(false), move |progress, _| {
            progress(&format!(" two\r\n lines {}", "x".repeat(200)));
            wait.recv().unwrap();
            Ok(())
        });
        wait_for("progress", || jobs.snapshot("runtime:x").unwrap().status.starts_with("two lines xxx"));
        assert_eq!(jobs.snapshot("runtime:x").unwrap().status.len(), LONGEST_STATUS);
        assert!(!jobs.can_cancel("runtime:x") && !jobs.cancel("runtime:x"));
        go_on.send(()).unwrap();
        assert_eq!((end(&jobs).status, end(&jobs).succeeded), ("Ready".to_owned(), Some(true)));
        assert_eq!(message(&news), Some(Message::new("Ready", "Installed")));
    }

    #[test]
    fn a_failure_is_told_and_kept() {
        let folder = Folder::new();
        let (first, news) = jobs(&folder);
        let long = format!("no\nspace {}", "y".repeat(400));
        let error = long.clone();
        first.start(Job { failure_title: "Thing uninstall failed".into(), ..job(false) }, move |_, _| Err(other(error)));
        assert_eq!(end(&first).error, Some(long));
        let told = message(&news).unwrap();
        assert!(told.is_error && told.job.as_deref() == Some("runtime:x"));
        assert!(told.text.starts_with("Close anything using Thing, then retry from Settings.\nno space yyy") && told.text.contains("...\nDetails were shortened"));
        let state = end(&first);
        assert_eq!(failure(&[None, Some(&state)]), state.error);
        assert!(failure_details(&[Some(&state)]).unwrap().starts_with("Thing failed"));
        wait_for("the file", || jobs(&folder).0.snapshot("runtime:x").is_some_and(|state| state.succeeded == Some(false)));

        first.start(Job { short_error: true, ..job(true) }, |_, _| Err(other("z\n".repeat(200))));
        wait_for("a short error", || first.snapshot("runtime:x").unwrap().error.is_some_and(|error| error.starts_with("z z") && error.len() == LONGEST_ERROR));
    }

    /// The file is as the C# app writes it.
    #[test]
    fn one_that_was_interrupted_says_so() {
        let folder = Folder::new();
        folder.write("runtime-jobs.json", b"[\r\n  {\r\n    \"Key\": \"runtime:x\",\r\n    \"Label\": \"Thing\",\r\n    \"IsRunning\": true,\r\n    \"Status\": \"Installing\",\r\n    \"LastSucceeded\": null,\r\n    \"LastError\": null\r\n  },{\"Key\":\" \"}\r\n]");
        for _ in 0..2 {
            let state = jobs(&folder).0.snapshot("runtime:x").unwrap();
            assert_eq!((state.is_running, state.succeeded, state.status.as_str()), (false, Some(false), "Interrupted. Retry from Settings."));
            assert_eq!(state.error.as_deref(), Some("Thing was interrupted because OddSnap closed before it finished. Retry from Settings."));
        }
        for bad in ["{", "[1]", "[{\"Key\":\"a\",\"IsRunning\":\"yes\"}]"] {
            folder.write("runtime-jobs.json", bad.as_bytes());
            assert_eq!(jobs(&folder).0.snapshot("a"), None);
            assert_eq!(std::fs::read(folder.path("runtime-jobs.json.bad")).unwrap(), bad.as_bytes());
        }
    }

    #[test]
    fn closing_ends_everything_and_nothing_starts_after_it() {
        let folder = Folder::new();
        let (jobs, _) = jobs(&folder);
        let was_stopped = Arc::new(AtomicBool::new(false));
        let mark = was_stopped.clone();
        jobs.start(job(false), move |_, stop| {
            wait_for("a stop", || stop.is_over());
            mark.store(true, Ordering::Relaxed);
            Err(Error::Stopped)
        });
        assert!(jobs.0 .0.threads.close(Duration::from_secs(10)));
        assert!(was_stopped.load(Ordering::Relaxed));
        assert!(!jobs.start(job(true), |_, _| Ok(())));
        assert_eq!(jobs.snapshot("runtime:x").unwrap().status, "Not installed");
    }

    #[test]
    fn a_file_that_cannot_be_written_is_told_once() {
        let folder = Folder::new();
        folder.write("file", b"");
        let news: Arc<Mutex<Vec<News>>> = Arc::default();
        let all = news.clone();
        let jobs = Jobs::new(&folder.path("file"), Arc::new(oddsnap_uploads::english), Threads::default(), move |one| lock(&all).push(one));
        jobs.start(job(true), |_, _| Ok(()));
        end(&jobs);
        wait_for("both messages", || lock(&news).iter().filter(|news| matches!(news, News::Message(_))).count() == 2);
        assert_eq!(message(&news).unwrap().title, "Runtime status not saved");
    }
}
