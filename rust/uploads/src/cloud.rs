//! Accounts of the user in the cloud. Most need another request to make the link.

use crate::request::{Failure, Form, Outcome, Piece, Request};
use crate::text::{blank, escape, escape_path, or, text_at};
use crate::time::{ticks, utc};
use crate::uploader::Job;
use serde_json::{json, Value};
use url::Url;

type Result<T = Outcome> = std::result::Result<T, Failure>;

const FILE: &str = "application/octet-stream";

pub fn content_type(name: &str) -> &'static str {
    let ending = name.rsplit_once('.').map_or(String::new(), |(_, ending)| ending.to_ascii_lowercase());
    match ending.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        _ => FILE,
    }
}

/// Headers can't have other letters than these.
fn ascii_json(json: &Value) -> String {
    let mut out = String::new();
    for letter in json.to_string().chars() {
        if letter.is_ascii() && letter != '\x7f' {
            out.push(letter);
        } else {
            out.extend(letter.encode_utf16(&mut [0; 2]).iter().map(|unit| format!("\\u{unit:04x}")));
        }
    }
    out
}

pub fn dropbox(job: &Job) -> Result {
    let token = &job.settings.dropbox_access_token;
    let path = format!("/{}/{}", or(&job.settings.dropbox_path_prefix, "OddSnap").trim_matches('/'), job.name);
    let about = json!({"path": path, "mode": "add", "autorename": true, "mute": false});
    let upload = Request::new("POST", "https://content.dropboxapi.com/2/files/upload")
        .bearer(token)
        .header("Dropbox-API-Arg", ascii_json(&about))
        .file(job.file, FILE)
        .asking_first();
    let uploaded = job.ask(&upload)?;
    if !uploaded.ok() {
        return Ok(uploaded.failed("Dropbox upload"));
    }

    // Dropbox renames a file when there already is one with that name. The link has to be for the new one.
    let path = text_at(&uploaded.json, &["path_lower"]).or(text_at(&uploaded.json, &["id"])).unwrap_or(&path);
    let ask = |what: &str, json: Value| job.ask(&Request::new("POST", format!("https://api.dropboxapi.com/2/sharing/{what}")).bearer(token).json(&json));
    let shared = ask("create_shared_link_with_settings", json!({"path": path}))?;
    let link = if shared.ok() {
        text_at(&shared.json, &["url"]).map(dropbox_raw)
    } else if shared.text.contains("shared_link_already_exists") {
        let list = ask("list_shared_links", json!({"path": path, "direct_only": true}))?;
        text_at(&list.json["links"][0], &["url"]).map(dropbox_raw)
    } else {
        None
    };
    Ok(link.map_or_else(|| Outcome::error("Dropbox share link creation failed"), Outcome::link))
}

/// The address of the image itself and not of the page around it.
fn dropbox_raw(link: &str) -> String {
    let Ok(mut url) = Url::parse(link) else { return link.to_owned() };
    let query = url.query().unwrap_or_default().to_owned();
    let is_view = |name: &str| name.eq_ignore_ascii_case("dl") || name.eq_ignore_ascii_case("raw");
    let kept = query.split('&').filter(|part| !part.is_empty() && !is_view(part.split('=').next().unwrap_or_default()));
    url.set_query(Some(&kept.chain(["raw=1"]).collect::<Vec<_>>().join("&")));
    url.into()
}

