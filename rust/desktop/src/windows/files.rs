//! Files and folders of Windows, and its clock.

use super::surface::of;
use crate::files::Types;
use crate::handle::Handle;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, GetWindowThreadProcessId, PeekMessageW, PM_REMOVE, SW_SHOWNORMAL,
};

/// For the name of the file. Empty if Windows does not tell.
pub fn process_in_front() -> String {
    // SAFETY: the handle is closed, and Windows gets the real length of the buffer.
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return String::new();
        }
        let (mut path, mut length) = ([0u16; 1024], 1024);
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        let path = String::from_utf16_lossy(&path[..if found { length as usize } else { 0 }]);
        Path::new(&path).file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

pub fn ask_where_to_save(owner: Handle, now: Option<&Path>, is_new: bool) -> Option<PathBuf> {
    // With its folder, the dialog begins there.
    let name = now.and_then(|now| if is_new { Some(now.as_os_str()) } else { now.file_name() });
    let name = name.map_or("screenshot.png".into(), |name| name.to_string_lossy());
    let index = match now.and_then(Path::extension).and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => 2,
        Some("webp") => 3,
        Some("bmp") => 4,
        _ => 1,
    };
    let types: Types = &[("PNG", &["png"]), ("JPEG", &["jpg", "jpeg"]), ("WebP", &["webp"]), ("BMP", &["bmp"]), ("PDF", &["pdf"])];
    let types = if is_new { &types[..4] } else { types };
    let chosen = ask(owner, ("", &name), types, "png", index, OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST, GetSaveFileNameW);
    // SAFETY: only gives a number. It is 0 when the user said no.
    let has_failed = chosen.is_none() && unsafe { CommDlgExtendedError() } != 0;
    if has_failed && is_new { now.map(Path::to_owned) } else { chosen }
}

pub fn ask_to_save(owner: Handle, name: &str, types: Types, ending: &str) -> Option<PathBuf> {
    // The type that goes with the ending is chosen first.
    let index = types.iter().position(|(_, endings)| endings.contains(&ending)).map_or(1, |i| i as u32 + 1);
    ask(owner, ("", name), types, ending, index, OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST, GetSaveFileNameW)
}

/// Without a title it is the one of Windows.
pub fn ask_to_open(owner: Handle, title: &str, types: Types) -> Option<PathBuf> {
    ask(owner, (title, ""), types, "", 1, OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY, GetOpenFileNameW)
}

/// Names and endings as Windows wants them, each with a zero after it.
fn filter(types: Types) -> String {
    let one = |(name, endings): &(&str, &[&str])| {
        let endings: Vec<String> = endings.iter().map(|ending| format!("*.{ending}")).collect();
        format!("{name}\0{}\0", if endings.is_empty() { "*.*".into() } else { endings.join(";") })
    };
    types.iter().map(one).collect()
}

type Dialog = unsafe extern "system" fn(*mut OPENFILENAMEW) -> i32;

fn ask(owner: Handle, (title, name): (&str, &str), types: Types, ending: &str, index: u32, flags: u32, show: Dialog) -> Option<PathBuf> {
    let mut path = super::wide(name);
    path.resize(32_768, 0);
    let (title, types, ending) = (super::wide(title), super::wide(&filter(types)), super::wide(ending));
    // SAFETY: all texts live until the dialog is closed, and the length of the buffer is the real one.
    unsafe {
        let mut ask = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: of(owner),
            lpstrFilter: types.as_ptr(),
            nFilterIndex: index,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as u32,
            lpstrTitle: if title.len() > 1 { title.as_ptr() } else { null_mut() },
            lpstrDefExt: ending.as_ptr(),
            Flags: flags | OFN_NOCHANGEDIR | OFN_EXPLORER,
            ..std::mem::zeroed()
        };
        if show(&mut ask) == 0 {
            return None;
        }
    }
    let length = path.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&path[..length]).into())
}

/// A page on the web or a file, with the program that the user chose for it.
pub fn open(what: &str) -> bool {
    // SAFETY: the texts live as long as the call. Above 32 means that it worked.
    unsafe {
        ShellExecuteW(null_mut(), super::wide("open").as_ptr(), super::wide(what).as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32
    }
}

pub fn show_in_folder(path: &Path) {
    let path = path.to_owned();
    // Explorer can take seconds to open.
    std::thread::spawn(move || {
        let _ole = super::drag::Ole::open();
        // SAFETY: the list lives as long as the call, and is freed after it.
        let is_shown = unsafe {
            let place = ILCreateFromPathW(super::wide(&path.to_string_lossy()).as_ptr());
            let is_shown = !place.is_null() && SHOpenFolderAndSelectItems(place, 0, null(), 0) >= 0;
            ILFree(place);
            // Explorer chooses the file after its window is there, and this thread has to be there for that.
            let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while is_shown && std::time::Instant::now() < end {
                let mut message = std::mem::zeroed();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            is_shown
        };
        if !is_shown {
            use std::os::windows::process::CommandExt;
            // Explorer wants the quotes exactly there.
            let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
        }
    });
}

/// Only drives of this PC have a recycle bin. On others Windows would delete a file for good.
fn has_recycle_bin(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return false };
    let drive = format!("{}:\\", char::from(letter));
    // SAFETY: the text lives as long as the call.
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(super::wide(&drive).as_ptr()) == windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED }
}

