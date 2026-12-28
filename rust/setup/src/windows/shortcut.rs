//! Shortcut files.

use std::path::{Path, PathBuf};
use windows::core::{Interface, Result, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

/// Any thread can work with shortcuts. One that has COM already keeps it.
struct Com(bool);

impl Com {
    fn new() -> Self {
        // SAFETY: undone on the same thread when it is dropped, but only if it worked.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: every object from COM here is gone by now.
            unsafe { CoUninitialize() };
        }
    }
}

fn open(path: &Path) -> Result<(IShellLinkW, IPersistFile)> {
    // SAFETY: COM is there, as both callers have a `Com`.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        if path.exists() {
            file.Load(&HSTRING::from(path), STGM_READ)?;
        }
        Ok((link, file))
    }
}

fn target_of(link: &IShellLinkW) -> Result<PathBuf> {
    let mut text = [0; 1024];
    // SAFETY: the length comes with the buffer, and the file's details are not asked for.
    unsafe { link.GetPath(&mut text, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)? };
    let end = text.iter().position(|letter| *letter == 0).unwrap_or(text.len());
    Ok(PathBuf::from(HSTRING::from_wide(&text[..end]).to_os_string()))
}

pub fn target(path: &Path) -> Result<PathBuf> {
    let _com = Com::new();
    target_of(&open(path)?.0)
}

/// Changes the one that is there, so what else is in it stays: the installer adds the name that Windows groups by.
pub fn write(path: &Path, program: &Path, description: &str) -> Result<()> {
    let _com = Com::new();
    // One that can't be read is replaced.
    let (link, file) = open(path).or_else(|_| open(Path::new("")))?;
    if path.exists() && target_of(&link).is_ok_and(|target| crate::files::same(&target, program)) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let program_text = HSTRING::from(program);
    // SAFETY: only takes texts, and COM is there.
    unsafe {
        link.SetPath(&program_text)?;
        link.SetWorkingDirectory(&HSTRING::from(program.parent().unwrap_or(Path::new(""))))?;
        link.SetIconLocation(&program_text, 0)?;
        link.SetDescription(&HSTRING::from(description))?;
        file.Save(&HSTRING::from(path), true)
    }
}
