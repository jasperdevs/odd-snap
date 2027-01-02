//! History on a thread of its own, so nobody waits for the database. Things happen in the order they were asked for.

use crate::{drawings, files};
use oddsnap_core::log::Log;
use oddsnap_desktop::caught;
use oddsnap_history::{History, Host, Places, Retention};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// It gets nothing when history could not be read.
type Job = Box<dyn FnOnce(Option<&History>) + Send>;

enum Next {
    Do(Job),
    End,
}

/// Looking for captures whose file is gone takes a while.
const LOOK_AGAIN: Duration = Duration::from_secs(600);

pub struct Worker {
    jobs: Sender<Next>,
    thread: RefCell<Option<JoinHandle<()>>>,
}

impl Worker {
    /// History is read when it is first used.
    /// `changed` hears from its thread that something in history is different.
    pub fn new(places: Places, log: Arc<Log>, changed: impl Fn() + Send + 'static) -> Self {
        let (jobs, waiting) = channel();
        let thread = std::thread::spawn(move || work(&waiting, || places.clone(), &log, &changed));
        Self { jobs, thread: RefCell::new(Some(thread)) }
    }

    /// The jobs can come from every thread.
    pub fn jobs(&self) -> Jobs {
        Jobs(self.jobs.clone())
    }

    /// Waits until everything is written that was asked for by now. A window that is still there can have a [`Jobs`],
    /// so the end does not wait for those to be gone.
    pub fn end(&self) {
        let _ = self.jobs.send(Next::End);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.end();
    }
}

#[derive(Clone)]
pub struct Jobs(Sender<Next>);

impl Jobs {
    pub fn run(&self, job: impl FnOnce(&History) + Send + 'static) {
        self.send(Box::new(|history| {
            history.map(job);
        }));
    }

    /// It gets nothing when history could not be read.
    pub fn read(&self, job: impl FnOnce(Option<&History>) + Send + 'static) {
        self.send(Box::new(job));
    }

    /// Waits for what it gives. None when history could not be read.
    pub fn ask<T: Send + 'static>(&self, job: impl FnOnce(&History) -> T + Send + 'static) -> Option<T> {
        let (answer, wait) = channel();
        self.send(Box::new(move |history| {
            let _ = answer.send(history.map(job));
        }));
        wait.recv().ok().flatten()
    }

    fn send(&self, job: Job) {
        // After the end nobody does it any more.
        let _ = self.0.send(Next::Do(job));
    }
}

fn work(jobs: &Receiver<Next>, places: impl Fn() -> Places, log: &Arc<Log>, changed: &dyn Fn()) {
    let mut history: Option<History> = None;
    let mut version = None;
    let mut looked: Option<Instant> = None;
    let mut has_ended = false;
    while !has_ended {
        let mut next = jobs.recv().ok();
        has_ended = next.is_none();
        while let Some(now) = next {
            let Next::Do(job) = now else {
                has_ended = true;
                break;
            };
            if history.is_none() {
                history = open(places(), log);
            }
            // What goes wrong in one must not take history away from all that come after it.
            if let Err(why) = caught::attempt(|| job(history.as_ref())) {
                log.error(&format!("history.job: {why}"));
            }
            let now = history.as_ref().map(History::version);
            if std::mem::replace(&mut version, now) != now {
                changed();
            }
            // A moment later, so many changes are written at once.
            next = jobs.recv_timeout(Duration::from_millis(250)).ok();
        }
        let Some(history) = &history else { continue };
        if has_ended {
            // The end of history itself writes and cleans up, and does not wait for ever.
            break;
        }
        if let Err(error) = history.flush() {
            log.error(&format!("history.save: {error}"));
        }
        if looked.is_none_or(|time| time.elapsed() > LOOK_AGAIN) {
            looked = Some(Instant::now());
            history.prune_missing();
            drawings::clean_up(&places().drawings, log);
        }
        history.clean_up();
    }
}

fn open(places: Places, log: &Arc<Log>) -> Option<History> {
    let to = log.clone();
    let host = Host {
        now: Box::new(files::moment),
        recycle: Box::new(files::recycle),
        log: Box::new(move |what| to.warning(what)),
    };
    let history = History::new(places, host);
    match history.load() {
        Ok(()) => Some(history),
        Err(error) => {
            log.error(&format!("history.load: {error}"));
            // It would look empty, and be saved like that.
            history.abandon();
            None
        }
    }
}

/// How long history is kept, with the numbers of the settings file.
pub fn forget_old(jobs: &Jobs, retention: i64, recycle: bool) {
    let retention = Retention::from_number(retention as u64);
    if retention != Retention::Always {
        jobs.run(move |history| history.prune(retention, recycle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_after_what_was_asked_also_when_somebody_still_has_its_jobs() {
        let folder = std::env::temp_dir().join(format!("oddsnap_history_end_{}", std::process::id()));
        let places = Places { folder: folder.join("history"), drawings: folder.join("drawings"), earlier: Vec::new() };
        let log = Arc::new(Log::new(folder.join("logs"), files::now));
        let worker = Worker::new(places, log, || {});
        let kept = worker.jobs();
        let (did, wait) = channel();
        kept.read(move |_| did.send(()).unwrap());
        let (ended, end) = channel();
        std::thread::spawn(move || {
            drop(worker);
            ended.send(()).unwrap();
        });
        end.recv_timeout(Duration::from_secs(20)).expect("it waits for the jobs that are kept");
        assert_eq!(wait.try_recv(), Ok(()));
        assert_eq!(kept.ask(|_| ()), None);
        let _ = std::fs::remove_dir_all(folder);
    }
}
