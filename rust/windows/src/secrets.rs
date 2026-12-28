//! Encrypts keys and passwords in the settings file the way the C# app does, so both can read them.

use oddsnap_pages::{Secrets, ENTROPY};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

/// Only this user of this PC can open what it closes.
pub struct ThisUser;

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
}

/// Copies what Windows made, and wipes and frees that.
fn taken(done: i32, made: &CRYPT_INTEGER_BLOB) -> Option<Vec<u8>> {
    if done == 0 || made.pbData.is_null() {
        return None;
    }
    // SAFETY: Windows made this many bytes, and nobody else has them.
    unsafe {
        let bytes = std::slice::from_raw_parts_mut(made.pbData, made.cbData as usize);
        let copy = bytes.to_vec();
        bytes.fill(0);
        LocalFree(made.pbData.cast());
        Some(copy)
    }
}

impl Secrets for ThisUser {
    fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
        let mut made = blob(&[]);
        made.pbData = null_mut();
        // SAFETY: Windows only reads the first two, which live until the call is done.
        let done = unsafe { CryptProtectData(&blob(plain), null(), &blob(ENTROPY), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut made) };
        taken(done, &made)
    }

    fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
        let mut made = blob(&[]);
        made.pbData = null_mut();
        // SAFETY: as above.
        let done = unsafe { CryptUnprotectData(&blob(kept), null_mut(), &blob(ENTROPY), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut made) };
        taken(done, &made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_pages::{Usual, Values};

    const KEY: &str = "GoogleTranslateApiKey";

    #[test]
    fn a_secret_comes_back_and_a_damaged_one_does_not() {
        let mut kept = ThisUser.protect("sleutel é".as_bytes()).unwrap();
        assert!(!kept.windows(4).any(|part| part == b"sleu"));
        assert_eq!(ThisUser.unprotect(&kept).unwrap(), "sleutel é".as_bytes());
        *kept.last_mut().unwrap() ^= 1;
        assert_eq!(ThisUser.unprotect(&kept), None);
        assert_eq!(ThisUser.unprotect(b"no"), None);
    }

    /// Both ways with .NET: `ODDSNAP_KEPT` is what it made of "from C#". Prints one for it.
    #[test]
    #[ignore]
    fn the_same_as_dotnet() {
        let usual = Usual { folder: "x".into(), portable: true };
        let text = format!(r#"{{"{KEY}":"{}"}}"#, std::env::var("ODDSNAP_KEPT").unwrap());
        let mut values = Values::from_json(&text, usual).unwrap();
        assert_eq!(values.secret(KEY, &ThisUser).as_deref(), Some("from C#"));
        assert!(values.set_secret(KEY, "from Rust", &ThisUser));
        println!("KEPT {}", values.text(KEY));
    }
}
