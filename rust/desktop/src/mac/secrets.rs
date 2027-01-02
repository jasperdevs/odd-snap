use super::kit::data_folder;
use crate::key_file;
use oddsnap_pages::Secrets;

/// Next to the settings, as in the C# app.
const KEY: &str = "secrets.key";

/// Not the keychain: that would ask the user after every update of a program that Apple does not know.
pub struct ThisUser;

impl Secrets for ThisUser {
    fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
        key_file::protect(&data_folder().join(KEY), plain)
    }

    fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
        key_file::unprotect(&data_folder().join(KEY), kept)
    }
}
