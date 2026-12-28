//! Ends the programs that were started from a folder.

use crate::files::is_inside;
use std::path::Path;

/// A program that runs.
#[derive(Clone, Debug, PartialEq)]
struct Process {
    id: i32,
    /// The file, and how it was called. The Python of an environment is a link to that of the system, so only the
    /// second one is in its folder.
    programs: Vec<String>,
}

impl Process {
    fn is_in(&self, folder: &Path) -> bool {
        self.programs.iter().any(|program| is_inside(Path::new(program), folder))
    }
}

/// From `ps -o pid=,command=`. The command has no quotes, so where the program ends is not known. For the folder that
/// makes no difference.
#[cfg(any(target_os = "macos", test))]
fn from_list(list: &str) -> Vec<Process> {
    let read = |line: &str| {
        let (id, command) = line.trim_start().split_once(' ')?;
        Some(Process { id: id.parse().ok()?, programs: vec![command.trim_start().to_owned()] })
    };
    list.lines().filter_map(read).collect()
}

/// From `/proc/<id>`: where `exe` leads, and what is in `cmdline`.
#[cfg(any(not(target_os = "macos"), test))]
fn from_parts(id: &str, file: Option<&Path>, command: &[u8]) -> Option<Process> {
    let id = id.parse().ok()?;
    let called = command.split(|byte| *byte == 0).next().filter(|called| !called.is_empty());
    let called = called.map(|called| String::from_utf8_lossy(called).into_owned());
    // Without a folder it was found in the path, and would look as if it was in the current folder.
    let called = called.filter(|called| called.starts_with('/'));
    let programs: Vec<_> = file.map(|file| file.to_string_lossy().into_owned()).into_iter().chain(called).collect();
    (!programs.is_empty()).then_some(Process { id, programs })
}

#[cfg(target_os = "macos")]
fn processes() -> Vec<Process> {
    let mut list = std::process::Command::new("/bin/ps");
    // Those of this user, also without a terminal.
    list.args(["-xww", "-o", "pid=,command="]).stdin(std::process::Stdio::null());
    list.output().map(|output| from_list(&String::from_utf8_lossy(&output.stdout))).unwrap_or_default()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn processes() -> Vec<Process> {
    let read = |entry: std::fs::DirEntry| {
        let folder = entry.path();
        // Those of another user can't be read.
        let command = std::fs::read(folder.join("cmdline")).unwrap_or_default();
        from_parts(entry.file_name().to_str()?, std::fs::read_link(folder.join("exe")).ok().as_deref(), &command)
    };
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(read).collect()
}

/// Ends every program that was started from this folder or one inside it. Otherwise one could write new files while they
/// are deleted.
#[cfg(unix)]
pub fn stop_programs_in(folder: &Path) {
    use std::time::{Duration, Instant};
    let own = std::process::id() as i32;
    let inside: Vec<i32> = processes().iter().filter(|process| process.id > 1 && process.id != own && process.is_in(folder)).map(|process| process.id).collect();
    // SAFETY: only takes numbers. One of another user is left alone by the system.
    let ended: Vec<i32> = inside.into_iter().filter(|id| unsafe { libc::kill(*id, libc::SIGKILL) } == 0).collect();
    let end = Instant::now() + Duration::from_secs(3);
    // SAFETY: 0 only asks whether it is there.
    while Instant::now() < end && ended.iter().any(|id| unsafe { libc::kill(*id, 0) } == 0) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_programs_is_read() {
        let list = "    1 /sbin/launchd\n  812 /Users/a/Library/Application Support/OddSnap/env/bin/python worker.py\n 9 \nbad\n";
        let all = from_list(list);
        assert_eq!(all.iter().map(|process| process.id).collect::<Vec<_>>(), [1, 812, 9]);
        let folder = Path::new("/Users/a/Library/Application Support/OddSnap");
        assert_eq!(all.iter().filter(|process| process.is_in(folder)).map(|process| process.id).collect::<Vec<_>>(), [812]);
        assert!(!all[1].is_in(Path::new("/Users/a/Library/Application Support/Odd")));
    }

    #[test]
    fn a_link_to_another_python_counts_for_its_folder() {
        let python = from_parts("77", Some(Path::new("/usr/bin/python3.12")), b"/home/a/.config/OddSnap/env/bin/python\0worker.py\0").unwrap();
        assert!(python.is_in(Path::new("/home/a/.config/OddSnap")) && !python.is_in(Path::new("/home/a/.config/Odd")));
        assert_eq!(from_parts("self", None, b"/a\0"), None);
        assert_eq!(from_parts("5", None, b"python\0"), None);
    }
}
