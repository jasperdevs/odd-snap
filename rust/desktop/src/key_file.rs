//! Secrets of the user, where the system has no safe place that the C# app used: encrypted with a key in a file that only
//! the user can read. The bytes are a nonce of 12, a tag of 16 and then the text, so the C# app and this one can read
//! what the other wrote.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use oddsnap_pages::ENTROPY;
use std::io::{self, Write};
use std::path::Path;

const NONCE: usize = 12;
const TAG: usize = 16;

fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes)
}

fn read_key(file: &Path) -> io::Result<Option<[u8; 32]>> {
    match std::fs::read(file) {
        // Cut off, for example by a full disk.
        Ok(bytes) => bytes.try_into().map(Some).map_err(|_| io::ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// A new one when there is none. One that is there but cannot be read stays: without it every secret would be lost.
fn key(file: &Path) -> io::Result<[u8; 32]> {
    if let Some(key) = read_key(file)? {
        return Ok(key);
    }
    let key = random::<32>()?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Not there before all of it is written.
    let next = file.with_extension("new");
    let mut options = std::fs::File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut open = options.open(&next)?;
    open.write_all(&key)?;
    open.sync_all()?;
    drop(open);
    std::fs::rename(&next, file)?;
    Ok(key)
}

pub fn protect(file: &Path, plain: &[u8]) -> Option<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(&key(file).ok()?).ok()?;
    let nonce = random::<NONCE>().ok()?;
    let made = cipher.encrypt(&Nonce::from(nonce), Payload { msg: plain, aad: ENTROPY }).ok()?;
    let (text, tag) = made.split_at(plain.len());
    Some([&nonce, tag, text].concat())
}

pub fn unprotect(file: &Path, kept: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = kept.split_first_chunk::<NONCE>()?;
    let (tag, text) = rest.split_at_checked(TAG)?;
    let cipher = Aes256Gcm::new_from_slice(&read_key(file).ok()??).ok()?;
    cipher.decrypt(&Nonce::from(*nonce), Payload { msg: &[text, tag].concat(), aad: ENTROPY }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct File(std::path::PathBuf);

    impl File {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("oddsnap-key-{name}-{}", std::process::id())).join("secrets.key"))
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    #[test]
    fn secrets_come_back_and_changed_ones_do_not() {
        let file = File::new("back");
        assert_eq!(unprotect(&file.0, &[0; 40]), None);
        assert!(!file.0.exists());
        for text in ["", "sk-made-up", "日本語"] {
            let kept = protect(&file.0, text.as_bytes()).unwrap();
            assert_eq!(kept.len(), text.len() + 28);
            assert_eq!(unprotect(&file.0, &kept).unwrap(), text.as_bytes());
            let mut changed = kept.clone();
            *changed.last_mut().unwrap() ^= 1;
            assert_eq!(unprotect(&file.0, &changed), None);
        }
        assert_ne!(protect(&file.0, b"a"), protect(&file.0, b"a"));
        assert_eq!(unprotect(&file.0, &[1; 20]), None);
    }

    #[test]
    fn a_key_that_was_cut_off_is_not_replaced() {
        let file = File::new("cut");
        std::fs::create_dir_all(file.0.parent().unwrap()).unwrap();
        for bytes in [&b""[..], &[7; 31]] {
            std::fs::write(&file.0, bytes).unwrap();
            assert_eq!((protect(&file.0, b"a"), unprotect(&file.0, &[1; 40])), (None, None));
            assert_eq!(std::fs::read(&file.0).unwrap(), bytes);
        }
    }

    /// Made with `AesGcm` of .NET as the C# app does it.
    #[test]
    fn what_the_csharp_app_wrote_can_be_read() {
        let file = File::new("csharp");
        std::fs::create_dir_all(file.0.parent().unwrap()).unwrap();
        std::fs::write(&file.0, std::array::from_fn::<u8, 32, _>(|i| i as u8)).unwrap();
        let kept: Vec<u8> = include_str!("key_file_csharp.txt").trim().as_bytes().chunks(2).map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap()).collect();
        assert_eq!(unprotect(&file.0, &kept).as_deref(), Some(&b"made-up secret"[..]));
    }
}
