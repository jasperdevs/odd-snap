//! The copy from the Microsoft Store. Windows installs, updates and removes it, and starts it with Windows.

use std::path::PathBuf;
use windows::core::{Result, HSTRING, PWSTR};
use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Storage::ApplicationData;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackagePath;

pub(super) fn package_folder() -> Option<PathBuf> {
    let mut length = 0;
    // SAFETY: without a buffer it only gives the length.
    if unsafe { GetCurrentPackagePath(&mut length, None) } != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut path = vec![0; length as usize];
    // SAFETY: the buffer has the length that was asked for.
    let found = unsafe { GetCurrentPackagePath(&mut length, Some(PWSTR(path.as_mut_ptr()))) };
    let end = path.iter().position(|letter| *letter == 0)?;
    (found == ERROR_SUCCESS).then(|| PathBuf::from(HSTRING::from_wide(&path[..end]).to_os_string()))
}

/// The folder of the package for its data. In the usual one, Windows would show new files only to the program itself.
pub fn store_data() -> Result<PathBuf> {
    Ok(PathBuf::from(ApplicationData::Current()?.LocalFolder()?.Path()?.to_os_string()))
}

/// Starting with Windows, for the Store copy. Off until it is asked for. After the first start, what Windows Settings
/// says counts, and not the setting.
pub struct StoreStart {
    /// As in the manifest.
    pub task: String,
}

impl StoreStart {
    pub fn is_on(&self) -> Result<bool> {
        Ok(is_on(self.find()?.State()?))
    }

    /// Gives what it is after that. Still off means that the user or an administrator turned it off in Windows, and
    /// only they can turn it on: show `texts::STARTUP_IS_OFF`. Not on the thread of the windows, which it could block.
    pub fn set(&self, on: bool) -> Result<bool> {
        let task = self.find()?;
        if on {
            return Ok(is_on(task.RequestEnableAsync()?.join()?));
        }
        task.Disable()?;
        self.is_on()
    }

    /// Windows started this program at sign-in, not the user. If another copy runs already, nothing is opened then.
    pub fn was_it() -> bool {
        AppInstance::GetActivatedEventArgs().and_then(|how| how.Kind()).is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }

    fn find(&self) -> Result<StartupTask> {
        StartupTask::GetAsync(&HSTRING::from(&self.task))?.join()
    }
}

fn is_on(state: StartupTaskState) -> bool {
    matches!(state, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::Names;

    #[test]
    fn the_state_is_read_as_on_or_off() {
        for (state, on) in [
            (StartupTaskState::Enabled, true),
            (StartupTaskState::EnabledByPolicy, true),
            (StartupTaskState::Disabled, false),
            (StartupTaskState::DisabledByUser, false),
            (StartupTaskState::DisabledByPolicy, false),
        ] {
            assert_eq!(is_on(state), on);
        }
    }

    #[test]
    fn the_manifest_agrees_with_the_app() {
        let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/msix/AppxManifest.xml")).unwrap();
        let names = Names::oddsnap();
        assert!(manifest.contains(&format!("<desktop:StartupTask TaskId=\"{}\" Enabled=\"false\"", names.startup_task)));
        assert!(manifest.contains(&format!("Executable=\"{}\"", names.program)));
        for ending in ["png", "jpg", "jpeg", "bmp", "webp", "gif"] {
            assert!(manifest.contains(&format!("<uap:FileType>.{ending}</uap:FileType>")));
        }
    }
}
