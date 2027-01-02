//! Other programs that do something for OddSnap.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Programs that a desktop starts do not always have the same PATH as those of a terminal.
pub fn find(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = ["/usr/local/bin", "/usr/bin", "/bin", "/snap/bin"].map(PathBuf::from);
    let is_program = |path: &Path| path.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0);
    std::env::split_paths(&path).filter(|folder| folder.is_absolute()).chain(usual).map(|folder| folder.join(name)).find(|path| is_program(path))
}

pub struct Said {
    pub is_good: bool,
    pub text: String,
    pub problem: String,
}

/// None when it could not start or takes longer than this. Then it is ended.
pub fn run(program: &Path, arguments: &[&str], most: Duration) -> Option<Said> {
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().ok()?;
    let listen = |from: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut from) = from {
                let _ = from.read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let text = listen(child.stdout.take().map(|from| Box::new(from) as Box<dyn Read + Send>));
    let problem = listen(child.stderr.take().map(|from| Box::new(from) as Box<dyn Read + Send>));
    let end = Instant::now() + most;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(3)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    Some(Said { is_good: status.success(), text: text.join().unwrap_or_default(), problem: problem.join().unwrap_or_default() })
}

/// What a small program of the desktop answers. None when it is missing or says no.
pub fn ask(program: &str, arguments: &[&str]) -> Option<String> {
    run(&find(program)?, arguments, Duration::from_secs(1)).filter(|said| said.is_good).map(|said| said.text)
}

/// Starts it, and does not wait for its end.
pub fn start(program: &str, arguments: &[&std::ffi::OsStr]) -> bool {
    start_and_look(program, arguments, Duration::ZERO)
}

/// Also false when it ends with a problem within this time.
pub fn start_and_look(program: &str, arguments: &[&std::ffi::OsStr], most: Duration) -> bool {
    let Some(program) = find(program) else { return false };
    let child = Command::new(program).args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else { return false };
    let end = Instant::now() + most;
    while Instant::now() < end {
        if let Ok(Some(status)) = child.try_wait() {
            return status.success();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // Somebody has to hear that it ended, or the system keeps it in its list.
    std::thread::spawn(move || child.wait());
    true
}
