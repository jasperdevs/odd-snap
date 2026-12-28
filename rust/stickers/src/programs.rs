//! Runs other programs and reads what they say. Only the graphics card option needs that.

use crate::{Error, Result};
use oddsnap_uploads::Stop;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub trait Programs {
    /// A program that can't be started has -1 as its code. `Err` is only for being stopped.
    fn run(&self, program: &Path, arguments: &[&str], variables: &[(&str, &str)], stop: &Stop) -> Result<Ran>;
}

/// What a program said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    pub code: i32,
    pub output: String,
    pub errors: String,
}

impl Ran {
    pub(crate) fn or(self, usual: &str) -> Result<Self> {
        if self.code == 0 { Ok(self) } else { Err(self.failure(usual)) }
    }

    /// What it said was wrong, or the usual text.
    pub(crate) fn failure(&self, usual: &str) -> Error {
        let said = [&self.errors, &self.output].into_iter().map(|text| text.trim()).find(|text| !text.is_empty());
        Error::new(said.unwrap_or(usual))
    }
}

/// The programs of this computer. They show no window.
pub struct System;

const MOST_SAID: usize = 256 * 1024;

impl Programs for System {
    fn run(&self, program: &Path, arguments: &[&str], variables: &[(&str, &str)], stop: &Stop) -> Result<Ran> {
        let mut command = Command::new(program);
        command.args(arguments).envs(variables.iter().copied()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        hide(&mut command);
        let mut process = match command.spawn() {
            Ok(process) => process,
            Err(error) => {
                let errors = format!("Could not start process '{}'. {error}", program.display());
                return Ok(Ran { code: -1, output: String::new(), errors });
            }
        };
        let (output, errors) = (process.stdout.take(), process.stderr.take());
        std::thread::scope(|scope| {
            let output = scope.spawn(|| listen(output, "stdout"));
            let errors = scope.spawn(|| listen(errors, "stderr"));
            let code = loop {
                if let Some(status) = process.try_wait()? {
                    break status.code().unwrap_or(-1);
                }
                if stop.is_over() {
                    end(&mut process);
                    return Err(Error::Stopped);
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            Ok(Ran { code, output: output.join().unwrap_or_default(), errors: errors.join().unwrap_or_default() })
        })
    }
}

/// Reads all of it, so the program never waits, but keeps only the start.
fn listen(from: Option<impl Read>, name: &str) -> String {
    let Some(mut from) = from else { return String::new() };
    let mut said = Vec::new();
    let _ = from.by_ref().take(MOST_SAID as u64).read_to_end(&mut said);
    let more = std::io::copy(&mut from, &mut std::io::sink()).unwrap_or(0);
    let mut said = String::from_utf8_lossy(&said).into_owned();
    if more > 0 {
        said += &format!("\n[OddSnap truncated {name} after {MOST_SAID} characters]");
    }
    said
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

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::Instant;

    fn run(command: &str, stop: &Stop) -> Result<Ran> {
        System.run(Path::new("cmd"), &["/d", "/c", command], &[("ODDSNAP_TEST", "hello")], stop)
    }

    #[test]
    fn reads_what_a_program_says() {
        let ran = run("echo %ODDSNAP_TEST%& echo bad 1>&2& exit 3", &Stop::default()).unwrap();
        assert_eq!((ran.code, ran.output.trim(), ran.errors.trim()), (3, "hello", "bad"));
        assert_eq!(ran.or("usual").unwrap_err(), Error::new("bad"));
        assert_eq!(Ran { code: 1, ..Ran::default() }.or("usual").unwrap_err(), Error::new("usual"));
        let missing = System.run(Path::new("oddsnap-no-such-program"), &[], &[], &Stop::default()).unwrap();
        assert_eq!(missing.code, -1);
    }

    #[test]
    fn stopping_ends_what_it_started_too() {
        let start = Instant::now();
        let stop = Stop::default().until(start + Duration::from_millis(300));
        // The ping has the same output, so this would wait for it if it went on.
        assert_eq!(run("ping -n 20 127.0.0.1", &stop), Err(Error::Stopped));
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}
