//! The `ImageUploadSettings` of the settings file. Names and usual values are those of the C# app.

use crate::destination::{AiChat, Destination};
use serde_json::{json, Map, Value};

/// The fields that the settings file keeps encrypted. They have to be readable before `Settings::from_json`.
pub const SECRETS: [&str; 17] = [
    "ImgurClientId",
    "ImgurAccessToken",
    "ImgBBApiKey",
    "ImgPileApiToken",
    "GyazoAccessToken",
    "DropboxAccessToken",
    "GoogleDriveAccessToken",
    "OneDriveAccessToken",
    "AzureBlobSasUrl",
    "GitHubToken",
    "ImmichApiKey",
    "FtpPassword",
    "SftpPassword",
    "WebDavPassword",
    "S3AccessKey",
    "S3SecretKey",
    "CustomHeaders",
];

macro_rules! settings {
    ($($field:ident $name:literal $usual:literal,)*) => {
        /// Can't be printed, because it has passwords.
        #[derive(Clone, PartialEq)]
        pub struct Settings {
            $(pub $field: String,)*
            pub sftp_port: i32,
            pub ai_chat: AiChat,
            pub ai_chat_destination_synced: bool,
            pub ai_chat_destination: Destination,
        }

        impl Settings {
            /// What is missing or wrong gets its usual value, so one bad field doesn't lose the others.
            pub fn from_json(all: &Value) -> Self {
                let number = |name: &str| all[name].as_i64();
                Self {
                    $($field: all[$name].as_str().unwrap_or($usual).to_owned(),)*
                    sftp_port: number("SftpPort").and_then(|port| port.try_into().ok()).unwrap_or(22),
                    ai_chat: number("AiChatProvider").map_or(AiChat::GoogleLens, AiChat::from_setting),
                    ai_chat_destination_synced: all["AiChatUploadDestinationSynced"].as_bool().unwrap_or(false),
                    ai_chat_destination: number("AiChatUploadDestination")
                        .and_then(Destination::from_setting)
                        .unwrap_or(Destination::TempHosts),
                }
            }

            pub fn to_json(&self) -> Value {
                let mut all = Map::new();
                $(all.insert($name.to_owned(), json!(self.$field));)*
                all.insert("SftpPort".to_owned(), json!(self.sftp_port));
                all.insert("AiChatProvider".to_owned(), json!(self.ai_chat as i32));
                all.insert("AiChatUploadDestinationSynced".to_owned(), json!(self.ai_chat_destination_synced));
                all.insert("AiChatUploadDestination".to_owned(), json!(self.ai_chat_destination as i32));
                Value::Object(all)
            }
        }
    };
}

