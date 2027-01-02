//! Finds a Python that ONNX Runtime works with, and installs one if there is none.

use crate::programs::{find_program, Kind, Programs, Ran};
use crate::turns::Gate;
use crate::{Error, Result};
use oddsnap_uploads::{Stop, Translate};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The best first.
const VERSIONS: [&str; 4] = ["3.14", "3.13", "3.12", "3.11"];
const LONGEST_INSTALL: Duration = Duration::from_secs(15 * 60);

/// Whoever installs or updates the Python of this computer. Stickers and offline translation can want it at the same time.
pub static PYTHON: Gate = Gate::new();

/// How a program is found: `find_program`, or what a test says.
pub type Find<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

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

/// One that was installed while OddSnap runs is not in its folders until it starts again.
fn launcher() -> PathBuf {
    let own = std::env::var_os("LOCALAPPDATA").map(|folder| Path::new(&folder).join("Programs/Python/Launcher/py.exe"));
    own.filter(|own| find_program("py.exe").is_none() && own.is_file()).unwrap_or_else(|| "py".into())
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
    Ok(list_programs(programs, &find_program, stop)?.into_iter().map(|(version, program)| Python { version, program, first: None }).collect())
}

/// Linux and macOS have no launcher: each version is a program of its own. Only those that can make an environment, which
/// takes a package of its own on some distributions.
pub fn list_programs<P: Programs + ?Sized>(programs: &P, find: Find, stop: &Stop) -> Result<Vec<(String, PathBuf)>> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for name in ["python3", "python3.14", "python3.13", "python3.12", "python3.11"] {
        let Some(program) = find(name) else { continue };
        let ran = programs.run(&program, &["-c", "import sys, venv, ensurepip; print('%d.%d' % sys.version_info[:2])"], &[], stop)?;
        let version = ran.output.trim().to_owned();
        if ran.code == 0 && is_version(&version) && found.iter().all(|(known, _)| *known != version) {
            found.push((version, program));
        }
    }
    Ok(found)
}

/// What installs or updates Python on Linux and a Mac, and its arguments. The one of Linux asks for the password itself.
pub fn manager(is_update: bool, find: Find) -> Option<(PathBuf, Vec<String>)> {
    type Words = &'static [&'static str];
    const ALL: [(&str, Words, Words, Words); 5] = [
        ("brew", &["install"], &["upgrade"], &["python@3.13"]),
        ("apt-get", &["install", "-y"], &["install", "-y", "--only-upgrade"], &["python3", "python3-venv"]),
        ("dnf", &["install", "-y"], &["upgrade", "-y"], &["python3"]),
        ("pacman", &["-S", "--noconfirm"], &["-S", "--noconfirm"], &["python"]),
        ("zypper", &["--non-interactive", "install"], &["--non-interactive", "update"], &["python3"]),
    ];
    let (program, (name, install, update, python)) = ALL.iter().find_map(|one| Some((find(one.0)?, *one)))?;
    let words = [if is_update { update } else { install }, python].concat().into_iter().map(str::to_owned);
    if name == "brew" {
        return Some((program, words.collect()));
    }
    Some(("pkexec".into(), std::iter::once(program.to_string_lossy().into_owned()).chain(words).collect()))
}