/// Into the recycle bin. False when its drive has none, and then nothing happens to the file.
pub fn recycle(path: &Path) -> std::io::Result<bool> {
    if !has_recycle_bin(path) {
        return Ok(false);
    }
    let result = to_the_bin(path, FOF_NOERRORUI);
    // Windows can say that it worked after someone said no to deleting it for good.
    if result != 0 || path.exists() {
        return Err(std::io::Error::other(format!("Windows did not move it to the recycle bin (error 0x{result:X})")));
    }
    Ok(true)
}

fn to_the_bin(path: &Path, more: u32) -> i32 {
    // A list of files, which ends with an empty one.
    let mut from = super::wide(&path.to_string_lossy());
    from.push(0);
    // SAFETY: the list lives as long as the call.
    unsafe {
        SHFileOperationW(&mut SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING | more) as u16,
            ..std::mem::zeroed()
        })
    }
}

pub fn delete_asked(path: &Path) -> Result<bool, i32> {
    how_it_went(to_the_bin(path, 0), path.exists())
}

/// Windows can report success after a no, so the file itself is what counts.
fn how_it_went(code: i32, is_still_there: bool) -> Result<bool, i32> {
    const NO: i32 = 0x75;
    const NO_FROM_THE_USER: i32 = 0x4C7;
    match code {
        NO | NO_FROM_THE_USER => Ok(false),
        0 => Ok(!is_still_there),
        code => Err(code),
    }
}

pub fn is_in_use(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    let nobody_else = std::fs::OpenOptions::new().read(true).share_mode(0).open(path);
    nobody_else.is_err_and(|error| error.kind() != std::io::ErrorKind::NotFound)
}

pub fn seconds_here(moment: SystemTime) -> (i64, i32) {
    let since = match moment.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => -(before.duration().as_secs_f64().ceil() as i64),
    };
    let count = |t: FILETIME| i64::from(t.dwHighDateTime) << 32 | i64::from(t.dwLowDateTime);
    // Windows counts from 1601, ten million in a second.
    let time = (since + 11_644_473_600) * 10_000_000;
    let utc = FILETIME { dwHighDateTime: (time >> 32) as u32, dwLowDateTime: time as u32 };
    // Not with FileTimeToLocalFileTime, which takes the summer time of now also for a day in winter.
    // SAFETY: only fills in numbers.
    let ahead = unsafe {
        let (mut parts, mut here_parts, mut here) = (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed());
        let worked = FileTimeToSystemTime(&utc, &mut parts) != 0
            && SystemTimeToTzSpecificLocalTime(null(), &parts, &mut here_parts) != 0
            && SystemTimeToFileTime(&here_parts, &mut here) != 0;
        // What is less than a second got lost, but there was none.
        if worked { count(here) - time } else { 0 }
    };
    (since, (ahead / 10_000_000) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_no_in_the_question_of_windows_is_no_error() {
        let all = [(0, false), (0, true), (0x75, true), (0x4C7, true), (0x20, true)].map(|(code, is_there)| how_it_went(code, is_there));
        assert_eq!(all, [Ok(true), Ok(false), Ok(false), Ok(false), Err(0x20)]);
    }

    #[test]
    fn a_file_that_is_open_is_in_use() {
        let path = std::env::temp_dir().join(format!("oddsnap_in_use_{}.txt", std::process::id()));
        assert!(!is_in_use(&path));
        std::fs::write(&path, b"x").unwrap();
        let file = std::fs::File::open(&path).unwrap();
        assert!(is_in_use(&path));
        drop(file);
        assert!(!is_in_use(&path));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn types_are_as_windows_wants_them() {
        assert_eq!(filter(&[("Pictures", &["png", "jpg"]), ("All", &[])]), "Pictures\0*.png;*.jpg\0All\0*.*\0");
    }

    #[test]
    fn the_clock_here_is_some_quarters_of_an_hour_from_london() {
        let (seconds, ahead) = seconds_here(UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        assert_eq!((seconds, ahead % 900), (1_700_000_000, 0));
        assert!(ahead.abs() <= 14 * 3600);
        assert_eq!(seconds_here(UNIX_EPOCH - Duration::from_secs(5)).0, -5);
    }

    #[test]
    fn a_drive_that_is_not_here_has_no_recycle_bin() {
        assert!(!has_recycle_bin(Path::new(r"\\server\share\a.png")) && !has_recycle_bin(Path::new("a.png")));
        assert!(!recycle(Path::new(r"\\server\share\a.png")).unwrap());
    }
}
