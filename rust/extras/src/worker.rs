//! Keeps the Python of one translator open between translations, because loading its model takes far longer than
//! translating. It is asked one thing at a time: a line of JSON goes in and a line comes back.

use crate::talk::{Heard, Talk, Talks};
use crate::{lock, Error, Ran, Result};
use oddsnap_stickers::turns::Gate;
use oddsnap_uploads::Stop;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The open model holds up to 1 GB of memory, so it goes again soon after the last translation.
pub const IDLE: Duration = Duration::from_secs(60);

/// How a program is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub variables: Vec<(&'static str, &'static str)>,
    /// What is said when it can't be started.
    pub failure: &'static str,
}

impl Command {
    pub fn run(&self, programs: &dyn Talks, stop: &Stop) -> Result<Ran> {
        let arguments: Vec<&str> = self.arguments.iter().map(String::as_str).collect();
        programs.run(&self.program, &arguments, &self.variables, stop)
    }
}

pub struct Worker(Arc<Inner>);

struct Inner {
    programs: Arc<dyn Talks>,
    command: Box<dyn Fn() -> Command + Send + Sync>,
    idle: Duration,
    gate: Gate,
    running: Mutex<Option<Arc<dyn Talk>>>,
    stops: AtomicUsize,
    /// When to close it, while a thread waits for that.
    close_at: Mutex<Option<Instant>>,
}

/// The worker may start again when the last of these is gone.
struct Stopped<'a>(&'a Inner);

impl Drop for Stopped<'_> {
    fn drop(&mut self) {
        self.0.stops.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Worker {
    pub fn new(programs: Arc<dyn Talks>, idle: Duration, command: impl Fn() -> Command + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner {
            programs,
            command: Box::new(command),
            idle,
            gate: Gate::default(),
            running: Mutex::default(),
            stops: AtomicUsize::new(0),
            close_at: Mutex::default(),
        }))
    }

    /// Waits. The answer looks like that of a program that ran for this one text.
    pub fn translate(&self, text: &str, from: &str, to: &str, stop: &Stop) -> Result<Ran> {
        let question = json!([text, from, to]).to_string();
        let worker = &*self.0;
        let turn = worker.gate.enter(stop)?;
        let answer = worker.answer(&question, stop);
        if answer.is_err() {
            // It is still busy with a text nobody waits for.
            worker.close();
        }
        drop(turn);
        self.close_later();
        answer
    }

    /// Waits. Changes the files of the translator: Windows does not let go of them while it is open.
    pub fn while_stopped<T>(&self, stop: &Stop, work: impl FnOnce() -> Result<T>) -> Result<T> {
        self.stop();
        // Let go in the other order, so the next translation can start it when it gets its turn.
        let stopped = Stopped(&self.0);
        let turn = self.0.gate.enter(stop)?;
        self.0.close();
        let done = work();
        drop(stopped);
        drop(turn);
        done
    }

    /// Waits until it is gone. For good, for when OddSnap ends or removes itself.
    pub fn stop(&self) {
        self.0.stops.fetch_add(1, Ordering::SeqCst);
        let running = lock(&self.0.running).clone();
        if let Some(running) = running {
            running.stop();
        }
    }

    fn close_later(&self) {
        let mut close_at = lock(&self.0.close_at);
        let has_thread = close_at.replace(Instant::now() + self.0.idle).is_some();
        if has_thread || lock(&self.0.running).is_none() {
            if !has_thread {
                *close_at = None;
            }
            return;
        }
        let worker = self.0.clone();
        std::thread::spawn(move || loop {
            let mut close_at = lock(&worker.close_at);
            let left = close_at.map_or(Duration::ZERO, |at| at.saturating_duration_since(Instant::now()));
            if left.is_zero() {
                *close_at = None;
                drop(close_at);
                // The translation that is busy now starts the wait again.
                if let Some(_turn) = worker.gate.try_enter() {
                    worker.close();
                }
                return;
            }
            drop(close_at);
            std::thread::sleep(left);
        });
    }
}

