//! The calls to Windows.

mod entries;
mod registry;
mod shortcut;
mod single;
mod store;
mod store_updates;

pub use entries::{Entries, REGISTRY};
pub use single::{pass_on, pipe_name, Listener, OnlyOne};
pub use store::{store_data, StoreStart};
pub use store_updates::{has_update as store_has_update, update as update_from_store, Progress as StoreProgress, StoreProblem};

use crate::files::is_inside;
use crate::names::{Folders, Names};
use crate::place::{Copy, Known};
use std::path::{Path, PathBuf};
use windows::core::{Result, GUID, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Pictures, FOLDERID_RoamingAppData, SHGetKnownFolderPath, SetCurrentProcessExplicitAppUserModelID,
    KF_FLAG_DONT_VERIFY,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

/// Closes itself.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and only this has it.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Folders {
    pub fn of_this_user() -> std::io::Result<Self> {
        Ok(Self {
            app_data: known_folder(&FOLDERID_RoamingAppData)?,
            local_app_data: known_folder(&FOLDERID_LocalAppData)?,
            pictures: known_folder(&FOLDERID_Pictures)?,
        })
    }
}

fn known_folder(id: &GUID) -> Result<PathBuf> {
    // SAFETY: Windows gives a text that ends with zero, and it is freed after it was copied.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None)?;
        let text = path.to_hstring();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(text.to_os_string()))
    }
}

/// The copy that runs. `registry` is as in [`Entries`].
pub fn this_copy(names: &Names, registry: &str) -> std::io::Result<Copy> {
    let store = store::package_folder();
    let old = entries::old_install(names, registry);
    Ok(Copy::find(&std::env::current_exe()?, Known { store_folder: store.as_deref(), old_install: old.as_deref(), ..Known::default() }))
}

/// Before the first window. The shortcut of the installer has the same, so the windows are grouped with it.
pub fn use_app_id(copy: &Copy) {
    if let Some(package) = copy.package.as_ref().filter(|package| !package.app_id.is_empty()) {
        // SAFETY: only takes a text. Without it only the grouping is off.
        let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&package.app_id)) };
    }
}

pub(crate) fn allow_in_front(process: u32) {
    // SAFETY: only takes a number. It fails when this program is not in front itself.
    let _ = unsafe { AllowSetForegroundWindow(process) };
}

/// Ends every program that was started from this folder or one inside it. Windows keeps the files of a program that
/// runs, so they could not be deleted.
pub(crate) fn stop_programs_in(folder: &Path) {
    for id in processes().into_iter().filter(|id| *id != std::process::id()) {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
        // SAFETY: only takes numbers. One of Windows or another user can't be opened, and is left alone.
        let Ok(process) = (unsafe { OpenProcess(rights, false, id) }).map(Handle) else { continue };
        if program_of(&process).is_some_and(|program| is_inside(&program, folder)) {
            // SAFETY: the handle is open and may do both.
            unsafe {
                if TerminateProcess(process.0, 1).is_ok() {
                    let _ = WaitForSingleObject(process.0, 3000) == WAIT_OBJECT_0;
                }
            }
        }
    }
}

fn processes() -> Vec<u32> {
    let mut all = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: the entry says how large it is, and the list is open until the end.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Handle) else { return all };
        let mut more = Process32FirstW(list.0, &mut entry);
        while more.is_ok() {
            all.push(entry.th32ProcessID);
            more = Process32NextW(list.0, &mut entry);
        }
    }
    all
}

fn program_of(process: &Handle) -> Option<PathBuf> {
    let mut path = vec![0; 1024];
    loop {
        let mut length = path.len() as u32;
        // SAFETY: the length is the one of the buffer.
        match unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length) } {
            Ok(()) => return Some(PathBuf::from(HSTRING::from_wide(&path[..length as usize]).to_os_string())),
            Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() && path.len() < 40_000 => path.resize(path.len() * 2, 0),
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use std::process::Command;

    // The translator of a copy that still runs holds its files, so they could not be deleted.
    #[test]
    fn programs_in_a_folder_are_ended_and_others_are_not() {
        let temp = Temp::new();
        let start = |folder: PathBuf| {
            std::fs::create_dir_all(&folder).unwrap();
            let program = folder.join("wait.exe");
            std::fs::copy(r"C:\Windows\System32\PING.EXE", &program).unwrap();
            crate::updates::quiet(Command::new(program).args(["-n", "60", "127.0.0.1"])).spawn().unwrap()
        };
        let mut inside = start(temp.path("env").join("Scripts"));
        let mut outside = start(temp.path("env-other"));
        stop_programs_in(&temp.path("env"));
        let ended = inside.try_wait().unwrap().is_some();
        let runs = outside.try_wait().unwrap().is_none();
        let _ = inside.kill();
        let _ = outside.kill();
        let _ = (inside.wait(), outside.wait());
        assert!(ended && runs);
    }

    #[test]
    fn the_folders_of_the_user_are_found() {
        let folders = Folders::of_this_user().unwrap();
        assert_eq!(Some(folders.app_data.as_os_str()), std::env::var_os("APPDATA").as_deref());
        assert_eq!(Some(folders.local_app_data.as_os_str()), std::env::var_os("LOCALAPPDATA").as_deref());
        assert!(folders.pictures.is_absolute());
    }
}