settings! {
    imgur_client_id "ImgurClientId" "",
    imgur_access_token "ImgurAccessToken" "",
    imgbb_api_key "ImgBBApiKey" "",
    imgpile_api_token "ImgPileApiToken" "",
    gyazo_access_token "GyazoAccessToken" "",
    dropbox_access_token "DropboxAccessToken" "",
    dropbox_path_prefix "DropboxPathPrefix" "OddSnap",
    google_drive_access_token "GoogleDriveAccessToken" "",
    google_drive_folder_id "GoogleDriveFolderId" "",
    onedrive_access_token "OneDriveAccessToken" "",
    onedrive_folder "OneDriveFolder" "OddSnap",
    azure_blob_sas_url "AzureBlobSasUrl" "",
    github_token "GitHubToken" "",
    github_repo "GitHubRepo" "",
    github_branch "GitHubBranch" "main",
    github_path_prefix "GitHubPathPrefix" "uploads",
    immich_base_url "ImmichBaseUrl" "",
    immich_api_key "ImmichApiKey" "",
    ftp_url "FtpUrl" "",
    ftp_username "FtpUsername" "",
    ftp_password "FtpPassword" "",
    ftp_public_url "FtpPublicUrl" "",
    sftp_host "SftpHost" "",
    sftp_username "SftpUsername" "",
    sftp_password "SftpPassword" "",
    sftp_remote_path "SftpRemotePath" "/",
    sftp_public_url "SftpPublicUrl" "",
    sftp_host_key_fingerprint "SftpHostKeyFingerprint" "",
    webdav_url "WebDavUrl" "",
    webdav_username "WebDavUsername" "",
    webdav_password "WebDavPassword" "",
    webdav_public_url "WebDavPublicUrl" "",
    s3_endpoint "S3Endpoint" "",
    s3_region "S3Region" "auto",
    s3_bucket "S3Bucket" "",
    s3_access_key "S3AccessKey" "",
    s3_secret_key "S3SecretKey" "",
    s3_path_prefix "S3PathPrefix" "",
    s3_public_url "S3PublicUrl" "",
    custom_upload_url "CustomUploadUrl" "",
    custom_file_form_name "CustomFileFormName" "file",
    custom_response_url_path "CustomResponseUrlPath" "url",
    custom_headers "CustomHeaders" "",
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_json(&Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names as they are in the C# source, so that no typo can lose a setting.
    #[test]
    fn has_every_field_of_the_app_with_the_same_usual_value() {
        let Some(source) = crate::text::app_source("UploadService.cs") else { return };
        let class = source.split("public sealed class UploadSettings").nth(1).unwrap();
        let mut fields = Map::new();
        for line in class.lines().filter(|line| line.contains("{ get; set; }")) {
            let name = line.split(" { get").next().unwrap().rsplit(' ').next().unwrap();
            let usual = line.split("} = ").nth(1).map(|usual| usual.trim().trim_end_matches(';'));
            fields.insert(name.to_owned(), match usual {
                None => json!(false),
                Some("AiChatProvider.GoogleLens") => json!(4),
                Some("UploadDestination.TempHosts") => json!(21),
                Some(usual) => serde_json::from_str(usual).unwrap(),
            });
        }
        assert_eq!(fields.len(), 47);
        assert_eq!(Settings::default().to_json(), Value::Object(fields.clone()));
        assert!(SECRETS.iter().all(|name| fields.contains_key(*name)));

        let protection = crate::text::app_source("SensitiveSettingsProtection.cs").unwrap();
        let transform = protection.split("Transform(UploadSettings settings").nth(1).unwrap().split('}').next().unwrap();
        let secrets: Vec<_> = transform.lines().filter_map(|line| line.trim().strip_prefix("settings.")?.split(' ').next()).collect();
        assert_eq!(secrets, SECRETS);
    }

    #[test]
    fn keeps_what_was_set_and_survives_what_is_wrong() {
        let all = json!({"ImgBBApiKey": "key", "SftpPort": 2222, "S3Region": null, "GitHubBranch": 5, "AiChatProvider": 0, "AiChatUploadDestination": 13, "Unknown": 1});
        let settings = Settings::from_json(&all);
        assert_eq!((settings.imgbb_api_key.as_str(), settings.sftp_port), ("key", 2222));
        assert_eq!((settings.s3_region.as_str(), settings.github_branch.as_str()), ("auto", "main"));
        assert_eq!((settings.ai_chat, settings.ai_chat_destination), (AiChat::ChatGpt, Destination::GitHub));
        assert!(Settings::from_json(&settings.to_json()) == settings);
    }

    #[test]
    fn old_choices_become_the_new_ones() {
        let settings = Settings::from_json(&json!({"AiChatProvider": 2, "AiChatUploadDestination": 8}));
        assert_eq!((settings.ai_chat, settings.ai_chat_destination), (AiChat::Claude, Destination::TempHosts));
        let settings = Settings::from_json(&json!({"AiChatProvider": 99, "AiChatUploadDestination": 99}));
        assert_eq!((settings.ai_chat, settings.ai_chat_destination), (AiChat::GoogleLens, Destination::TempHosts));
    }
}
