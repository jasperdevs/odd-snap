//! The few things that only the system knows.

use crate::winget::Progress;
use crate::Result;
use oddsnap_stickers::programs::{find_program, Kind};
use oddsnap_uploads::Stop;
use std::path::{Path, PathBuf};

/// `ThisComputer` is the real one, and tests have their own.
pub trait Computer: Send + Sync {
    /// Whose ways to find and install programs count.
    fn kind(&self) -> Kind {
        Kind::HERE
    }
    fn find(&self, name: &str) -> Option<PathBuf> {
        find_program(name)
    }
    /// Whether one of these programs runs from this folder. The names have no ending.
    fn runs_from(&self, folder: &Path, names: &[&str]) -> bool;
    /// How much of the disk a file takes, when it is one that has its full size before it is filled in.
    fn filled(&self, file: &Path) -> Option<u64>;
    /// Asks the Microsoft Store.
    fn has_store_update(&self, product: &str, stop: &Stop) -> Result<bool>;
    fn update_from_store(&self, product: &str, report: &mut dyn FnMut(Progress), stop: &Stop) -> Result<()>;
}

pub struct ThisComputer;

#[cfg(windows)]
mod windows_parts {
    use super::{Computer, Path, PathBuf, Progress, Result, Stop, ThisComputer};
    use crate::{other, Error};
    use oddsnap_setup::windows::{store_has_update, update_from_store, StoreProblem};
    use std::os::windows::fs::MetadataExt;
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Duration;
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_SUCCESS, HANDLE};
    use windows::Win32::Storage::FileSystem::{GetCompressedFileSizeW, FILE_ATTRIBUTE_SPARSE_FILE, INVALID_FILE_SIZE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle is open, and only this has it.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    impl Computer for ThisComputer {
        fn runs_from(&self, folder: &Path, names: &[&str]) -> bool {
            let folder = folder.as_os_str();
            let is_one = |name: &str| names.iter().any(|wanted| name.strip_suffix(".exe").is_some_and(|name| name == *wanted));
            let all = processes().into_iter().filter(|(_, name)| is_one(&name.to_ascii_lowercase()));
            all.filter_map(|(id, _)| program_of(id)).any(|path| path.parent().is_some_and(|parent| parent.as_os_str().eq_ignore_ascii_case(folder)))
        }

        fn filled(&self, file: &Path) -> Option<u64> {
            if std::fs::metadata(file).ok()?.file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE.0 == 0 {
                return None;
            }
            let mut high = 0;
            // SAFETY: the path ends with a zero, and there is room for the number.
            let (low, error) = unsafe { (GetCompressedFileSizeW(&HSTRING::from(file), Some(&mut high)), GetLastError()) };
            (low != INVALID_FILE_SIZE || error == ERROR_SUCCESS).then(|| u64::from(high) << 32 | u64::from(low))
        }

        fn has_store_update(&self, product: &str, stop: &Stop) -> Result<bool> {
            // Asking can't be stopped, so it goes on alone when nobody waits any more.
            let (answer, answers) = channel();
            let product = product.to_owned();
            std::thread::spawn(move || answer.send(store_has_update(&product).map_err(|error| other(error.message()))));
            loop {
                match answers.recv_timeout(Duration::from_millis(50)) {
                    Ok(answer) => return answer,
                    Err(RecvTimeoutError::Timeout) if stop.is_over() => return Err(Error::Stopped),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return Err(other("The Microsoft Store did not answer.")),
                }
            }
        }

        fn update_from_store(&self, product: &str, report: &mut dyn FnMut(Progress), stop: &Stop) -> Result<()> {
            update_from_store(product, stop, &mut |now| report(Progress { downloaded: now.done, is_replacing: now.is_replacing })).map_err(|problem| match problem {
                StoreProblem::Canceled => Error::Stopped,
                StoreProblem::Failed(text) => Error::Other(text),
            })
        }
    }

    fn processes() -> Vec<(u32, String)> {
        let mut all = Vec::new();
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        // SAFETY: the entry says how large it is, and the list is open until the end.
        unsafe {
            let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Handle) else { return all };
            let mut more = Process32FirstW(list.0, &mut entry);
            while more.is_ok() {
                let end = entry.szExeFile.iter().position(|letter| *letter == 0).unwrap_or(entry.szExeFile.len());
                all.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
                more = Process32NextW(list.0, &mut entry);
            }
        }
        all
    }

    /// Nothing when it just ended or belongs to an administrator.
    fn program_of(id: u32) -> Option<PathBuf> {
        let mut path = vec![0; 32_768];
        let mut length = path.len() as u32;
        // SAFETY: the handle is open until the end, and the length is the one of the buffer.
        unsafe {
            let process = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
            QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length).ok()?;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&path[..length as usize])))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_a_program_that_runs() {
            let own = std::env::current_exe().unwrap();
            let name = own.file_stem().unwrap().to_string_lossy().to_lowercase();
            assert!(ThisComputer.runs_from(own.parent().unwrap(), &[&name]));
            assert!(!ThisComputer.runs_from(own.parent().unwrap(), &["ffmpeg"]));
            assert!(!ThisComputer.runs_from(Path::new(r"C:\nowhere"), &[&name]));
        }

        #[test]
        fn only_a_file_with_holes_says_how_full_it_is() {
            let folder = crate::testing::Folder::new();
            let path = folder.path("download.tmp");
            std::fs::write(&path, vec![7; 100_000]).unwrap();
            assert_eq!(ThisComputer.filled(&path), None);
            let made = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&path).stdout(std::process::Stdio::null()).status();
            if !made.is_ok_and(|status| status.success()) {
                eprintln!("no file with holes could be made: not tested");
                return;
            }
            std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(4_000_000).unwrap();
            let filled = ThisComputer.filled(&path).unwrap();
            assert!((100_000..400_000).contains(&filled), "{filled}");
        }
    }
}

/// Only Windows has the Store and winget. Whether a program runs is only asked before it is updated, and the other systems
/// keep their programs up to date themselves.
#[cfg(not(windows))]
impl Computer for ThisComputer {
    fn runs_from(&self, _: &Path, _: &[&str]) -> bool {
        false
    }

    fn filled(&self, _: &Path) -> Option<u64> {
        None
    }

    fn has_store_update(&self, _: &str, _: &Stop) -> Result<bool> {
        Ok(false)
    }

    fn update_from_store(&self, _: &str, _: &mut dyn FnMut(Progress), _: &Stop) -> Result<()> {
        Err(crate::other("Only Windows has the Microsoft Store."))
    }
}
