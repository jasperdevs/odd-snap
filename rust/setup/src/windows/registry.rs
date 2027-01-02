//! Keys below `HKEY_CURRENT_USER`.

use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_SZ,
};

pub enum Value<'a> {
    Text(&'a str),
    Number(u32),
}

/// `None` when it is not there, or no text.
pub fn read(key: &str, name: &str) -> Option<String> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut size = 0;
    // SAFETY: without a buffer it only gives the size, in bytes.
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_SZ, None, None, Some(&mut size)) };
    if found != ERROR_SUCCESS {
        return None;
    }
    let mut text = vec![0_u16; size as usize / 2 + 1];
    let mut size = (text.len() * 2) as u32;
    // SAFETY: the size is the one of the buffer.
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
    let end = text.iter().position(|letter| *letter == 0).unwrap_or(text.len());
    (found == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..end]))
}

/// Makes the key when it is not there.
pub fn write(key: &str, values: &[(&str, Value)]) -> Result<()> {
    let mut open = HKEY::default();
    // SAFETY: the key is closed below, whatever happens in between.
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut open, None)
            .ok()?;
    }
    let result = values.iter().try_for_each(|(name, value)| match value {
        Value::Text(text) => {
            let bytes: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            set(open, name, REG_SZ, &bytes)
        }
        Value::Number(number) => set(open, name, REG_DWORD, &number.to_le_bytes()),
    });
    // SAFETY: it was opened above and is not used after this.
    let _ = unsafe { RegCloseKey(open) };
    result
}

fn set(key: HKEY, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> Result<()> {
    // SAFETY: the key is open, and the length comes with the bytes.
    unsafe { RegSetValueExW(key, &HSTRING::from(name), None, kind, Some(bytes)).ok() }
}

/// One that is not there is no error.
pub fn delete_value(key: &str, name: &str) -> Result<()> {
    use windows::Win32::System::Registry::{RegOpenKeyExW, KEY_SET_VALUE};
    let mut open = HKEY::default();
    // SAFETY: the key is only used when it was opened, and closed after.
    unsafe {
        let opened = RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_SET_VALUE, &mut open);
        if opened != ERROR_SUCCESS {
            return gone_is_fine(opened);
        }
        let deleted = RegDeleteValueW(open, &HSTRING::from(name));
        let _ = RegCloseKey(open);
        gone_is_fine(deleted)
    }
}

/// With everything in it. One that is not there is no error.
pub fn delete_key(key: &str) -> Result<()> {
    // SAFETY: only takes a text.
    gone_is_fine(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) })
}

fn gone_is_fine(result: WIN32_ERROR) -> Result<()> {
    match result {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
        other => other.ok(),
    }
}
