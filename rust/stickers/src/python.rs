//! Finds a Python that ONNX Runtime works with, and installs one if there is none.

use crate::programs::{Programs, Ran};
use crate::{Error, Result};
use oddsnap_uploads::{Stop, Translate};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The best first.
const VERSIONS: [&str; 4] = ["3.14", "3.13", "3.12", "3.11"];
const LONGEST_INSTALL: Duration = Duration::from_secs(15 * 60);

/// A Python of this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Python {
    version: String,
    program: PathBuf,
    /// The launcher of Windows takes the version first.
    first: Option<String>,
}

impl Python {
    pub fn run(&self, programs: &dyn Programs, arguments: &[&str], stop: &Stop) -> Result<Ran> {
        let all: Vec<&str> = self.first.as_deref().into_iter().chain(arguments.iter().copied()).collect();
        programs.run(&self.program, &all, &[], stop)
    }
}

/// The Python of an environment of its own.
pub fn python_in(environment: &Path) -> PathBuf {
    environment.join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" })
}

/// The best one there is, or a text that says what is missing.
pub fn find(programs: &dyn Programs, stop: &Stop) -> Result<std::result::Result<Python, String>> {
    let mut found = list(programs, stop)?;
    if found.is_empty() && cfg!(windows) {
        let only = Python { version: String::new(), program: launcher(), first: Some("-3".to_owned()) };
        let ran = only.run(programs, &["--version"], stop)?;
        let version = ran.output.trim().strip_prefix("Python ").unwrap_or_default().split('.').take(2).collect::<Vec<_>>().join(".");
        if ran.code == 0 && VERSIONS.contains(&version.as_str()) {
            return Ok(Ok(only));
        }
    }
    if let Some(best) = VERSIONS.iter().find_map(|version| found.iter().position(|python| python.version == *version)) {
        return Ok(Ok(found.swap_remove(best)));
    }
    let mut versions: Vec<String> = found.into_iter().map(|python| python.version).collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions.dedup();
    Ok(Err(if versions.is_empty() {
        "OddSnap needs Python 3.11, 3.12, 3.13, or 3.14 installed to set up the local sticker runtime.".to_owned()
    } else {
        format!("OddSnap needs Python 3.11, 3.12, 3.13, or 3.14 to set up the local sticker runtime. Found: {}.", versions.join(", "))
    }))
}

/// The folders where programs are. One that was started from the desktop knows fewer than a terminal.
fn folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|folder| !folder.as_os_str().is_empty()).collect();
    if cfg!(windows) {
        folders.extend(std::env::var_os("SystemRoot").map(PathBuf::from));
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    folders
}

fn program(name: &str) -> Option<PathBuf> {
    folders().into_iter().map(|folder| folder.join(name)).find(|path| path.is_file())
}

/// One that was installed while OddSnap runs is not in its folders until it starts again.
fn launcher() -> PathBuf {
    let own = std::env::var_os("LOCALAPPDATA").map(|folder| Path::new(&folder).join("Programs/Python/Launcher/py.exe"));
    own.filter(|own| program("py.exe").is_none() && own.is_file()).unwrap_or_else(|| "py".into())
}

fn list(programs: &dyn Programs, stop: &Stop) -> Result<Vec<Python>> {
    if cfg!(windows) {
        let launcher = launcher();
        for question in ["--list-paths", "-0p"] {
            let ran = programs.run(&launcher, &[question], &[], stop)?;
            let versions = versions(&format!("{}\n{}", ran.output, ran.errors));
            if !versions.is_empty() {
                return Ok(versions.into_iter().map(|version| Python { first: Some(format!("-{version}")), version, program: launcher.clone() }).collect());
            }
        }
        return Ok(Vec::new());
    }
    let mut found: Vec<Python> = Vec::new();
    for name in ["python3", "python3.14", "python3.13", "python3.12", "python3.11"] {
        let Some(program) = program(name) else { continue };
        let ran = programs.run(&program, &["-c", "import sys, venv, ensurepip; print('%d.%d' % sys.version_info[:2])"], &[], stop)?;
        let version = ran.output.trim().to_owned();
        if ran.code == 0 && is_version(&version) && found.iter().all(|python| python.version != version) {
            found.push(Python { version, program, first: None });
        }
    }
    Ok(found)
}

fn is_version(text: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    text.split_once('.').is_some_and(|(major, minor)| number(major) && number(minor))
}

/// Lines like ` -V:3.13 *        C:\Python313\python.exe`.
fn versions(list: &str) -> Vec<String> {
    let version = |line: &str| {
        let (name, path) = line.trim().strip_prefix("-V:")?.split_once(char::is_whitespace)?;
        let version = name.split_once('-').map_or(name, |(version, _)| version).trim_end_matches('*');
        (is_version(version) && !path.trim_start_matches([' ', '*']).is_empty()).then(|| version.to_owned())
    };
    list.lines().filter_map(version).collect()
}

/// Installs Python with what the system has for that. The one of Linux asks for the password itself.
pub fn install(programs: &dyn Programs, translate: &Translate, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
    progress(&translate("This can take a minute. You can keep working."));
    let limit = stop.until(Instant::now() + LONGEST_INSTALL);
    let ran = if cfg!(windows) {
        let arguments = [
            "install", "--id", "Python.Python.3.13", "--exact", "--source", "winget", "--scope", "user", "--silent",
            "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity",
            // The launcher is for every user by default, which asks for an administrator.
            "--custom", "InstallLauncherAllUsers=0",
        ];
        programs.run(Path::new("winget"), &arguments, &[], &limit)
    } else {
        let managers: [(&str, &[&str]); 5] = [
            ("brew", &["install", "python@3.13"]),
            ("apt-get", &["install", "-y", "python3", "python3-venv"]),
            ("dnf", &["install", "-y", "python3"]),
            ("pacman", &["-S", "--noconfirm", "python"]),
            ("zypper", &["--non-interactive", "install", "python3"]),
        ];
        match managers.iter().find_map(|(name, arguments)| Some((program(name)?, *name, *arguments))) {
            Some((path, "brew", arguments)) => programs.run(&path, arguments, &[], &limit),
            Some((path, _, arguments)) => {
                let path = path.to_string_lossy();
                programs.run(Path::new("pkexec"), &[&[&*path], arguments].concat(), &[], &limit)
            }
            None => Ok(Ran { code: -1, ..Ran::default() }),
        }
    };
    match ran {
        Err(Error::Stopped) if stop.is_over() => Err(Error::Stopped),
        // It can fail although Python is there afterwards.
        _ => match find(programs, stop)? {
            Ok(_) => Ok(()),
            Err(_) => Err(Error::new("Windows could not install Python. Get Python 3.13 from python.org and try again.")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list_of_the_launcher() {
        let list = " -V:3.14 *        C:\\Python314\\python.exe\r\n -V:3.13-arm64    C:\\a b\\python.exe\n -V:3.12*  x\n\
                    -V:3.13t  C:\\t.exe\n -V:Astral/CPython3.11.1  C:\\u.exe\n -3.10-64  C:\\old.exe\nNo installed Pythons found!\n -V:3.9";
        assert_eq!(versions(list), ["3.14", "3.13", "3.12"]);
    }
}