pub fn google_drive(job: &Job) -> Result {
    let s = job.settings;
    let mut about = json!({"name": job.name});
    if !blank(&s.google_drive_folder_id) {
        about["parents"] = json!([s.google_drive_folder_id]);
    }
    let kind = content_type(&job.name);
    let post = |url: String| Request::new("POST", url).bearer(&s.google_drive_access_token);

    let uploaded = if job.size <= 5 * 1024 * 1024 {
        let url = "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,webViewLink,webContentLink";
        let form = Form::new().json("metadata", &about).file("file", job.file, kind);
        let uploaded = job.ask(&post(url.to_owned()).form(form))?;
        if !uploaded.ok() {
            return Ok(uploaded.failed("Google Drive upload"));
        }
        uploaded
    } else {
        // A large one gets its own address first.
        let url = "https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable&fields=id";
        let start = post(url.to_owned())
            .header("X-Upload-Content-Type", kind)
            .header("X-Upload-Content-Length", job.size.to_string())
            .json(&about);
        let started = job.ask(&start)?;
        if !started.ok() {
            return Ok(started.failed("Google Drive upload session"));
        }
        let Some(address) = started.location else {
            return Ok(Outcome::error("Google Drive did not return an upload session URL."));
        };
        let uploaded = job.ask(&Request::new("PUT", address).file(job.file, kind))?;
        if !uploaded.ok() {
            return Ok(uploaded.failed("Google Drive resumable upload"));
        }
        uploaded
    };
    let Some(id) = text_at(&uploaded.json, &["id"]) else {
        return Ok(Outcome::error("Google Drive returned no file ID"));
    };

    let share = post(format!("https://www.googleapis.com/drive/v3/files/{id}/permissions")).json(&json!({"role": "reader", "type": "anyone"}));
    let shared = job.ask(&share)?;
    Ok(if shared.ok() {
        Outcome::link(format!("https://drive.google.com/file/d/{id}/view"))
    } else {
        shared.failed("Google Drive permissions")
    })
}

pub fn onedrive(job: &Job) -> Result {
    let token = &job.settings.onedrive_access_token;
    let folder = or(&job.settings.onedrive_folder, "OddSnap").trim_matches('/');
    let url = format!("https://graph.microsoft.com/v1.0/me/drive/root:/{}/{}:/content", escape_path(folder), escape(&job.name));
    let uploaded = job.ask(&Request::new("PUT", url).bearer(token).file(job.file, FILE))?;
    if !uploaded.ok() {
        return Ok(uploaded.failed("OneDrive upload"));
    }
    let Some(id) = text_at(&uploaded.json, &["id"]) else {
        return Ok(Outcome::error("OneDrive returned no item ID"));
    };
    let share = Request::new("POST", format!("https://graph.microsoft.com/v1.0/me/drive/items/{id}/createLink"))
        .bearer(token)
        .json(&json!({"type": "view", "scope": "anonymous"}));
    let shared = job.ask(&share)?;
    Ok(if !shared.ok() {
        shared.failed("OneDrive share")
    } else {
        text_at(&shared.json, &["link", "webUrl"]).map_or_else(|| Outcome::error("OneDrive returned no share URL"), Outcome::link)
    })
}

pub fn azure_blob(job: &Job) -> Result {
    let Some(mut url) = Url::parse(job.settings.azure_blob_sas_url.trim()).ok().filter(|url| url.scheme() == "https") else {
        return Ok(Outcome::error("Azure Blob SAS URL must be an HTTPS URL."));
    };
    url.set_path(&format!("{}/{}", url.path().trim_end_matches('/'), escape(&job.name)));
    let upload = Request::new("PUT", url.as_str())
        .header("x-ms-blob-type", "BlockBlob")
        .file(job.file, content_type(&job.name))
        .asking_first();
    // The rest of the address is the key to the storage.
    url.set_query(None);
    url.set_fragment(None);
    Ok(job.refused(&upload)?.map_or_else(|| Outcome::link(url), |answer| answer.failed("Azure Blob")))
}

/// Files up to 1 MB come with their content, in base64.
const MOST_OF_A_GITHUB_FILE: u64 = 4 * 1024 * 1024;

