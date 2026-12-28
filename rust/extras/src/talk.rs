//! Programs that stay open and answer, a line for each line.

use crate::{Programs, Ran, System};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub trait Talks: Programs + Send + Sync {
    fn open(&self, program: &Path, arguments: &[&str], variables: &[(&str, &str)]) -> io::Result<Box<dyn Talk>>;
}

/// One open program. It can be stopped from another thread while one waits for its answer.
pub trait Talk: Send + Sync {
    /// Does not wait for the program to read it.
    fn say(&self, line: &str);
    fn hear(&self, longest: Duration) -> Heard;
    fn has_ended(&self) -> bool;
    /// What it wrote about problems so far is not about the next question.
    fn forget_errors(&self);
    /// Waits until it is gone.
    fn stop(&self);
    /// The code it ended with, or -1 when it was ended or all was well, and what it wrote about problems.
    fn last_words(&self) -> Ran;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Line(String),
    NothingYet,
    /// It will say nothing more.
    Ended,
}

const MOST_ERRORS: usize = 256 * 1024;

struct Open {
    process: Mutex<Child>,
    /// Without it the input of the program is closed.
    say: Mutex<Option<Sender<String>>>,
    lines: Mutex<Receiver<String>>,
    errors: Arc<Mutex<Vec<u8>>>,
    errors_end: Mutex<Receiver<()>>,
}

impl Talks for System {
    fn open(&self, program: &Path, arguments: &[&str], variables: &[(&str, &str)]) -> io::Result<Box<dyn Talk>> {
        let mut command = Command::new(program);
        command.args(arguments).envs(variables.iter().copied()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        hide(&mut command);
        let mut process = command.spawn()?;
        let (input, output, errors) = (process.stdin.take(), process.stdout.take(), process.stderr.take());

        let (say, to_say) = channel::<String>();
        std::thread::spawn(move || {
            let Some(mut input) = input else { return };
            for line in to_say {
                if input.write_all(line.as_bytes()).and_then(|()| input.flush()).is_err() {
                    return;
                }
            }
        });
        let (heard, lines) = channel();
        std::thread::spawn(move || {
            let Some(output) = output else { return };
            let mut output = BufReader::new(output);
            let mut line = Vec::new();
            while matches!(output.read_until(b'\n', &mut line), Ok(1..)) {
                if heard.send(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_owned()).is_err() {
                    return;
                }
                line.clear();
            }
        });
        let said = Arc::new(Mutex::new(Vec::new()));
        let (_open, errors_end) = channel();
        let to = said.clone();
        std::thread::spawn(move || {
            let _open: Sender<()> = _open;
            let Some(mut errors) = errors else { return };
            let mut piece = [0; 4096];
            while let Ok(length @ 1..) = errors.read(&mut piece) {
                let mut said = crate::lock(&to);
                let room = MOST_ERRORS.saturating_sub(said.len()).min(length);
                said.extend_from_slice(&piece[..room]);
            }
        });
        Ok(Box::new(Open {
            process: Mutex::new(process),
            say: Mutex::new(Some(say)),
            lines: Mutex::new(lines),
            errors: said,
            errors_end: Mutex::new(errors_end),
        }))
    }
}

impl Open {
    fn wait(&self, longest: Duration) -> bool {
        let start = Instant::now();
        while !self.has_ended() {
            if start.elapsed() >= longest {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }
}

impl Talk for Open {
    fn say(&self, line: &str) {
        if let Some(say) = &*crate::lock(&self.say) {
            let _ = say.send(format!("{line}\n"));
        }
    }

    fn hear(&self, longest: Duration) -> Heard {
        match crate::lock(&self.lines).recv_timeout(longest) {
            Ok(line) => Heard::Line(line),
            Err(RecvTimeoutError::Timeout) => Heard::NothingYet,
            Err(RecvTimeoutError::Disconnected) => Heard::Ended,
        }
    }

    fn has_ended(&self) -> bool {
        !matches!(crate::lock(&self.process).try_wait(), Ok(None))
    }

    fn forget_errors(&self) {
        crate::lock(&self.errors).clear();
    }

    fn stop(&self) {
        if self.has_ended() {
            return;
        }
        // It ends by itself then. A launcher that started the real Python ends after it, so its files are free when this
        // returns, and after killing both they are not.
        *crate::lock(&self.say) = None;
        if self.wait(Duration::from_secs(1)) {
            return;
        }
        end(&mut crate::lock(&self.process));
        // Windows can hold on to files of a stopped process for a moment.
        std::thread::sleep(Duration::from_millis(500));
    }

    fn last_words(&self) -> Ran {
        self.stop();
        // This ends when the last program of it let go, also when a launcher started the real Python.
        let _ = crate::lock(&self.errors_end).recv_timeout(Duration::from_secs(2));
        let code = crate::lock(&self.process).try_wait().ok().flatten().and_then(|status| status.code());
        let errors = String::from_utf8_lossy(&crate::lock(&self.errors)).into_owned();
        Ran { code: code.filter(|code| *code != 0).unwrap_or(-1), output: String::new(), errors }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.stop();
    }
}

fn hide(command: &mut Command) {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    #[cfg(not(windows))]
    std::os::unix::process::CommandExt::process_group(command, 0);
}

/// With everything it started, such as the real Python behind the one of an environment.
fn end(process: &mut Child) {
    let id = process.id().to_string();
    let mut command = if cfg!(windows) { Command::new("taskkill") } else { Command::new("kill") };
    if cfg!(windows) {
        command.args(["/PID", &id, "/T", "/F"]);
    } else {
        command.args(["-KILL", "--", &format!("-{id}")]);
    }
    hide(&mut command);
    let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = process.kill();
    let _ = process.wait();
}
