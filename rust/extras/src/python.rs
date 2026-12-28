//! The Python that offline translation runs on. Packages never go into the user's own one, where changing a version can
//! break their other programs: each translator has an environment of its own.

use crate::threads::Gate;
use crate::winget::{self, Progress, What};
use crate::worker::Command;
use crate::{failed, other, Here, Installed, Ran, Result};
use oddsnap_uploads::Stop;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const PACKAGE: &str = "Python.Python.3.13";
/// The launcher is for every user by default, which asks for an administrator.
const FOR_INSTALLER: &str = "InstallLauncherAllUsers=0";
/// Newest first, except 3.14: some packages were slower to support it.
const VERSIONS: [&str; 4] = ["3.13", "3.12", "3.11", "3.14"];

/// A Python of this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Python {
    /// Two numbers.
    pub version: String,
    pub path: String,
    program: PathBuf,
    /// The launcher of Windows takes the version first.
    first: Option<String>,
}

impl Python {
    pub fn run(&self, here: &Here, arguments: &[&str], stop: &Stop) -> Result<Ran> {
        let all: Vec<&str> = self.first.as_deref().into_iter().chain(arguments.iter().copied()).collect();
        here.run(&self.program, &all, stop)
    }
}

/// The Python of an environment.
pub fn python_in(environment: &Path) -> PathBuf {
    if cfg!(windows) { environment.join("Scripts").join("python.exe") } else { environment.join("bin").join("python") }
}

/// Also when OddSnap was started from the desktop, which knows fewer folders than a terminal.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|folder| !folder.as_os_str().is_empty()).collect();
    if cfg!(windows) {
        folders.extend(std::env::var_os("SystemRoot").map(PathBuf::from));
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    folders.into_iter().map(|folder| folder.join(name)).find(|path| path.is_file())
}

/// One that was installed while OddSnap runs is not in its folders until it starts again.
fn launcher() -> PathBuf {
    let own = std::env::var_os("LOCALAPPDATA").map(|folder| Path::new(&folder).join(r"Programs\Python\Launcher\py.exe"));
    own.filter(|own| find_program("py.exe").is_none() && own.is_file()).unwrap_or_else(|| "py".into())
}

/// The user's own Python. Older versions of OddSnap put the packages in there.
pub fn users_own(arguments: &[&str]) -> Command {
    let (program, first) = if cfg!(windows) { (launcher(), Some("-3")) } else { (find_program("python3").unwrap_or_else(|| "python3".into()), None) };
    Command {
        program,
        arguments: first.into_iter().chain(arguments.iter().copied()).map(str::to_owned).collect(),
        variables: vec![("PYTHONUTF8", "1")],
        failure: "Could not start Python launcher.",
    }
}

fn list(here: &Here, stop: &Stop) -> Result<Vec<Python>> {
    if cfg!(windows) {
        let program = launcher();
        for question in ["--list-paths", "-0p"] {
            let ran = here.run(&program, &[question], stop)?;
            let all = read_list(&format!("{}\n{}", ran.output, ran.errors));
            if !all.is_empty() {
                return Ok(all.into_iter().map(|(version, path)| Python { first: Some(format!("-{version}")), version, path, program: program.clone() }).collect());
            }
        }
        return Ok(Vec::new());
    }
    let mut found: Vec<Python> = Vec::new();
    for name in ["python3", "python3.14", "python3.13", "python3.12", "python3.11"] {
        let Some(program) = find_program(name) else { continue };
        let ran = here.run(&program, &["-c", "import sys, venv, ensurepip; print('%d.%d' % sys.version_info[:2])"], stop)?;
        let version = ran.output.trim().to_owned();
        if ran.code == 0 && is_version(&version) && found.iter().all(|python| python.version != version) {
            found.push(Python { version, path: program.to_string_lossy().into_owned(), program, first: None });
        }
    }
    Ok(found)
}

fn is_version(text: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    text.split_once('.').is_some_and(|(major, minor)| number(major) && number(minor))
}

/// Lines like ` -V:3.13 *        C:\Python313\python.exe`: the version and the path.
fn read_list(list: &str) -> Vec<(String, String)> {
    let read = |line: &str| {
        let (name, path) = line.trim().strip_prefix("-V:")?.split_once(char::is_whitespace)?;
        let version = name.split_once('-').map_or(name, |(version, _)| version).trim_end_matches('*');
        let path = path.trim_start().trim_start_matches('*').trim();
        (is_version(version) && !path.is_empty()).then(|| (version.to_owned(), path.to_owned()))
    };
    list.lines().filter_map(read).collect()
}

/// The best one that OddSnap can use.
pub fn find(here: &Here, stop: &Stop) -> Result<Option<Python>> {
    let all = list(here, stop)?;
    Ok(VERSIONS.iter().find_map(|version| all.iter().find(|python| python.version == *version)).cloned())
}

/// Gets Python. Both translators and the row of Python can want it at the same time.
#[derive(Default)]
pub struct Installer {
    gate: Gate,
    is_updating: AtomicBool,
    is_replacing: AtomicBool,
}

impl Installer {
    /// Stopping an update while the old version is being replaced could leave none at all.
    pub fn can_cancel(&self) -> bool {
        !(self.is_updating.load(Ordering::Relaxed) && self.is_replacing.load(Ordering::Relaxed))
    }