pub fn github(job: &Job) -> Result {
    let s = job.settings;
    let folder = s.github_path_prefix.trim_matches('/');
    let path = if blank(&s.github_path_prefix) { escape(&job.name) } else { escape_path(&format!("{folder}/{}", job.name)) };
    let branch = or(&s.github_branch, "main");
    let url = format!("https://api.github.com/repos/{}/contents/{path}", s.github_repo);
    let request = |method, url: &str| Request::new(method, url).bearer(&s.github_token).header("X-GitHub-Api-Version", "2022-11-28");
    let upload = |replaced: Option<&str>| {
        // Written by hand, because the file is too large to have in memory.
        let start = format!("{{\"message\":{},\"content\":\"", json!(format!("Upload {}", job.name)));
        let sha = replaced.map_or(String::new(), |sha| format!(",\"sha\":{}", json!(sha)));
        let end = format!("\",\"branch\":{}{sha}}}", json!(branch));
        let mut request = request("PUT", &url).header("Content-Type", "application/json");
        request.body = vec![Piece::Text(start), Piece::FileBase64(job.file.to_owned()), Piece::Text(end)];
        job.refused(&request)
    };

    let mut refusal = upload(None)?;
    if refusal.as_ref().is_some_and(|answer| answer.status == 422) {
        // It was uploaded before, and edited since. GitHub wants to know which version is replaced.
        let existing = job.send(&request("GET", &format!("{url}?ref={}", escape(branch))))?;
        if existing.ok() {
            let existing = existing.answer_up_to(MOST_OF_A_GITHUB_FILE)?;
            if let Some(sha) = text_at(&existing.json, &["sha"]) {
                refusal = upload(Some(sha))?;
            }
        }
    }
    Ok(match refusal {
        None => Outcome::link(format!("https://raw.githubusercontent.com/{}/{branch}/{path}", s.github_repo)),
        Some(answer) => answer.failed("GitHub"),
    })
}

