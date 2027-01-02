//! What the settings show about all this. Only looks at what is known, so it never waits.

use crate::extras::{EngineState, State};
use crate::jobs::{Jobs, Snapshot};
use crate::{Engine, Installed, UpdateState};
use oddsnap_pages::ButtonState;
use oddsnap_uploads::Translate;

pub const PYTHON: &str = "runtime:python";
pub const LOCAL: &str = "runtime:translation-open-source-local";
pub const ARGOS: &str = "runtime:translation-argos";

pub fn key(engine: Engine) -> &'static str {
    if engine == Engine::Argos { ARGOS } else { LOCAL }
}

/// The buttons of the rows with a version, in the order of `oddsnap_pages`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Check,
    Install,
    Update,
    Cancel,
    /// Nothing can be done until it is known.
    Checking,
}

/// The text and the button of one of those rows. The button can be off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub action: Action,
    pub enabled: bool,
}

/// What is known about FFmpeg and Python.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Looked {
    #[default]
    NotYet,
    Failed,
    Found(Option<Installed>, UpdateState),
}

fn row(text: String, action: Action, enabled: bool) -> Row {
    Row { text, action, enabled }
}

fn version_row(looked: &Looked, is_checking: bool, translate: &Translate) -> Row {
    match looked {
        Looked::NotYet => row(translate("Checking..."), Action::Checking, false),
        Looked::Failed => row(translate("Update check failed"), Action::Check, true),
        Looked::Found(None, _) => row(translate("Not installed"), Action::Install, true),
        Looked::Found(Some(installed), state) => {
            let state = if is_checking { UpdateState::Unknown } else { *state };
            let version = translate("Version {0}").replace("{0}", &installed.version);
            let about = match state {
                UpdateState::Unknown => None,
                UpdateState::UpToDate => Some("Up to date"),
                UpdateState::Available => Some("Update available"),
                UpdateState::Failed => Some("Update check failed"),
            };
            let text = about.map_or(version.clone(), |about| format!("{version} · {}", translate(about)));
            let action = match state {
                _ if is_checking => Action::Checking,
                UpdateState::Available => Action::Update,
                _ => Action::Check,
            };
            row(text, action, !is_checking)
        }
    }
}

pub fn ffmpeg(state: &State, translate: &Translate) -> Row {
    match &state.ffmpeg_install {
        Some(install) => row(install.progress.describe(translate), Action::Cancel, install.can_cancel()),
        None => version_row(&state.about.ffmpeg, state.about.is_checking, translate),
    }
}

pub fn python(state: &State, jobs: &Jobs, can_cancel: bool, translate: &Translate) -> Row {
    match jobs.snapshot(PYTHON).filter(|job| job.is_running) {
        Some(job) => row(translate(&job.status), Action::Cancel, can_cancel && jobs.can_cancel(PYTHON)),
        None => version_row(&state.about.python, state.about.is_checking, translate),
    }
}

/// The row of a translator: its text and its button.
pub fn translator(state: &EngineState, job: Option<&Snapshot>, can_cancel: bool, translate: &Translate) -> (String, ButtonState) {
    const INSTALL: usize = 0;
    const CANCEL: usize = 1;
    const UNINSTALL: usize = 2;
    let button = |label, enabled| ButtonState { label, enabled, about: String::new() };
    let is_installed = state.is_installed == Some(true);
    // Removing something can't be stopped halfway.
    let usual = if is_installed { UNINSTALL } else { INSTALL };
    if let Some(job) = job.filter(|job| job.is_running) {
        return (translate(&job.status), button(if can_cancel { CANCEL } else { usual }, can_cancel));
    }
    if state.has_failed {
        return (translate("Status refresh failed. Check Settings -> OCR and try again; details were logged."), button(usual, true));
    }
    if is_installed {
        return (translate("Installed"), button(UNINSTALL, true));
    }
    match (job.filter(|job| job.succeeded == Some(false)), state.is_installed) {
        (Some(job), _) => {
            let mut text = translate("That didn't work. Please try again.");
            if job.error.as_ref().is_some_and(|error| !error.trim().is_empty()) {
                text = format!("{text} {}", translate("Details were logged."));
            }
            (text, button(INSTALL, true))
        }
        (None, Some(_)) => (translate("Not installed"), button(INSTALL, true)),
        (None, None) => (translate("Checking install state..."), button(INSTALL, false)),
    }
}

/// Nothing when the usual description is right.
pub fn speech(state: &State, translate: &Translate) -> Option<String> {
    let speech = &state.speech;
    if speech.is_loading {
        return speech.percent.map(|percent| translate("Downloading the speech model, {0}%").replace("{0}", &percent.to_string()));
    }
    speech.has_failed.then(|| translate("The speech model could not be downloaded. Turn this off and on to try again."))
}