    /// Installs Python, unless there is one that OddSnap can use. Gives that one.
    pub fn ensure(&self, here: &Here, progress: &mut (dyn FnMut(&str) + Send), stop: &Stop) -> Result<Option<Python>> {
        let _turn = self.gate.enter(stop)?;
        if let Some(python) = find(here, stop)? {
            return Ok(Some(python));
        }
        let ran = self.run(here, What::Install(PACKAGE, Some(FOR_INSTALLER)), progress, stop)?;
        // It can fail although Python is there afterwards.
        match find(here, stop)? {
            Some(python) => Ok(Some(python)),
            None => Err(problem(here, "install", &ran)),
        }
    }

    pub fn update(&self, here: &Here, python: &Installed, progress: &mut (dyn FnMut(&str) + Send), stop: &Stop) -> Result<()> {
        let _turn = self.gate.enter(stop)?;
        let package = python.package.as_deref().ok_or_else(|| other("Nothing can update this Python."))?;
        self.is_updating.store(true, Ordering::Relaxed);
        let done = if python.from_store {
            self.is_replacing.store(false, Ordering::Relaxed);
            here.computer.update_from_store(package, &mut |now| self.report(here, now, progress), stop)
        } else {
            self.run(here, What::Update(package), progress, stop).and_then(|ran| if ran.code == 0 { Ok(()) } else { Err(problem(here, "update", &ran)) })
        };
        self.is_updating.store(false, Ordering::Relaxed);
        done
    }

    fn run(&self, here: &Here, what: What, progress: &mut (dyn FnMut(&str) + Send), stop: &Stop) -> Result<Ran> {
        self.is_replacing.store(false, Ordering::Relaxed);
        winget::run(here, what, &mut |now| self.report(here, now, progress), stop)
    }

    fn report(&self, here: &Here, now: Progress, progress: &mut (dyn FnMut(&str) + Send)) {
        self.is_replacing.store(now.is_replacing, Ordering::Relaxed);
        progress(&now.describe(&*here.translate));
    }
}

fn problem(here: &Here, action: &str, ran: &Ran) -> crate::Error {
    here.warn("python.install", format!("{action}: winget exit={} {} {}", ran.code, ran.errors, ran.output));
    other(format!("Windows could not {action} Python. Get Python 3.13 from python.org and try again."))
}

/// A Python environment that belongs to one translator.
pub struct Environment(pub PathBuf);

impl Environment {
    fn mark(&self) -> PathBuf {
        self.0.join(".oddsnap-packages")
    }

    /// True once an install with exactly these packages has finished.
    pub fn has(&self, packages: &[&str]) -> bool {
        python_in(&self.0).is_file() && fs::read_to_string(self.mark()).is_ok_and(|mark| mark == packages.join("\n"))
    }

    pub fn install(&self, here: &Here, installer: &Installer, packages: &[&str], stop: &Stop) -> Result<()> {
        if self.has(packages) {
            return Ok(());
        }
        // Start clean: a half-finished install is not worth repairing.
        if self.0.exists() {
            fs::remove_dir_all(&self.0)?;
        }
        let done = self.create(here, installer, packages, stop);
        if done.is_err() && stop.is_over() && self.0.exists() {
            // Give back the disk space. Windows can hold on to files of a stopped process for a moment.
            std::thread::sleep(Duration::from_millis(500));
            if let Err(error) = fs::remove_dir_all(&self.0) {
                here.warn("translation.python-start", format!("Could not delete an unfinished Python environment: {error}"));
            }
        }
        done
    }

    fn create(&self, here: &Here, installer: &Installer, packages: &[&str], stop: &Stop) -> Result<()> {
        let missing = "Local translation needs Python 3.11, 3.12, 3.13 or 3.14. Install it from python.org and try again.";
        let python = installer.ensure(here, &mut |_| (), stop)?.ok_or_else(|| other(missing))?;
        let check = |ran: Ran, usual| if ran.code == 0 { Ok(()) } else { Err(other(failed(&ran, usual))) };
        check(python.run(here, &["-m", "venv", &self.0.to_string_lossy()], stop)?, "Couldn't create the isolated Python environment.")?;
        let install = self.command(&[&["-m", "pip", "install", "--disable-pip-version-check"], packages].concat());
        check(install.run(&*here.programs, stop)?, "Couldn't install the local translation runtime.")?;
        Ok(fs::write(self.mark(), packages.join("\n"))?)
    }

    pub fn command(&self, arguments: &[&str]) -> Command {
        Command {
            program: python_in(&self.0),
            arguments: arguments.iter().map(|argument| (*argument).to_owned()).collect(),
            // Keep packages from the user's own Python out of this environment. Python takes an empty one for none.
            variables: vec![("PYTHONUTF8", "1"), ("PYTHONNOUSERSITE", "1"), ("PYTHONPATH", ""), ("PYTHONHOME", "")],
            failure: "Could not start Python.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list_of_the_launcher() {
        let list = " -V:3.14 *        C:\\Python314\\python.exe\r\n -V:3.13-arm64    C:\\a b\\python.exe\n -V:3.12*  x\n\
                    -V:3.13t  C:\\t.exe\n -V:Astral/CPython3.11.1  C:\\u.exe\n -3.10-64  C:\\old.exe\nNo installed Pythons found!\n -V:3.9";
        let read = read_list(list);
        let read: Vec<_> = read.iter().map(|(version, path)| (version.as_str(), path.as_str())).collect();
        assert_eq!(read, [("3.14", r"C:\Python314\python.exe"), ("3.13", r"C:\a b\python.exe"), ("3.12", "x")]);
    }
}
