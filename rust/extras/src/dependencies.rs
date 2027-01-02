//! The programs OddSnap uses but does not come with: which version is there, and whether there is a newer one.

use crate::{python, winget, Error, Here, Result};
use crate::extras::FindFfmpeg;
use oddsnap_recording::ffmpeg;
use oddsnap_recording::install::{compare, package_of, State};
use oddsnap_uploads::Stop;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    /// What winget or the Store can update it as, or nothing when something else installed it.
    pub package: Option<String>,
    pub from_store: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    #[default]
    Unknown,
    UpToDate,
    Available,
    Failed,
}

/// winget puts links to programs in one folder. This is the program itself.
fn real(path: &Path) -> PathBuf {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    // Windows puts this before it, which nobody else does.
    real.to_str().and_then(|text| text.strip_prefix(r"\\?\")).filter(|text| !text.starts_with("UNC")).map(PathBuf::from).unwrap_or(real)
}

pub fn ffmpeg(here: &Here, find: &FindFfmpeg, stop: &Stop) -> Result<Option<Installed>> {
    let Some(path) = find() else { return Ok(None) };
    let ran = here.run(&path, &["-hide_banner", "-version"], stop)?;
    let version = ffmpeg::version(&ran.output).unwrap_or("?").to_owned();
    Ok(Some(Installed { version, package: package_of(&real(&path).to_string_lossy()).map(str::to_owned), from_store: false }))
}

/// Windows can't replace a program while it runs. Video editors and scripts often share this one.
pub fn is_ffmpeg_in_use(here: &Here, find: &FindFfmpeg) -> bool {
    let folder = find().and_then(|path| real(&path).parent().map(Path::to_owned));
    folder.is_some_and(|folder| here.computer.runs_from(&folder, &["ffmpeg", "ffprobe", "ffplay"]))
}

pub fn python(here: &Here, stop: &Stop) -> Result<Option<Installed>> {
    let Some(python) = python::find(here, stop)? else { return Ok(None) };
    let ran = python.run(here, &["--version"], stop)?;
    let version = if ran.code == 0 { ran.output.replace("Python", "").trim().to_owned() } else { python.version.clone() };
    let from_store = python.path.to_lowercase().contains(r"\windowsapps\");
    let package = if from_store { store_id(&python.version).map(str::to_owned) } else { Some(package_of_python(&python.version)) };
    Ok(Some(Installed { version, package, from_store }))
}

/// winget has one for each version with two numbers.
fn package_of_python(version: &str) -> String {
    format!("Python.Python.{}", version.split('.').take(2).collect::<Vec<_>>().join("."))
}

/// So has the Store.
fn store_id(version: &str) -> Option<&'static str> {
    match version {
        "3.12" => Some("9NCVDN91XZQP"),
        "3.13" => Some("9PNRBTZXMB4Z"),
        _ => None,
    }
}

/// `newest` is the package to compare with when nothing on this computer can tell.
fn check(here: &Here, installed: &Installed, newest: &str, stop: &Stop) -> UpdateState {
    let state = |has_update| if has_update { UpdateState::Available } else { UpdateState::UpToDate };
    let found = match (&installed.package, installed.from_store) {
        (Some(product), true) => here.computer.has_store_update(product, stop).map(state),
        (Some(package), false) => winget::find_update(here, package, stop).map(|update| state(update.is_some())),
        (None, _) => winget::find_newest(here, newest, stop).map(|newest| match compare(&installed.version, newest.as_deref()) {
            State::Unknown => UpdateState::Unknown,
            State::UpToDate => UpdateState::UpToDate,
            State::Available => UpdateState::Available,
        }),
    };
    found.unwrap_or_else(|error| {
        let why = if error == Error::Stopped { "It took too long.".to_owned() } else { error.to_string() };
        here.warn("dependencies.check", format!("{} {}: {why}", installed.package.as_deref().unwrap_or(newest), installed.version));
        UpdateState::Failed
    })
}

pub fn check_ffmpeg(here: &Here, installed: &Installed, stop: &Stop) -> UpdateState {
    check(here, installed, oddsnap_recording::install::PACKAGE, stop)
}

pub fn check_python(here: &Here, installed: &Installed, stop: &Stop) -> UpdateState {
    check(here, installed, &package_of_python(&installed.version), stop)
}
