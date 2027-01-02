//! Where a capture can go, what each place needs, and how much it takes.

use crate::server::fingerprint;
use crate::settings::Settings;
use crate::text::{blank, escape, format, Translate};
use std::path::Path;
use url::Url;

/// The numbers are in the settings files of users.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Destination {
    None = 0,
    Imgur = 1,
    ImgBb = 2,
    Catbox = 3,
    Litterbox = 4,
    Gyazo = 5,
    FileIo = 6,
    Uguu = 7,
    TransferSh = 8,
    Dropbox = 9,
    GoogleDrive = 10,
    OneDrive = 11,
    AzureBlob = 12,
    GitHub = 13,
    Immich = 14,
    Ftp = 15,
    Sftp = 16,
    WebDav = 17,
    S3Compatible = 18,
    CustomHttp = 19,
    AiChat = 20,
    TempHosts = 21,
    TmpFiles = 22,
    Gofile = 23,
    ImgPile = 24,
}

use Destination as To;

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

impl Destination {
    /// In the order of their numbers.
    pub const ALL: [Self; 25] = [
        To::None,
        To::Imgur,
        To::ImgBb,
        To::Catbox,
        To::Litterbox,
        To::Gyazo,
        To::FileIo,
        To::Uguu,
        To::TransferSh,
        To::Dropbox,
        To::GoogleDrive,
        To::OneDrive,
        To::AzureBlob,
        To::GitHub,
        To::Immich,
        To::Ftp,
        To::Sftp,
        To::WebDav,
        To::S3Compatible,
        To::CustomHttp,
        To::AiChat,
        To::TempHosts,
        To::TmpFiles,
        To::Gofile,
        To::ImgPile,
    ];

    /// `None` for a number that no version ever wrote. transfer.sh is gone, and the free hosts took its place.
    pub fn from_setting(number: i64) -> Option<Self> {
        let destination = *Self::ALL.get(usize::try_from(number).ok()?)?;
        Some(if destination == To::TransferSh { To::TempHosts } else { destination })
    }

