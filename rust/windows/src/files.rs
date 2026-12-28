//! Folders, the clock and names from Windows, and saving a capture.

use oddsnap_core::file_name::{self, Facts, Time};
use oddsnap_core::image::Image;
use oddsnap_core::settings::Settings;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_Pictures, FOLDERID_RoamingAppData, SHGetKnownFolderPath};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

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
