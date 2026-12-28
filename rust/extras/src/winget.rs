//! Installs and updates programs with winget, which comes with Windows and checks every download. Elsewhere the package
//! manager of the system does that.

use crate::python::find_program;
use crate::{failed, other, Error, Here, Ran, Result};
use oddsnap_uploads::{Stop, Translate};
use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(15 * 60);
const LOOK: Duration = Duration::from_millis(300);
const SMALLEST_INSTALLER: u64 = 1_000_000;

const QUIET: [&str; 4] = ["--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"];
const ASK: [&str; 5] = ["--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"];

/// How far an install is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// From 0 to 1, when it is known.
    pub downloaded: Option<f64>,
    /// The download is done and the program itself is being changed.
    pub is_replacing: bool,
}

impl Progress {
    /// The same words for every download, translated.
    pub fn describe(self, translate: &Translate) -> String {
        match self {
            Self { downloaded: Some(done), .. } => translate("Downloading... {0}%").replace("{0}", &format!("{:.0}", done * 100.0)),
            Self { is_replacing: true, .. } => translate("Installing..."),
            _ => translate("This can take a minute. You can keep working."),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What<'a> {
    /// The package, and more for its installer.
    Install(&'a str, Option<&'a str>),
    Update(&'a str),
}

impl What<'_> {
    fn package(&self) -> &str {
        match self {
            What::Install(package, _) | What::Update(package) => package,
        }
    }

    /// Installs go into the folder of the user, so nobody is asked for a password.
    pub(crate) fn arguments(&self) -> Vec<&str> {
        match self {
            What::Install(package, more) => {
                let more = more.map(|more| ["--custom", more]);
                let start = ["install", "--id", package, "--exact", "--source", "winget", "--scope", "user"];
                start.into_iter().chain(QUIET).chain(more.into_iter().flatten()).collect()
            }
            What::Update(package) => [&["upgrade", "--id", package, "--exact", "--source", "winget"], &QUIET[..]].concat(),
        }
    }
}

/// Waits until it is done. One that takes too long looks like one that failed.
pub fn run(here: &Here, what: What, report: &mut (dyn FnMut(Progress) + Send), stop: &Stop) -> Result<Ran> {
    let limit = stop.until(Instant::now() + LONGEST);
    let ran = if cfg!(windows) {
        std::thread::scope(|scope| {
            let (done, is_done) = channel::<()>();
            scope.spawn(move || {
                let mut last = Progress::default();
                while is_done.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
                    let now = read(&here.temporary.join("WinGet"), what.package(), &|file| here.computer.filled(file));
                    if now != last {
                        last = now;
                        report(now);
                    }
                }
            });
            let ran = here.run(Path::new("winget"), &what.arguments(), &limit);
            drop(done);
            ran
        })
    } else {
        manager(what).map_or_else(
            || Ok(Ran { code: -1, output: String::new(), errors: "No package manager was found.".to_owned() }),
            |(program, arguments)| here.run(&program, &arguments.iter().map(String::as_str).collect::<Vec<_>>(), &limit),
        )
    };
    match ran {
        Err(Error::Stopped) if !stop.is_over() => Ok(Ran { code: -1, output: String::new(), errors: "Timed out.".to_owned() }),
        ran => ran,
    }
}

/// What installs Python on Linux and a Mac. The one of Linux asks for the password itself.
fn manager(what: What) -> Option<(PathBuf, Vec<String>)> {
    if !what.package().starts_with("Python.") {
        return None;
    }
    type Words = &'static [&'static str];
    let all: [(&str, Words, Words, Words); 5] = [
        ("brew", &["install"], &["upgrade"], &["python@3.13"]),
        ("apt-get", &["install", "-y"], &["install", "-y", "--only-upgrade"], &["python3", "python3-venv"]),
        ("dnf", &["install", "-y"], &["upgrade", "-y"], &["python3"]),
        ("pacman", &["-S", "--noconfirm"], &["-S", "--noconfirm"], &["python"]),
        ("zypper", &["--non-interactive", "install"], &["--non-interactive", "update"], &["python3"]),
    ];
    let (program, name, install, update, python) = all.iter().find_map(|(name, i, u, p)| Some((find_program(name)?, *name, *i, *u, *p)))?;
    let arguments = [if matches!(what, What::Update(_)) { update } else { install }, python].concat();
    let arguments = arguments.into_iter().map(str::to_owned);
    if name == "brew" {
        return Some((program, arguments.collect()));
    }
    Some(("pkexec".into(), std::iter::once(program.to_string_lossy().into_owned()).chain(arguments).collect()))
}

/// The newer version of an installed package. An error is when winget could not tell, which is not the same as none.
pub fn find_update(here: &Here, package: &str, stop: &Stop) -> Result<Option<String>> {
    let said = ask(here, &["list", "--id", package, "--upgrade-available"], stop)?;
    Ok(said.and_then(|said| available_version(&said, package)))
}

/// The newest version there is, whether it is installed or not.
pub fn find_newest(here: &Here, package: &str, stop: &Stop) -> Result<Option<String>> {
    let said = ask(here, &["search", "--id", package], stop)?;
    Ok(said.and_then(|said| version_of(&said, package)))
}

/// Nothing elsewhere: those systems keep their programs up to date themselves.
fn ask(here: &Here, question: &[&str], stop: &Stop) -> Result<Option<String>> {
    if !cfg!(windows) {
        return Ok(None);
    }
    let ran = here.run(Path::new("winget"), &[question, &ASK[..]].concat(), stop)?;
    if ran.code == 0 {
        return Ok(Some(ran.output));
    }
    Err(other(format!("winget exit={} {}", ran.code, failed(&ran, ""))))
}