    pub fn name(self) -> &'static str {
        match self {
            To::None => "",
            To::Imgur => "Imgur",
            To::ImgBb => "ImgBB",
            To::Catbox => "Catbox",
            To::Litterbox => "Litterbox",
            To::Gyazo => "Gyazo",
            To::FileIo => "file.io",
            To::Uguu => "Uguu",
            To::TransferSh => "transfer.sh",
            To::Dropbox => "Dropbox",
            To::GoogleDrive => "Google Drive",
            To::OneDrive => "OneDrive",
            To::AzureBlob => "Azure Blob",
            To::GitHub => "GitHub",
            To::Immich => "Immich",
            To::Ftp => "FTP",
            To::Sftp => "SFTP",
            To::WebDav => "WebDAV",
            To::S3Compatible => "S3",
            To::CustomHttp => "Custom",
            To::AiChat => "AI redirects",
            To::TempHosts => "Filter between free/no-setup hosts",
            To::TmpFiles => "tmpfiles.org",
            To::Gofile => "Gofile",
            To::ImgPile => "imgpile",
        }
    }

    /// The file in the assets with its logo.
    pub fn logo(self) -> Option<&'static str> {
        Some(match self {
            To::Imgur => "imgur_sq.png",
            To::ImgBb => "imgbb_sq.png",
            To::Catbox => "catbox_sq.png",
            To::Litterbox => "litterbox_sq.png",
            To::Gyazo => "gyazo_sq.png",
            To::FileIo => "fileio_sq.png",
            To::Uguu => "uguu_sq.png",
            To::TmpFiles => "tmpfiles_sq.png",
            To::Gofile => "gofile_sq.png",
            To::ImgPile => "imgpile_sq.png",
            To::Dropbox => "dropbox_sq.png",
            To::GoogleDrive => "gdrive_sq.png",
            To::OneDrive => "onedrive_sq.png",
            To::AzureBlob => "azure_sq.png",
            To::GitHub => "github_sq.png",
            To::Immich => "immich_sq.png",
            To::S3Compatible => "aws_sq.png",
            _ => return None,
        })
    }

    /// The most bytes that it takes.
    pub fn max_size(self, file: &Path) -> u64 {
        match self {
            To::Imgur if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")) => 200 * MB,
            To::Imgur => 20 * MB,
            To::ImgBb => 32 * MB,
            To::Catbox => 200 * MB,
            To::Litterbox => GB,
            To::Gyazo => 25 * MB,
            To::Uguu => 128 * MB,
            To::Dropbox => 150 * MB,
            To::OneDrive => 250 * MB,
            To::FileIo | To::GitHub | To::TempHosts | To::TmpFiles | To::ImgPile => 100 * MB,
            To::GoogleDrive | To::AzureBlob | To::Immich | To::Ftp | To::Sftp | To::WebDav | To::S3Compatible => 5 * GB,
            To::None | To::TransferSh | To::CustomHttp | To::AiChat | To::Gofile => i64::MAX as u64,
        }
    }

    /// What still has to be filled in before it can be used.
    pub fn setup_error(self, s: &Settings, translate: &Translate) -> Option<String> {
        let needed: &[(&str, &str)] = match self {
            To::None => return Some("Choose an upload destination in Settings -> Uploads.".to_owned()),
            To::TransferSh => return Some("transfer.sh is no longer supported. Choose Temp Hosts or another upload destination.".to_owned()),
            To::Imgur => &[(&s.imgur_client_id, "Imgur client ID")],
            To::ImgBb => &[(&s.imgbb_api_key, "ImgBB API key")],
            To::ImgPile => &[(&s.imgpile_api_token, "imgpile API token")],
            To::Gyazo => &[(&s.gyazo_access_token, "Gyazo access token")],
            To::Dropbox => &[(&s.dropbox_access_token, "Dropbox access token")],
            To::GoogleDrive => &[(&s.google_drive_access_token, "Google Drive access token")],
            To::OneDrive => &[(&s.onedrive_access_token, "OneDrive access token")],
            To::AzureBlob => &[(&s.azure_blob_sas_url, "Azure Blob SAS URL")],
            To::GitHub => &[(&s.github_token, "GitHub token"), (&s.github_repo, "GitHub repo")],
            To::Immich => &[(&s.immich_base_url, "Immich base URL"), (&s.immich_api_key, "Immich API key")],
            To::Ftp => &[(&s.ftp_url, "FTP URL"), (&s.ftp_username, "FTP username")],
            To::Sftp => &[
                (&s.sftp_host, "SFTP host"),
                (&s.sftp_username, "SFTP username"),
                (if fingerprint(&s.sftp_host_key_fingerprint).is_some() { "ok" } else { "" }, "SFTP host key fingerprint"),
            ],
            To::WebDav => &[(&s.webdav_url, "WebDAV URL"), (&s.webdav_username, "WebDAV username")],
            To::S3Compatible => &[
                (&s.s3_endpoint, "S3 endpoint"),
                (&s.s3_bucket, "S3 bucket"),
                (&s.s3_access_key, "S3 access key"),
                (&s.s3_secret_key, "S3 secret key"),
            ],
            To::CustomHttp => &[(&s.custom_upload_url, "Custom upload URL")],
            _ => &[],
        };
        let (_, missing) = needed.iter().find(|(value, _)| blank(value))?;
        Some(format(translate, "{0} not configured. Add or update it in Settings -> Uploads.", &[missing]))
    }

    /// Passwords and captures don't go to an address that anyone on the way can read.
    pub fn security_error(self, s: &Settings) -> Option<&'static str> {
        let safe = |url: &str| Url::parse(url).is_ok_and(|url| url.scheme() == "https");
        match self {
            To::WebDav if !safe(&s.webdav_url) => Some("WebDAV uploads require an HTTPS URL."),
            // Without one it gets https later.
            To::S3Compatible if s.s3_endpoint.contains("://") && !safe(&s.s3_endpoint) => Some("S3 uploads require an HTTPS endpoint."),
            To::Immich if !safe(&s.immich_base_url) => Some("Immich uploads require an HTTPS server URL."),
            To::CustomHttp if !safe(&s.custom_upload_url) => Some("Custom uploads require an HTTPS URL."),
            _ => None,
        }
    }
}

