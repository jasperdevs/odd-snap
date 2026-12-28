//! Folders, the clock and names from Windows, and saving a capture.

use oddsnap_core::file_name::{self, Facts, Time};
use oddsnap_core::image::{Format, Image};
use oddsnap_core::settings::Settings;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, MB_ICONERROR};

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

/// Where the installed app keeps its settings.
pub fn settings() -> PathBuf {
    known(&FOLDERID_RoamingAppData).join("OddSnap").join("settings.json")
}

/// Where captures go when no other folder was chosen.
pub fn pictures() -> PathBuf {
    known(&FOLDERID_Pictures).join("OddSnap")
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

pub fn save(image: &Image, settings: &Settings, process: &str) -> Result<PathBuf> {
    let (time, random) = (now(), file_name::random());
    let facts = Facts { time, random: &random, width: image.width, height: image.height, process };
    let name = file_name::format(&settings.file_name, &facts);
    let folder = file_name::folder(&settings.folder, settings.monthly_folders, time);
    let bytes = image
        .file(settings.format, settings.jpeg_quality)
        .ok_or_else(|| Error::other("this picture cannot be saved in the chosen format"))?;
    let path = file_name::available(&folder, &name, settings.format.ending());
    file_name::write(&path, &bytes)?;
    Ok(path)
}

/// In the format that its ending says.
pub fn save_to(image: &Image, path: &Path) -> Result<()> {
    let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
    let format = match ending.to_str() {
        Some("jpg" | "jpeg") => Format::Jpeg,
        Some("bmp") => Format::Bmp,
        _ => Format::Png,
    };
    let bytes = image.file(format, 92).ok_or_else(|| Error::other("this picture cannot be saved in that format"))?;
    file_name::write(path, &bytes)
}

pub fn ask_where_to_save(owner: HWND, now: Option<&Path>) -> Option<PathBuf> {
    let name = now.and_then(Path::file_name).map_or("screenshot.png".into(), |name| name.to_string_lossy());
    let mut path = crate::wide(&name);
    path.resize(32_768, 0);
    let types = crate::wide("PNG\0*.png\0JPEG\0*.jpg;*.jpeg\0BMP\0*.bmp\0");
    let ending = crate::wide("png");
    let index = match now.and_then(Path::extension).and_then(|e| e.to_str()) {
        Some("jpg" | "jpeg") => 2,
        Some("bmp") => 3,
        _ => 1,
    };
    // SAFETY: all texts live until the dialog is closed, and the length of the buffer is the real one.
    unsafe {
        let mut ask = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: types.as_ptr(),
            nFilterIndex: index,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as u32,
            lpstrDefExt: ending.as_ptr(),
            Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
            ..std::mem::zeroed()
        };
        if GetSaveFileNameW(&mut ask) == 0 {
            return None;
        }
    }
    let length = path.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&path[..length]).into())
}

pub fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer wants the quotes exactly there.
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// Into the recycle bin, or gone for good where there is none, as in Explorer. False if it is still there.
pub fn recycle(path: &Path) -> bool {
    // A list of files, which ends with an empty one.
    let mut from = crate::wide(&path.to_string_lossy());
    from.push(0);
    // SAFETY: the list lives as long as the call.
    let result = unsafe {
        SHFileOperationW(&mut SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16,
            ..std::mem::zeroed()
        })
    };
    result == 0 && !path.exists()
}

/// Until there are messages that say what went wrong.
pub fn beep() {
    // SAFETY: takes only a number.
    unsafe { MessageBeep(MB_ICONERROR) };
}