pub fn immich(job: &Job) -> Result {
    let s = job.settings;
    let server = s.immich_base_url.trim_end_matches('/');
    let about = std::fs::metadata(job.file).map_err(Failure::File)?;
    let modified = about.modified().map_err(Failure::File)?;
    // Not every file system knows when a file was made.
    let created = about.created().unwrap_or(modified);
    let full_path = std::path::absolute(job.file).map_err(Failure::File)?;
    // The same as in the C# app, so Immich knows a file that it already has.
    let id = format!("{}-{}-{}-{}", computer_name(), full_path.display(), about.len(), ticks(modified));
    let form = Form::new()
        .text("deviceAssetId", &id)
        .text("deviceId", "OddSnap")
        .text("fileCreatedAt", &utc(created).iso)
        .text("fileModifiedAt", &utc(modified).iso)
        .text("filename", &job.name)
        .file("assetData", job.file, FILE);
    let uploaded = job.ask(&Request::new("POST", format!("{server}/api/assets")).header("x-api-key", &s.immich_api_key).form(form))?;
    Ok(if !uploaded.ok() {
        uploaded.failed("Immich upload")
    } else {
        match text_at(&uploaded.json, &["id"]) {
            Some(id) => Outcome::link(format!("{server}/photos/{id}")),
            None => Outcome::error("Immich returned no asset ID"),
        }
    })
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::fs::read_to_string("/proc/sys/kernel/hostname"))
        .map_or_else(|_| "PC".to_owned(), |name| name.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{reply, upload, upload_file, Script, TempFile};
    use crate::{Destination as To, Settings};

    #[test]
    fn dropbox_links_keep_their_keys() {
        for (link, expected) in [
            ("https://www.dropbox.com/s/id/image.png?dl=0", "https://www.dropbox.com/s/id/image.png?raw=1"),
            ("https://www.dropbox.com/scl/fi/id/image.png?rlkey=a%2Bb&e=1&dl=0", "https://www.dropbox.com/scl/fi/id/image.png?rlkey=a%2Bb&e=1&raw=1"),
            ("https://www.dropbox.com/s/id/image.png?dl=1&rlkey=key", "https://www.dropbox.com/s/id/image.png?rlkey=key&raw=1"),
            ("https://www.dropbox.com/s/id/image.png?raw=0", "https://www.dropbox.com/s/id/image.png?raw=1"),
            ("https://www.dropbox.com/s/id/image.png", "https://www.dropbox.com/s/id/image.png?raw=1"),
            ("https://www.dropbox.com/s/id/image.png?rlkey=key#preview", "https://www.dropbox.com/s/id/image.png?rlkey=key&raw=1#preview"),
            ("https://www.dropbox.com/s/id/image.png?dl=0&raw=0&rlkey=key", "https://www.dropbox.com/s/id/image.png?rlkey=key&raw=1"),
        ] {
            assert_eq!(dropbox_raw(link), expected);
        }
    }

    #[test]
    fn dropbox_shares_the_renamed_file() {
        let settings = Settings { dropbox_access_token: "t".into(), dropbox_path_prefix: "/Bilder é😀/".into(), ..Settings::default() };
        let answers = [
            (200, r#"{"path_lower":"/x/shot (1).png"}"#),
            (409, r#"{"error_summary":"shared_link_already_exists/."}"#),
            (200, r#"{"links":[{"url":"https://www.dropbox.com/a?dl=0"}]}"#),
        ];
        let (outcome, asked) = upload(To::Dropbox, &settings, answers);
        assert_eq!(outcome.url, "https://www.dropbox.com/a?raw=1");
        assert!(asked[0].ask_first && asked[0].body == "picture");
        let about = asked[0].header("Dropbox-API-Arg").unwrap();
        assert!(about.is_ascii());
        assert_eq!(serde_json::from_str::<Value>(about).unwrap()["path"], "/Bilder é😀/shot #1.png");
        assert_eq!(asked[1].json(), json!({"path": "/x/shot (1).png"}));
        assert_eq!(asked[2].json(), json!({"path": "/x/shot (1).png", "direct_only": true}));
        assert!(asked.iter().all(|asked| asked.header("Authorization") == Some("Bearer t")));

        let (outcome, _) = upload(To::Dropbox, &settings, [(200, "{}"), (403, "no")]);
        assert_eq!(outcome.error, "Dropbox share link creation failed");
    }

    #[test]
    fn google_drive_small_and_large() {
        let settings = Settings { google_drive_access_token: "t".into(), google_drive_folder_id: "folder".into(), ..Settings::default() };
        let (outcome, asked) = upload(To::GoogleDrive, &settings, [(200, r#"{"id":"7"}"#), (200, "{}")]);
        assert_eq!(outcome.url, "https://drive.google.com/file/d/7/view");
        let about: Value = serde_json::from_str(asked[0].field("metadata").unwrap()).unwrap();
        assert_eq!(about, json!({"name": "shot #1.png", "parents": ["folder"]}));
        assert!(asked[0].body.contains("Content-Type: image/png\r\n\r\npicture"));
        assert_eq!(asked[1].json(), json!({"role": "reader", "type": "anyone"}));

        let file = TempFile::new("a.mp4", &vec![b'a'; (5 << 20) + 1]);
        let started = crate::Response { location: Some("https://upload.example/7".into()), ..reply(200, "") };
        let script = Script::new([Ok(started), Ok(reply(200, r#"{"id":"7"}"#)), Ok(reply(403, r#"{"error":{"message":"No sharing"}}"#))]);
        let (outcome, asked) = upload_file(&file, To::GoogleDrive, &settings, &script);
        assert_eq!(outcome.error, "No sharing");
        assert_eq!((asked[0].header("X-Upload-Content-Type"), asked[0].header("X-Upload-Content-Length")), (Some("video/mp4"), Some("5242881")));
        assert_eq!((asked[1].method, asked[1].url.as_str(), asked[1].body.len()), ("PUT", "https://upload.example/7", 5_242_881));
        // The address is the key already, and it can be on another server.
        assert_eq!(asked[1].header("Authorization"), None);

        let (outcome, _) = upload_file(&file, To::GoogleDrive, &settings, &Script::answers([(200, "")]));
        assert_eq!(outcome.error, "Google Drive did not return an upload session URL.");
    }

    #[test]
    fn onedrive_makes_a_link() {
        let settings = Settings { onedrive_access_token: "t".into(), onedrive_folder: "/My Shots/a/".into(), ..Settings::default() };
        let (outcome, asked) = upload(To::OneDrive, &settings, [(201, r#"{"id":"7"}"#), (200, r#"{"link":{"webUrl":"https://1drv.ms/i"}}"#)]);
        assert_eq!(outcome.url, "https://1drv.ms/i");
        assert_eq!(asked[0].url, "https://graph.microsoft.com/v1.0/me/drive/root:/My%20Shots/a/shot%20%231.png:/content");
        assert_eq!(asked[1].url, "https://graph.microsoft.com/v1.0/me/drive/items/7/createLink");
        assert_eq!(upload(To::OneDrive, &settings, [(200, "[]")]).0.error, "OneDrive returned no item ID");
    }

    #[test]
    fn azure_keeps_its_key_secret() {
        let sas = |url: &str| Settings { azure_blob_sas_url: url.to_owned(), ..Settings::default() };
        for (base, folder) in [("https://a.blob.core.windows.net/shots", "/shots"), ("https://a.blob.core.windows.net", "")] {
            let (outcome, asked) = upload(To::AzureBlob, &sas(&format!("{base}?sv=1&sig=a%2Bb%3D")), [(201, "")]);
            assert_eq!(asked[0].url, format!("https://a.blob.core.windows.net{folder}/shot%20%231.png?sv=1&sig=a%2Bb%3D"));
            assert_eq!(outcome.url, format!("https://a.blob.core.windows.net{folder}/shot%20%231.png"));
            assert_eq!((asked[0].header("x-ms-blob-type"), asked[0].header("Content-Type")), (Some("BlockBlob"), Some("image/png")));
        }
        assert_eq!(upload(To::AzureBlob, &sas("http://a.example/x"), []).0.error, "Azure Blob SAS URL must be an HTTPS URL.");
    }

    #[test]
    fn github_is_told_which_file_is_replaced() {
        let settings = Settings { github_token: "t".into(), github_repo: "me/shots".into(), github_branch: "a/b".into(), ..Settings::default() };
        let (outcome, asked) = upload(To::GitHub, &settings, [(422, r#"{"message":"sha"}"#), (200, r#"{"sha":"abc"}"#), (200, "")]);
        assert_eq!(outcome.url, "https://raw.githubusercontent.com/me/shots/a/b/uploads/shot%20%231.png");
        let url = "https://api.github.com/repos/me/shots/contents/uploads/shot%20%231.png";
        assert_eq!((asked[1].method, asked[1].url.clone()), ("GET", format!("{url}?ref=a%2Fb")));
        let first = json!({"message": "Upload shot #1.png", "content": "cGljdHVyZQ==", "branch": "a/b"});
        assert_eq!((asked[0].url.as_str(), asked[0].json()), (url, first));
        assert_eq!(asked[2].json()["sha"], "abc");

        let (outcome, asked) = upload(To::GitHub, &settings, [(422, r#"{"message":"Bad"}"#), (404, "")]);
        assert_eq!((outcome.error.as_str(), asked.len()), ("Bad", 2));
    }

    #[test]
    fn immich_gets_dates() {
        let settings = Settings { immich_base_url: "https://i.example/".into(), immich_api_key: "k".into(), ..Settings::default() };
        let (outcome, asked) = upload(To::Immich, &settings, [(201, r#"{"id":"7"}"#)]);
        assert_eq!((outcome.url.as_str(), asked[0].url.as_str()), ("https://i.example/photos/7", "https://i.example/api/assets"));
        assert_eq!((asked[0].header("x-api-key"), asked[0].field("deviceId")), (Some("k"), Some("OddSnap")));
        assert!(asked[0].field("fileModifiedAt").unwrap().ends_with("+00:00"));
        assert!(asked[0].field("deviceAssetId").unwrap().contains("shot #1.png-7-6"));
    }
}