/// The logo for the name of a host in the history.
pub fn history_logo(provider: &str) -> Option<&'static str> {
    let provider = provider.trim();
    if provider.eq_ignore_ascii_case("transfer.sh") {
        return Some("transfer_sq.png");
    }
    Destination::ALL.iter().find(|to| to.name().eq_ignore_ascii_case(provider))?.logo()
}

/// `automatic` is the setting `AutoUploadScreenshots`.
pub fn uploads_screenshot(to: Destination, automatic: bool, has_file: bool, ai_redirect: bool) -> bool {
    has_file
        && match to {
            To::None => false,
            To::AiChat => ai_redirect,
            _ => automatic,
        }
}

/// Sites that a capture can be opened in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiChat {
    None = -1,
    ChatGpt = 0,
    Claude = 1,
    // 2 was a second one for Claude.
    Gemini = 3,
    GoogleLens = 4,
}

impl AiChat {
    pub fn from_setting(number: i64) -> Self {
        match number {
            -1 => Self::None,
            0 => Self::ChatGpt,
            1 | 2 => Self::Claude,
            3 => Self::Gemini,
            _ => Self::GoogleLens,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::ChatGpt => "ChatGPT",
            Self::Claude => "Claude",
            Self::Gemini => "Gemini",
            Self::GoogleLens => "Google Lens",
        }
    }

    /// The page to open, or nothing.
    pub fn start_url(self) -> &'static str {
        match self {
            Self::None => "",
            Self::ChatGpt => "https://chatgpt.com/",
            Self::Claude => "https://claude.ai/new",
            Self::Gemini => "https://gemini.google.com/app",
            Self::GoogleLens => "https://lens.google.com/search?hl=en&country=us",
        }
    }
}

