//! Installs and updates FFmpeg with winget, which comes with Windows and checks what it downloads.

use crate::{ffmpeg, Error, Result};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const PACKAGE: &str = "Gyan.FFmpeg.Essentials";
pub const DOWNLOAD_PAGE: &str = "https://ffmpeg.org/download.html";
const LONGEST: Duration = Duration::from_secs(15 * 60);

const QUIET: [&str; 4] = ["--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"];
const ASK: [&str; 4] = ["--source", "winget", "--accept-source-agreements", "--disable-interactivity"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unknown,
    UpToDate,
    Available,
}

/// Into the folder of the user, so nobody is asked for a password.
fn install_arguments(package: &str) -> Vec<&str> {
    [&["install", "--id", package, "--exact", "--source", "winget", "--scope", "user"][..], &QUIET].concat()
}

fn update_arguments(package: &str) -> Vec<&str> {
    [&["upgrade", "--id", package, "--exact", "--source", "winget"][..], &QUIET].concat()
}

/// winget can fail although FFmpeg is there afterwards, so look for it before showing an error.
pub fn install(cancel: &AtomicBool) -> Result<()> {
    winget(&install_arguments(PACKAGE), cancel).map(|_| ())
}

/// `package` is from `package_of`, because FFmpeg may have been installed as another one.
pub fn update(package: &str, cancel: &AtomicBool) -> Result<()> {
    winget(&update_arguments(package), cancel).map(|_| ())
}

/// The newer version, if there is one.
pub fn find_update(package: &str, cancel: &AtomicBool) -> Result<Option<String>> {
    let args = [&["list", "--id", package, "--exact", "--upgrade-available"][..], &ASK].concat();
    Ok(available_version(&winget(&args, cancel)?, package))
}

pub fn find_newest(package: &str, cancel: &AtomicBool) -> Result<Option<String>> {
    let args = [&["search", "--id", package, "--exact"][..], &ASK].concat();
    Ok(version_of(&winget(&args, cancel)?, package))
}

fn winget(args: &[&str], cancel: &AtomicBool) -> Result<String> {
    let mut command = ffmpeg::command(Path::new("winget"));
    let mut process = ffmpeg::Running::alone(command.args(args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?);
    let mut output = process.0.stdout.take().ok_or_else(|| Error::new("winget did not start."))?;
    let reading = std::thread::spawn(move || {
        let mut said = Vec::new();
        let _ = std::io::Read::read_to_end(&mut output, &mut said);
        String::from_utf8_lossy(&said).into_owned()
    });
    let start = Instant::now();
    while !process.has_ended() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if start.elapsed() > LONGEST {
            return Err(Error::new("Timed out."));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let said = reading.join().unwrap_or_default();
    match process.code() {
        0 => Ok(said),
        code => Err(Error::new(format!("winget exit={code} {}", said.trim()))),
    }
}

/// The row of a package, after its name. The headings are in the language of Windows, the row is not.
fn row<'a>(output: &'a str, package: &str) -> Option<Vec<&'a str>> {
    output.lines().find_map(|line| {
        let mut columns = line.split_whitespace();
        columns.find(|column| column.eq_ignore_ascii_case(package))?;
        Some(columns.collect())
    })
}

fn version_of(output: &str, package: &str) -> Option<String> {
    row(output, package)?.first().map(|version| (*version).to_owned())
}

fn available_version(output: &str, package: &str) -> Option<String> {
    let columns = row(output, package)?;
    // An installed version can be shown as "< 1.2".
    let installed = usize::from(matches!(columns.first(), Some(&"<" | &">")));
    columns.get(installed + 1).map(|version| (*version).to_owned())
}

/// The package a file belongs to, when winget unpacked it itself. Links have to be followed first.
pub fn package_of(path: &str) -> Option<&str> {
    const FOLDER: &str = "\\winget\\packages\\";
    let start = path.to_ascii_lowercase().find(FOLDER)? + FOLDER.len();
    let (folder, _) = path[start..].split_once('\\')?;
    let end = folder.to_ascii_lowercase().rfind("_microsoft.winget.source_")?;
    (end > 0).then_some(&folder[..end])
}

/// For a copy that something else installed. Builds between releases have no number, so nothing is known about them.
pub fn compare(installed: &str, newest: Option<&str>) -> State {
    let read = |version: &str| {
        let parts = version.split('.').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>()?;
        (2..=4).contains(&parts.len()).then_some(parts)
    };
    match (read(installed), newest.and_then(read)) {
        (Some(installed), Some(newest)) if installed < newest => State::Available,
        (Some(_), Some(_)) => State::UpToDate,
        _ => State::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_version_is_read_from_the_package_row() {
        for (row, id, expected) in [
            ("FFmpeg for yt-dlp yt-dlp.FFmpeg N-124716-g054dffd133-20260531 N-128251-g6d1bfd7609-20261031", "yt-dlp.FFmpeg", Some("N-128251-g6d1bfd7609-20261031")),
            ("FFmpeg Gyan.FFmpeg.Essentials < 8.0 9.0.2 winget", "Gyan.FFmpeg.Essentials", Some("9.0.2")),
            ("Python 3.13 Python.Python.3.13 3.13.17", "Python.Python.3.13", None),
            ("Python 3.12 Python.Python.3.12 3.12.1 3.12.9", "Python.Python.3.13", None),
        ] {
            let output = format!("Nom  ID  Version  Disponible\r\n-----\r\n{row}\r\n1 mise à niveau.\r\n");
            assert_eq!(available_version(&output, id).as_deref(), expected);
        }
        assert_eq!(version_of("Name  ID  Version\r\n-----\r\nFFmpeg (Essentials Build) Gyan.FFmpeg.Essentials 9.0.2\r\n", PACKAGE).as_deref(), Some("9.0.2"));
    }

    #[test]
    fn only_what_winget_unpacked_is_updated_with_winget() {
        let path = r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\Gyan.FFmpeg.Essentials_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe";
        assert_eq!(package_of(path), Some(PACKAGE));
        assert_eq!([r"C:\Users\a\scoop\shims\ffmpeg.exe", r"C:\ffmpeg\bin\ffmpeg.exe"].map(package_of), [None, None]);
    }

    #[test]
    fn a_copy_from_elsewhere_is_compared_with_the_newest() {
        for (installed, newest, expected) in [
            ("8.0", Some("9.0.2"), State::Available),
            ("9.0.2", Some("9.0.2"), State::UpToDate),
            ("10.0", Some("9.0.2"), State::UpToDate),
            ("N-124716-g054dffd133-20260531", Some("9.0.2"), State::Unknown),
            ("9.0.2", None, State::Unknown),
        ] {
            assert_eq!(compare(installed, newest), expected);
        }
    }

    #[test]
    fn it_installs_for_this_user_and_never_asks() {
        let install = install_arguments(PACKAGE).join(" ");
        assert!(install.contains("--scope user") && install.contains("--disable-interactivity"));
        assert!(!update_arguments(PACKAGE).contains(&"--scope"));
    }
}
