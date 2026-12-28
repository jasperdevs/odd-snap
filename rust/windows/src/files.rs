//! Folders, the clock and names from Windows, and saving a capture.

use oddsnap_core::file_name::{self, Facts, Time};
use oddsnap_core::image::Image;
use oddsnap_core::settings::Settings;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;
use oddsnap_history::Now;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HWND};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SystemParametersInfoW, SPI_GETDESKWALLPAPER, SW_SHOWNORMAL};

fn known(folder: &GUID) -> PathBuf {
    let mut text = null_mut();
    // SAFETY: Windows gives a text that ends with a zero, and wants it freed whatever happened.
    unsafe {
        SHGetKnownFolderPath(folder, 0, null_mut(), &mut text);
        let mut path = PathBuf::new();
        if !text.is_null() {
            let length = (0..).take_while(|i| *text.add(*i) != 0).count();
            path = String::from_utf16_lossy(std::slice::from_raw_parts(text, length)).into();
        }
        CoTaskMemFree(text as _);
        path
    }
}

/// Until this replaces the released OddSnap it has a folder of its own, and touches nothing of the other one.
pub fn test_settings() -> PathBuf {
    known(&FOLDERID_RoamingAppData).join("OddSnap Rust test").join("settings.json")
}

/// For history: the time, and how far it is ahead of UTC here.
pub fn moment() -> Now {
    let utc = SystemTime::now();
    let count = |t: FILETIME| i64::from(t.dwHighDateTime) << 32 | i64::from(t.dwLowDateTime);
    // SAFETY: only fills in numbers.
    let ahead = unsafe {
        let (mut here, mut time) = (std::mem::zeroed(), std::mem::zeroed());
        GetSystemTimeAsFileTime(&mut time);
        FileTimeToLocalFileTime(&time, &mut here);
        count(here) - count(time)
    };
    Now { utc, offset_minutes: (ahead / 600_000_000) as i32 }
}

pub fn now() -> Time {
    // SAFETY: only fills in numbers.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    Time {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
        hour: t.wHour,
        minute: t.wMinute,
        second: t.wSecond,
        millisecond: t.wMilliseconds,
    }
}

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

/// A name that is still free.
/// `after` goes at the end of the name.
pub fn name_for(image: &Image, settings: &Settings, process: &str, after: &str) -> PathBuf {
    let (time, random) = (now(), file_name::random());
    let facts = Facts { time, random: &random, width: image.width, height: image.height, process };
    let name = file_name::format(&settings.file_name, &facts);
    let folder = file_name::folder(&settings.folder, settings.monthly_folders, time);
    file_name::available(&folder, &format!("{name}{after}"), settings.format.ending())
}

/// The picture on the desktop.
pub fn wallpaper() -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    // SAFETY: the length is that of the buffer.
    let known = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, path.as_mut_ptr() as _, 0) } != 0;
    let end = path.iter().position(|letter| *letter == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&path[..end]))).filter(|_| known && end > 0)
}

pub fn ask_where_to_save(owner: HWND, now: Option<&Path>) -> Option<PathBuf> {
    let name = now.and_then(Path::file_name).map_or("screenshot.png".into(), |name| name.to_string_lossy());
    let index = match now.and_then(Path::extension).and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => 2,
        Some("webp") => 3,
        Some("bmp") => 4,
        _ => 1,
    };
    ask_to_save(owner, &name, "PNG\0*.png\0JPEG\0*.jpg;*.jpeg\0WebP\0*.webp\0BMP\0*.bmp\0PDF\0*.pdf\0", "png", index)
}

/// `types` are names and endings, each with a zero after it. `index` is the one that is chosen first, from 1.
pub fn ask_to_save(owner: HWND, name: &str, types: &str, ending: &str, index: u32) -> Option<PathBuf> {
    ask(owner, ("", name), types, ending, index, OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST, GetSaveFileNameW)
}

/// Without a title it is the one of Windows.
pub fn ask_to_open(owner: HWND, title: &str, types: &str) -> Option<PathBuf> {
    ask(owner, (title, ""), types, "", 1, OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY, GetOpenFileNameW)
}

type Dialog = unsafe extern "system" fn(*mut OPENFILENAMEW) -> i32;

fn ask(owner: HWND, (title, name): (&str, &str), types: &str, ending: &str, index: u32, flags: u32, show: Dialog) -> Option<PathBuf> {
    let mut path = crate::wide(name);
    path.resize(32_768, 0);
    let (title, types, ending) = (crate::wide(title), crate::wide(types), crate::wide(ending));
    // SAFETY: all texts live until the dialog is closed, and the length of the buffer is the real one.
    unsafe {
        let mut ask = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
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
        ShellExecuteW(null_mut(), crate::wide("open").as_ptr(), crate::wide(what).as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32
    }
}

pub fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer wants the quotes exactly there.
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// Only drives of this PC have a recycle bin. On others Windows would delete a file for good.
fn has_recycle_bin(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return false };
    let drive = format!("{}:\\", char::from(letter));
    // SAFETY: the text lives as long as the call.
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(crate::wide(&drive).as_ptr()) == windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED }
}

/// For what the user deletes. It is gone for good where there is no recycle bin. False if it is still there.
pub fn delete(path: &Path) -> bool {
    recycle(path).is_ok_and(|is_recycled| is_recycled || std::fs::remove_file(path).is_ok())
}

/// Into the recycle bin. False when its drive has none, and then nothing happens to the file.
pub fn recycle(path: &Path) -> std::io::Result<bool> {
    if !has_recycle_bin(path) {
        return Ok(false);
    }
    // A list of files, which ends with an empty one.
    let mut from = crate::wide(&path.to_string_lossy());
    from.push(0);
    // SAFETY: the list lives as long as the call.
    let result = unsafe {
        SHFileOperationW(&mut SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16,
            ..std::mem::zeroed()
        })
    };
    // Windows can say that it worked after someone said no to deleting it for good.
    if result != 0 || path.exists() {
        return Err(std::io::Error::other(format!("Windows did not move it to the recycle bin (error 0x{result:X})")));
    }
    Ok(true)
}

static SILENT: AtomicBool = AtomicBool::new(false);

/// For tests. A hidden desktop does not hide sounds.
pub fn be_silent() {
    SILENT.store(true, Ordering::Relaxed);
    oddsnap_sounds::be_silent();
}

pub fn is_silent() -> bool {
    SILENT.load(Ordering::Relaxed)
}
