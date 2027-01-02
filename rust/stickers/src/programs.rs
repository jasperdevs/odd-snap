//! Finds and runs other programs, and reads what they say. Only the graphics card option needs that here.

use crate::{Error, Result};
use oddsnap_uploads::Stop;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// Whose ways count. Everything that depends on it is tried on every system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Windows,
    Linux,
    Mac,
}

impl Kind {
    pub const HERE: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };

    /// At the start of a sentence. One name for all of Linux would be wrong.
    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "The system",
            Self::Mac => "macOS",
        }
    }
}

/// Where programs are. One that was started from the desktop knows fewer folders than a terminal.
fn folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|folder| !folder.as_os_str().is_empty()).collect();
    if cfg!(windows) {
        folders.extend(std::env::var_os("SystemRoot").map(PathBuf::from));
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    folders
}

/// The first of these folders that has the program.
///
/// The Python in /usr/bin of a Mac is not one: it opens a window that wants to install the tools for developers. The one
/// that comes with those is 3.9, which is too old anyway.
fn find_in(folders: impl IntoIterator<Item = PathBuf>, name: &str, kind: Kind) -> Option<PathBuf> {
    let is_trap = |folder: &Path| kind == Kind::Mac && name.starts_with("python") && folder == Path::new("/usr/bin");
    folders.into_iter().filter(|folder| !is_trap(folder)).map(|folder| folder.join(name)).find(|path| path.is_file())
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    find_in(folders(), name, Kind::HERE)
}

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
/// One that asked for a password belongs to the administrator then, and can't be ended.
const LONGEST_END: Duration = Duration::from_secs(5);
const LONGEST_LAST_WORDS: Duration = Duration::from_secs(2);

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
        let output = listen_aside(process.stdout.take(), "stdout");
        let errors = listen_aside(process.stderr.take(), "stderr");
        let code = loop {
            if let Some(status) = process.try_wait()? {
                break status.code().unwrap_or(-1);
            }
            if stop.is_over() {
                if !end(&mut process) {
                    // Somebody has to hear that it ended, or the system keeps it in its list.
                    std::thread::spawn(move || process.wait());
                }
                // Its files are free when the last program of it let go.
                let until = Instant::now() + LONGEST_LAST_WORDS;
                for said in [output, errors] {
                    let _ = said.recv_timeout(until.saturating_duration_since(Instant::now()));
                }
                return Err(Error::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        Ok(Ran { code, output: output.recv().unwrap_or_default(), errors: errors.recv().unwrap_or_default() })
    }
}

fn listen_aside(from: Option<impl Read + Send + 'static>, name: &'static str) -> Receiver<String> {
    let (said, hear) = channel();
    std::thread::spawn(move || said.send(listen(from, name)));
    hear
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

/// Shows no window. Elsewhere it and all that it starts become one group, which can be ended together.
pub fn hide(command: &mut Command) {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    #[cfg(not(windows))]
    std::os::unix::process::CommandExt::process_group(command, 0);
}

/// With everything it started, such as the real Python behind the one of an environment. It has to be one that `hide` was
/// for, and that did not end yet as far as this program knows. False when it goes on.
pub fn end(process: &mut Child) -> bool {
    #[cfg(windows)]
    {
        let mut command = Command::new("taskkill");
        command.args(["/PID", &process.id().to_string(), "/T", "/F"]);
        hide(&mut command);
        let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    #[cfg(not(windows))]
    if let Ok(group) = libc::pid_t::try_from(process.id()) {
        // SAFETY: only sends a signal. Nobody waited for the process, so its number is still its own.
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
    let _ = process.kill();
    let start = Instant::now();
    while matches!(process.try_wait(), Ok(None)) {
        if start.elapsed() >= LONGEST_END {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

#[cfg(test)]
mod finding {
    use super::*;

    #[test]
    fn a_program_is_in_the_first_folder_that_has_it() {
        let folder = crate::testing::Folder::new();
        let folders = ["a", "b", "c"].map(|name| folder.path(name));
        for place in &folders[1..] {
            std::fs::create_dir_all(place.join("python3")).unwrap();
            std::fs::write(place.join("brew"), b"").unwrap();
        }
        assert_eq!(find_in(folders.clone(), "brew", Kind::Linux), Some(folders[1].join("brew")));
        // A folder is no program.
        assert_eq!(find_in(folders, "python3", Kind::Linux), None);
        assert_eq!(find_program("oddsnap-no-such-program"), None);
    }

    /// Only where there is one, which is on Linux and a Mac.
    #[test]
    fn the_python_of_a_mac_that_opens_a_window_is_left_alone() {
        let place = || [PathBuf::from("/usr/bin")];
        assert_eq!(find_in(place(), "python3", Kind::Mac), None);
        assert_eq!(find_in(place(), "python3", Kind::Linux).is_some(), Path::new("/usr/bin/python3").is_file());
        assert_eq!(find_in(place(), "env", Kind::Mac).is_some(), Path::new("/usr/bin/env").is_file());
    }
}

/// The same as below with the shell of the other systems.
#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    fn run(command: &str, stop: &Stop) -> Result<Ran> {
        System.run(Path::new("sh"), &["-c", command], &[("ODDSNAP_TEST", "hello")], stop)
    }

    #[test]
    fn reads_what_a_program_says() {
        let ran = run("echo $ODDSNAP_TEST; echo bad >&2; exit 3", &Stop::default()).unwrap();
        assert_eq!((ran.code, ran.output.trim(), ran.errors.trim()), (3, "hello", "bad"));
        let missing = System.run(Path::new("oddsnap-no-such-program"), &[], &[], &Stop::default()).unwrap();
        assert_eq!(missing.code, -1);
    }

    #[test]
    fn stopping_ends_what_it_started_too() {
        let start = Instant::now();
        let stop = Stop::default().until(start + Duration::from_millis(300));
        // The number of what it started, so it can be looked for afterwards.
        let folder = crate::testing::Folder::new();
        let path = folder.path("number");
        assert_eq!(run(&format!("sleep 20 & echo $! > '{}'; wait", path.display()), &stop), Err(Error::Stopped));
        assert!(start.elapsed() < Duration::from_secs(2));
        let number: libc::pid_t = std::fs::read_to_string(path).unwrap().trim().parse().unwrap();
        let is_there = || {
            // SAFETY: signal 0 only asks.
            unsafe { libc::kill(number, 0) == 0 }
        };
        while is_there() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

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