/// The row of a package, after its name. The headings are in the language of Windows, the row is not.
fn row<'a>(output: &'a str, package: &str) -> Option<Vec<&'a str>> {
    output.split(['\r', '\n']).find_map(|line| {
        let mut columns = line.split_whitespace();
        columns.find(|column| column.eq_ignore_ascii_case(package))?;
        Some(columns.collect())
    })
}

pub(crate) fn version_of(output: &str, package: &str) -> Option<String> {
    row(output, package)?.first().map(|version| (*version).to_owned())
}

pub(crate) fn available_version(output: &str, package: &str) -> Option<String> {
    let columns = row(output, package)?;
    // An installed version can be shown as "< 1.2".
    let installed = usize::from(matches!(columns.first(), Some(&"<" | &">")));
    columns.get(installed + 1).map(|version| (*version).to_owned())
}

/// winget only shows its progress in a terminal. Its download is a file that has its full size early on and is filled
/// in from there, so how much of it takes up space on the disk is how far it is.
pub(crate) fn read(root: &Path, package: &str, filled: &dyn Fn(&Path) -> Option<u64>) -> Progress {
    let inside = |folder: &Path| fs::read_dir(folder).map(|all| all.flatten().collect::<Vec<_>>()).unwrap_or_default();
    let changed = |entry: &DirEntry| entry.metadata().and_then(|data| data.modified()).ok();
    let start = format!("{package}.").to_lowercase();
    // One folder for each version that was ever downloaded.
    let folders = inside(root).into_iter().filter(|entry| entry.file_name().to_string_lossy().to_lowercase().starts_with(&start) && entry.path().is_dir());
    let Some(folder) = folders.max_by_key(changed) else { return Progress::default() };
    let files: Vec<DirEntry> = inside(&folder.path()).into_iter().filter(|entry| entry.path().is_file()).collect();
    let is_download = |entry: &&DirEntry| entry.path().extension().is_some_and(|ending| ending.eq_ignore_ascii_case("tmp"));
    if let Some(download) = files.iter().filter(is_download).max_by_key(|entry| changed(entry)) {
        // A folder lists old sizes for a file that is still being written, so the file itself is asked.
        let size = fs::metadata(download.path()).map_or(0, |data| data.len());
        // Another kind of download just grows, which says nothing about how much is left.
        let part = (size >= SMALLEST_INSTALLER).then(|| filled(&download.path())).flatten().map(|filled| filled as f64 / size as f64);
        return Progress { downloaded: part.map(|part| (part.clamp(0.0, 0.99) * 100.0).round() / 100.0), is_replacing: false };
    }
    let is_there = files.iter().any(|file| file.metadata().is_ok_and(|data| data.len() > SMALLEST_INSTALLER));
    Progress { downloaded: None, is_replacing: is_there }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn newer_version_is_read_from_the_package_row() {
        for (row, id, expected) in [
            ("FFmpeg for yt-dlp yt-dlp.FFmpeg N-124716-g054dffd133-20260531 N-128251-g6d1bfd7609-20261031", "yt-dlp.FFmpeg", Some("N-128251-g6d1bfd7609-20261031")),
            ("Python 3.13.5 (64-bit) Python.Python.3.13 3.13.5 3.13.17", "Python.Python.3.13", Some("3.13.17")),
            ("FFmpeg Gyan.FFmpeg.Essentials < 8.0 9.0.2 winget", "Gyan.FFmpeg.Essentials", Some("9.0.2")),
            ("Python 3.13 Python.Python.3.13 3.13.17", "Python.Python.3.13", None),
            ("Python 3.12 Python.Python.3.12 3.12.1 3.12.9", "Python.Python.3.13", None),
        ] {
            let output = format!("Nom  ID  Version  Disponible\r\n-----\r\n{row}\r\n1 mise à niveau.\r\n");
            assert_eq!(available_version(&output, id).as_deref(), expected);
        }
        let output = "Name  ID  Version\r\n-----\r\nFFmpeg (Essentials Build) Gyan.FFmpeg.Essentials 9.0.2\r\n";
        assert_eq!(version_of(output, "Gyan.FFmpeg.Essentials").as_deref(), Some("9.0.2"));
    }

    #[test]
    fn it_installs_for_this_user_and_never_asks() {
        let install = What::Install("Python.Python.3.13", Some("InstallLauncherAllUsers=0")).arguments().join(" ");
        assert!(install.contains("--scope user") && install.contains("--disable-interactivity") && install.ends_with("--custom InstallLauncherAllUsers=0"));
        assert!(!What::Install("Gyan.FFmpeg.Essentials", None).arguments().contains(&"--custom"));
        assert!(!What::Update("Gyan.FFmpeg.Essentials").arguments().contains(&"--scope"));
    }

    #[test]
    fn how_far_a_download_is() {
        let folder = Folder::new();
        let read = |package, filled: Option<u64>| read(&folder.0, package, &|_| filled);
        assert_eq!(read("Some.App", None), Progress::default());
        folder.write("Some.App.1.0/versionData.mszyml", &[0; 700]);
        assert_eq!(read("Some.App", None), Progress::default());
        folder.write("Some.App.1.0/DO1234.tmp", &[0; 2_000_000]);
        assert_eq!(read("Some.App", None), Progress::default());
        assert_eq!(read("some.app", Some(900_001)), Progress { downloaded: Some(0.45), is_replacing: false });
        assert_eq!(read("Some.App", Some(2_000_000)).downloaded, Some(0.99));
        std::fs::remove_file(folder.path("Some.App.1.0/DO1234.tmp")).unwrap();
        folder.write("Some.App.1.0/installer.zip", &[0; 2_000_000]);
        assert_eq!(read("Some.App", None), Progress { downloaded: None, is_replacing: true });
        assert_eq!(read("Another.App", None), Progress::default());
    }
}