/// Why there is no Python now. `action` is "install" or "update".
pub fn problem(action: &str, kind: Kind) -> String {
    format!("{} could not {action} Python. Get Python 3.13 from python.org and try again.", kind.name())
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

/// Installs Python with what the system has for that. Waits for its turn, and does nothing when somebody else just did it.
pub fn install(programs: &dyn Programs, translate: &Translate, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
    progress(&translate("This can take a minute. You can keep working."));
    let _turn = PYTHON.enter(stop)?;
    if find(programs, stop)?.is_ok() {
        return Ok(());
    }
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
        manager(false, &find_program).map_or_else(
            || Ok(Ran { code: -1, ..Ran::default() }),
            |(program, arguments)| programs.run(&program, &arguments.iter().map(String::as_str).collect::<Vec<_>>(), &[], &limit),
        )
    };
    match ran {
        Err(Error::Stopped) if stop.is_over() => Err(Error::Stopped),
        // It can fail although Python is there afterwards.
        _ => match find(programs, stop)? {
            Ok(_) => Ok(()),
            Err(_) => Err(Error::Other(problem("install", Kind::HERE))),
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

    /// As `find_program`, on a computer that has only these.
    fn only<'a>(all: &'a [&'a str]) -> impl Fn(&str) -> Option<PathBuf> + 'a {
        |name| all.iter().map(PathBuf::from).find(|path| path.file_name().is_some_and(|own| own == name))
    }

    #[test]
    fn each_system_installs_python_with_what_it_has() {
        for (has, install, update) in [
            ("/opt/homebrew/bin/brew", "/opt/homebrew/bin/brew install python@3.13", "/opt/homebrew/bin/brew upgrade python@3.13"),
            ("/usr/bin/apt-get", "pkexec /usr/bin/apt-get install -y python3 python3-venv", "pkexec /usr/bin/apt-get install -y --only-upgrade python3 python3-venv"),
            ("/usr/bin/dnf", "pkexec /usr/bin/dnf install -y python3", "pkexec /usr/bin/dnf upgrade -y python3"),
            ("/usr/bin/pacman", "pkexec /usr/bin/pacman -S --noconfirm python", "pkexec /usr/bin/pacman -S --noconfirm python"),
            ("/usr/bin/zypper", "pkexec /usr/bin/zypper --non-interactive install python3", "pkexec /usr/bin/zypper --non-interactive update python3"),
        ] {
            for (is_update, expected) in [(false, install), (true, update)] {
                let (program, arguments) = manager(is_update, &only(&["/usr/bin/other", has])).unwrap();
                assert_eq!(format!("{} {}", program.display(), arguments.join(" ")), expected);
            }
        }
        assert_eq!(manager(false, &only(&["/usr/bin/other"])), None);
        assert_eq!(problem("install", Kind::Mac), "macOS could not install Python. Get Python 3.13 from python.org and try again.");
    }

    #[test]
    fn a_python_that_can_make_no_environment_does_not_count() {
        struct Answers;
        impl Programs for Answers {
            fn run(&self, program: &Path, _: &[&str], _: &[(&str, &str)], _: &Stop) -> Result<Ran> {
                let (code, output) = match program.file_name().unwrap().to_str().unwrap() {
                    "python3" | "python3.14" => (0, "3.14\n"),
                    "python3.12" => (0, "3.12\n"),
                    // No ensurepip.
                    _ => (1, ""),
                };
                Ok(Ran { code, output: output.to_owned(), errors: String::new() })
            }
        }
        let find = only(&["/usr/bin/python3", "/usr/bin/python3.14", "/usr/local/bin/python3.13", "/usr/local/bin/python3.12"]);
        let found = list_programs(&Answers, &find, &Stop::default()).unwrap();
        assert_eq!(found, [("3.14".to_owned(), "/usr/bin/python3".into()), ("3.12".to_owned(), PathBuf::from("/usr/local/bin/python3.12"))]);
    }

    #[test]
    fn two_never_install_at_once() {
        let turn = PYTHON.enter(&Stop::default()).unwrap();
        struct Never;
        impl Programs for Never {
            fn run(&self, _: &Path, _: &[&str], _: &[(&str, &str)], _: &Stop) -> Result<Ran> {
                panic!("somebody else installs it")
            }
        }
        let soon = Stop::default().until(Instant::now() + Duration::from_millis(100));
        assert_eq!(install(&Never, &oddsnap_uploads::english, &mut |_| (), &soon), Err(Error::Stopped));
        drop(turn);
    }
}
