//! Secrets for this user of this computer.

use super::own_folder;
use crate::key_file;

/// Next to the settings, as in the C# app.
const KEY: &str = "secrets.key";

pub struct ThisUser;

impl oddsnap_pages::Secrets for ThisUser {
    fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
        key_file::protect(&own_folder().join(KEY), plain)
    }

    fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
        key_file::unprotect(&own_folder().join(KEY), kept)
    }
}