impl Inner {
    fn is_stopping(&self) -> bool {
        self.stops.load(Ordering::SeqCst) > 0
    }

    fn close(&self) -> Ran {
        let running = lock(&self.running).take();
        running.map_or(Ran { code: -1, ..Ran::default() }, |running| running.last_words())
    }

    fn answer(&self, question: &str, stop: &Stop) -> Result<Ran> {
        let mut can_retry = true;
        loop {
            let is_open = lock(&self.running).as_ref().is_some_and(|running| !running.has_ended());
            if !self.is_stopping() && !is_open {
                self.close();
                let command = (self.command)();
                let arguments: Vec<&str> = command.arguments.iter().map(String::as_str).collect();
                match self.programs.open(&command.program, &arguments, &command.variables) {
                    Ok(running) => *lock(&self.running) = Some(running.into()),
                    Err(error) => return Ok(Ran { code: -1, output: String::new(), errors: format!("{} {error}", command.failure) }),
                }
            }
            if self.is_stopping() {
                return Ok(self.close());
            }
            let Some(running) = lock(&self.running).clone() else { return Ok(self.close()) };
            match ask(&*running, question, stop)? {
                Some(answer) if answer.code == 0 || !answer.errors.is_empty() => return Ok(answer),
                // The reason is in what it wrote. Something broke, so the next translation starts fresh.
                Some(_) => return Ok(self.close()),
                None => {}
            }
            // It crashed, was stopped, or said something that is no answer.
            let ended = self.close();
            if !can_retry || self.is_stopping() {
                return Ok(ended);
            }
            can_retry = false;
        }
    }
}

fn ask(running: &dyn Talk, question: &str, stop: &Stop) -> Result<Option<Ran>> {
    running.forget_errors();
    running.say(question);
    loop {
        if stop.is_over() {
            return Err(Error::Stopped);
        }
        match running.hear(Duration::from_millis(50)) {
            Heard::Line(line) => return Ok(read_answer(&line)),
            Heard::NothingYet => {}
            Heard::Ended => return Ok(None),
        }
    }
}

fn read_answer(line: &str) -> Option<Ran> {
    let answer: Value = serde_json::from_str(line).ok()?;
    let answer = answer.as_object()?;
    let text = |value: &Value| if value.is_null() { Some(String::new()) } else { value.as_str().map(str::to_owned) };
    match answer.get("text") {
        Some(output) => Some(Ran { code: 0, output: text(output)?, errors: String::new() }),
        None => Some(Ran { code: 1, output: String::new(), errors: text(answer.get("error")?)? }),
    }
}

/// The script of a worker. The translator has a load() for everything that takes long, and a
/// translate(text, from_code, to_code).
pub fn script(translator: &str) -> String {
    SCRIPT.replace("{{translator}}", translator)
}

const SCRIPT: &str = r##"import json
import os
import queue
import sys
import threading
import traceback

# Libraries print too. What they print goes to stderr, so nothing but answers reaches OddSnap.
# They also look at stdin while they load, and on Windows that waits for the read below, so they get an empty one.
requests = os.fdopen(os.dup(0), "r", encoding="utf-8")
answers = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
os.dup2(2, 1)

{{translator}}

waiting = queue.Queue()

def read_requests():
    for line in requests:
        waiting.put(line)
    # OddSnap closed or crashed. This also stops a translation that is busy.
    os._exit(0)

threading.Thread(target=read_requests, daemon=True).start()

loaded = False
while True:
    text, from_code, to_code = json.loads(waiting.get())
    try:
        if not loaded:
            load()
            loaded = True
        translated = translate(text.replace("\r\n", "\n").replace("\r", "\n"), from_code, to_code)
        answer = {"text": str(translated).replace("\n", os.linesep)}
    except SystemExit as stop:
        answer = {"error": str(stop)}
    except BaseException:
        traceback.print_exc()
        answer = {"error": ""}
    answers.write(json.dumps(answer) + "\n")
    answers.flush()