/// Searches with an image that is already on the internet.
pub fn google_lens_url(image: &str) -> Result<String, &'static str> {
    match Url::parse(image) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => {
            Ok(format!("https://lens.google.com/uploadbyurl?url={}&hl=en&country=us", escape(url.as_str())))
        }
        _ => Err("Google Lens needs an absolute image URL."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::english;

    fn setup(to: To, s: &Settings) -> Option<String> {
        to.setup_error(s, &english)
    }

    #[test]
    fn numbers_names_and_logos_are_those_of_the_app() {
        let Some(source) = crate::text::app_source("UploadService.cs") else { return };
        let numbers = source.split("public enum UploadDestination").nth(1).unwrap().split('}').next().unwrap();
        let numbers: Vec<_> = numbers.lines().filter_map(|line| line.trim().trim_end_matches(',').split_once(" = ")).collect();
        assert_eq!(numbers.len(), To::ALL.len());
        for ((name, number), to) in numbers.into_iter().zip(To::ALL) {
            assert_eq!((name.to_lowercase(), number.parse().unwrap()), (format!("{to:?}").to_lowercase(), to as i32));
            if to != To::None {
                assert!(source.contains(&format!("UploadDestination.{name} => \"{}\"", to.name())), "{name}");
            }
            if let Some(logo) = to.logo() {
                assert!(source.contains(&format!("\"Assets/{logo}\"")));
                assert_eq!(history_logo(&to.name().to_uppercase()), Some(logo));
            }
        }
        assert_eq!(history_logo("transfer.sh"), Some("transfer_sq.png"));
        assert_eq!((history_logo(""), history_logo("FTP")), (None, None));
    }

    #[test]
    fn reads_the_setting() {
        assert_eq!(To::from_setting(24), Some(To::ImgPile));
        assert_eq!(To::from_setting(8), Some(To::TempHosts));
        assert_eq!((To::from_setting(25), To::from_setting(-1)), (None, None));
    }

    #[test]
    fn only_safe_addresses_are_used() {
        let mut s = Settings::default();
        for (url, safe) in [
            ("https://immich.example.com", true),
            ("https://immich.example.com:2283/api", true),
            ("http://immich.example.com", false),
            ("ftp://immich.example.com", false),
            ("//missing-scheme.example.com", false),
            ("not a url at all", false),
            ("javascript:alert(1)", false),
            ("", false),
        ] {
            s.immich_base_url = url.to_owned();
            s.custom_upload_url = url.to_owned();
            s.webdav_url = url.to_owned();
            for to in [To::Immich, To::CustomHttp, To::WebDav] {
                assert_eq!(to.security_error(&s).is_none(), safe, "{url}");
            }
        }
        for (endpoint, safe) in [("s3.us-east-1.amazonaws.com", true), ("https://s3.example.com", true), ("http://s3.example.com", false)] {
            s.s3_endpoint = endpoint.to_owned();
            assert_eq!(To::S3Compatible.security_error(&s).is_none(), safe);
        }
        for to in [To::Imgur, To::Catbox, To::Ftp] {
            assert_eq!(to.security_error(&Settings::default()), None);
        }
    }

    #[test]
    fn says_what_is_missing() {
        let mut s = Settings::default();
        assert!(setup(To::None, &s).unwrap().contains("Choose"));
        assert!(setup(To::TransferSh, &s).unwrap().contains("Temp Hosts"));
        assert_eq!(setup(To::Imgur, &s).unwrap(), "Imgur client ID not configured. Add or update it in Settings -> Uploads.");
        assert_eq!(setup(To::Catbox, &s), None);
        s.imgur_client_id = "abc".to_owned();
        assert_eq!(setup(To::Imgur, &s), None);
        s.github_token = "abc".to_owned();
        assert!(setup(To::GitHub, &s).unwrap().contains("GitHub repo"));

        s.sftp_host = "example.com".to_owned();
        s.sftp_username = "user".to_owned();
        assert!(setup(To::Sftp, &s).unwrap().contains("fingerprint"));
        s.sftp_host_key_fingerprint = "abcd1234".to_owned();
        assert!(setup(To::Sftp, &s).is_some());
        s.sftp_host_key_fingerprint = ["ab"; 32].join(":");
        assert_eq!(setup(To::Sftp, &s), None);
    }

    #[test]
    fn sizes() {
        let (png, gif) = (Path::new("a.png"), Path::new("a.GIF"));
        assert_eq!((To::Imgur.max_size(gif), To::Imgur.max_size(png)), (200 * MB, 20 * MB));
        assert_eq!((To::ImgBb.max_size(png), To::Litterbox.max_size(png)), (32 * MB, 1024 * MB));
        assert_eq!(To::AiChat.max_size(png), i64::MAX as u64);
    }

    #[test]
    fn ai_sites() {
        assert_eq!(AiChat::from_setting(2).start_url(), "https://claude.ai/new");
        assert_eq!((AiChat::None.start_url(), AiChat::GoogleLens.name()), ("", "Google Lens"));
        assert_eq!(
            google_lens_url("https://i.example.com/shot.png").unwrap(),
            "https://lens.google.com/uploadbyurl?url=https%3A%2F%2Fi.example.com%2Fshot.png&hl=en&country=us"
        );
        for bad in ["not a url", "ftp://example.com/a.png", "javascript:alert(1)", "file:///C:/secret.png"] {
            assert!(google_lens_url(bad).is_err());
        }
        assert!(!uploads_screenshot(To::None, true, true, false));
        assert!(uploads_screenshot(To::AiChat, false, true, true) && !uploads_screenshot(To::AiChat, true, true, false));
        assert!(uploads_screenshot(To::Imgur, true, true, false) && !uploads_screenshot(To::Imgur, true, false, false));
    }
}