"##;

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::testing::{wait_for, Folder};
    use crate::{Programs, System};

    /// Does what the text says, so no Python is needed. Every normal answer has the number of the process.
    const FAKE: &str = r#"
while ($null -ne ($line = [Console]::In.ReadLine())) {
    $request = ConvertFrom-Json $line; $text, $from, $to = $request
    switch -Wildcard ($text) {
        'crash' { [Console]::Error.WriteLine('it broke'); exit 7 }
        'garbage' { [Console]::Out.WriteLine('hello') }
        'number' { [Console]::Out.WriteLine('5') }
        'wrong' { [Console]::Out.WriteLine('{"error":"wrong language"}') }
        'hang*' { [IO.File]::WriteAllText($text.Substring(5), $PID); Start-Sleep 600 }
        default { [Console]::Out.WriteLine((ConvertTo-Json -Compress @{ text = "$PID|$from|$to|" + $text.Length })) }
    }
}"#;

    fn fake(idle: Duration) -> (Arc<Worker>, Arc<AtomicUsize>) {
        let starts = Arc::new(AtomicUsize::new(0));
        let count = starts.clone();
        let worker = Worker::new(Arc::new(System), idle, move || {
            count.fetch_add(1, Ordering::SeqCst);
            Command {
                program: "powershell".into(),
                arguments: ["-NoProfile", "-NonInteractive", "-InputFormat", "None", "-Command", FAKE].map(str::to_owned).into(),
                variables: Vec::new(),
                failure: "",
            }
        });
        (Arc::new(worker), starts)
    }

    fn ask(worker: &Worker, text: &str) -> Ran {
        worker.translate(text, "en", "fr", &Stop::default()).unwrap()
    }

    fn process(worker: &Worker) -> String {
        let answer = ask(worker, "hi");
        assert_eq!(answer.code, 0, "{answer:?}");
        answer.output.split('|').next().unwrap().to_owned()
    }

    fn is_running(process: &str) -> bool {
        System.run("tasklist".as_ref(), &["/NH", "/FI", &format!("PID eq {process}")], &[], &Stop::default()).unwrap().output.contains(process)
    }

    /// The process that hangs, and what waits for its answer.
    fn hang(worker: &Arc<Worker>, folder: &Folder, stop: &Stop) -> (String, std::thread::JoinHandle<Result<Ran>>) {
        let path = folder.path("process");
        let (worker, stop, text) = (worker.clone(), stop.clone(), format!("hang {}", path.display()));
        let busy = std::thread::spawn(move || worker.translate(&text, "en", "fr", &stop));
        let read = || std::fs::read_to_string(&path).unwrap_or_default();
        wait_for("a process that hangs", || !read().is_empty());
        (read(), busy)
    }

    #[test]
    fn one_process_answers_everything_and_mistakes_are_tried_once_more() {
        let (worker, starts) = fake(IDLE);
        // Only plain letters, since PowerShell does not read UTF-8 here. The real script does.
        let long = "e".repeat(300_000);
        let answers = std::thread::scope(|scope| {
            let asked = ["hi", "two\r\nlines", &long].map(|text| scope.spawn(|| ask(&worker, text)));
            asked.map(|answer| answer.join().unwrap().output.split_once('|').unwrap().1.to_owned())
        });
        assert_eq!(answers, ["en|fr|2", "en|fr|10", "en|fr|300000"]);
        assert_eq!(ask(&worker, "wrong"), Ran { code: 1, output: String::new(), errors: "wrong language".into() });
        assert_eq!(starts.load(Ordering::SeqCst), 1);

        for (text, error) in [("crash", "it broke"), ("garbage", ""), ("number", "")] {
            process(&worker);
            let before = starts.load(Ordering::SeqCst);
            let answer = ask(&worker, text);
            assert!(answer.code != 0 && answer.errors.trim() == error, "{answer:?}");
            assert_eq!(starts.load(Ordering::SeqCst), before + 1);
        }
        worker.stop();
    }

    #[test]
    fn stopping_ends_the_process_and_the_next_one_works() {
        let (worker, _) = fake(IDLE);
        let folder = Folder::new();
        let stop = Stop::default();
        let (busy, answer) = hang(&worker, &folder, &stop);
        // One that waits can be stopped alone.
        let short = Stop::default().until(Instant::now() + Duration::from_millis(100));
        assert_eq!(worker.translate("hi", "en", "fr", &short), Err(Error::Stopped));
        assert!(is_running(&busy) && !answer.is_finished());
        stop.cancel();
        assert_eq!(answer.join().unwrap(), Err(Error::Stopped));
        assert!(!is_running(&busy));
        process(&worker);
        worker.stop();
    }

    #[test]
    fn it_is_closed_while_its_files_change() {
        let (worker, starts) = fake(IDLE);
        let folder = Folder::new();
        let (busy, answer) = hang(&worker, &folder, &Stop::default());
        let next = worker.while_stopped(&Stop::default(), || {
            assert!(!is_running(&busy));
            let worker = worker.clone();
            let next = std::thread::spawn(move || process(&worker));
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(starts.load(Ordering::SeqCst), 1);
            Ok(next)
        });
        // The one that was busy is not started again behind the back of the change.
        assert_ne!(answer.join().unwrap().unwrap().code, 0);
        next.unwrap().join().unwrap();
        assert_eq!(starts.load(Ordering::SeqCst), 2);
        worker.stop();
    }

    #[test]
    fn it_closes_when_nothing_is_asked() {
        let (worker, _) = fake(Duration::from_millis(50));
        let first = process(&worker);
        wait_for("the end", || !is_running(&first));
        assert_ne!(process(&worker), first);
        wait_for("the second end", || lock(&worker.0.running).is_none());
    }

    #[test]
    fn a_program_that_is_missing_gives_the_usual_message() {
        let command = || Command { program: "oddsnap-no-such-program".into(), arguments: Vec::new(), variables: Vec::new(), failure: "Could not start Python." };
        let answer = ask(&Worker::new(Arc::new(System), IDLE, command), "hi");
        assert!(answer.code == -1 && answer.errors.starts_with("Could not start Python. "));
    }

    /// The real script with a small translator in it, on computers that have Python.
    #[test]
    fn what_libraries_print_stays_out_of_the_answers() {
        let own = |arguments: &[&str]| crate::python::users_own(&crate::ThisComputer, arguments);
        if own(&["--version"]).run(&System, &Stop::default()).unwrap().code != 0 {
            eprintln!("Python is not on this computer: not tested");
            return;
        }
        let small = r#"loads = 0
def load():
    global loads
    loads += 1
    print("loading")
    os.system("echo from another program")
    assert sys.stdin.read() == ""
def translate(text, from_code, to_code):
    print("noise")
    os.write(1, b"more noise\n")
    if text == "exit":
        raise SystemExit("Not supported.")
    if text == "fail":
        raise RuntimeError("No pack.")
    return f"{loads} {from_code} {to_code} {text!r}\n{text}""#;
        let worker = Worker::new(Arc::new(System), IDLE, move || own(&["-c", &script(small)]));
        assert_eq!(ask(&worker, "é\r\n日本 😀"), Ran { code: 0, output: "1 en fr 'é\\n日本 😀'\r\né\r\n日本 😀".into(), errors: String::new() });
        assert_eq!(ask(&worker, "exit"), Ran { code: 1, output: String::new(), errors: "Not supported.".into() });
        assert!(ask(&worker, "a").output.starts_with("1 en fr"));
        let failed = ask(&worker, "fail");
        assert!(failed.code != 0 && failed.errors.contains("noise") && failed.errors.trim().ends_with("RuntimeError: No pack."), "{failed:?}");
        assert_eq!(ask(&worker, "a").code, 0);
        worker.stop();
    }
}
