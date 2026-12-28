//! Hosts that make a link right away.

use crate::request::{Failure, Form, Outcome, Request};
use crate::text::{blank, escape, or, status_name, text_at};
use crate::uploader::Job;
use url::Url;

type Result = std::result::Result<Outcome, Failure>;

const FILE: &str = "application/octet-stream";

fn is_url(text: &str) -> bool {
    Url::parse(text).is_ok()
}

fn post(url: &str, form: Form) -> Request {
    Request::new("POST", url).form(form)
}

pub fn imgur(job: &Job) -> Result {
    let s = job.settings;
    let who = if blank(&s.imgur_access_token) {
        format!("Client-ID {}", or(&s.imgur_client_id, "546c25a59c58ad7"))
    } else {
        format!("Bearer {}", s.imgur_access_token)
    };
    let form = Form::new().file("image", job.file, FILE);
    let answer = job.ask(&post("https://api.imgur.com/3/image", form).header("Authorization", who))?;
    let data = |name: &str| text_at(&answer.json, &["data", name]).unwrap_or_default();
    Ok(if answer.json["success"] == true {
        Outcome { delete_url: format!("https://imgur.com/delete/{}", data("deletehash")), ..Outcome::link(data("link")) }
    } else {
        answer.failed("Imgur")
    })
}

pub fn imgbb(job: &Job) -> Result {
    let name = job.file.file_stem().unwrap_or_default().to_string_lossy();
    let form = Form::new().text("name", &name).file("image", job.file, FILE);
    let url = format!("https://api.imgbb.com/1/upload?key={}", escape(&job.settings.imgbb_api_key));
    let answer = job.ask(&post(&url, form))?;
    let data = |name: &str| text_at(&answer.json, &["data", name]).unwrap_or_default();
    Ok(if answer.json["success"] == true {
        Outcome { delete_url: data("delete_url").to_owned(), ..Outcome::link(data("url")) }
    } else {
        answer.failed("ImgBB")
    })
}

pub fn catbox(job: &Job) -> Result {
    let form = Form::new().text("reqtype", "fileupload").file("fileToUpload", job.file, FILE);
    let answer = job.ask(&post("https://catbox.moe/user/api.php", form))?;
    let url = answer.text.trim();
    Ok(if !answer.ok() {
        answer.failed("Catbox")
    } else if url.starts_with("https://") {
        Outcome::link(url)
    } else {
        Outcome::error(format!("Catbox error: {url}"))
    })
}

/// Catbox for three days.
pub fn litterbox(job: &Job) -> Result {
    let form = Form::new().text("reqtype", "fileupload").text("time", "72h").file("fileToUpload", job.file, FILE);
    let answer = job.ask(&post("https://litterbox.catbox.moe/resources/internals/api.php", form))?;
    let url = answer.text.trim();
    Ok(if !answer.ok() {
        Outcome::error(format!("Litterbox error ({}): {url}", status_name(answer.status)))
    } else if url.starts_with("https://") {
        Outcome::link(url)
    } else {
        Outcome::error(format!("Litterbox error: {url}"))
    })
}

pub fn gyazo(job: &Job) -> Result {
    let form = Form::new().text("access_token", &job.settings.gyazo_access_token).file("imagedata", job.file, FILE);
    let answer = job.ask(&post("https://upload.gyazo.com/api/upload", form))?;
    Ok(text_at(&answer.json, &["permalink_url"]).map_or_else(|| answer.failed("Gyazo"), Outcome::link))
}

pub fn file_io(job: &Job) -> Result {
    let answer = job.ask(&post("https://file.io", Form::new().file("file", job.file, FILE)))?;
    if !answer.ok() || answer.json["success"] != true {
        return Ok(answer.failed("file.io"));
    }
    Ok(match text_at(&answer.json, &["link"]).filter(|url| is_url(url)) {
        Some(url) => Outcome { provider_name: "file.io".to_owned(), ..Outcome::link(url) },
        None => Outcome::error("file.io did not return a usable link."),
    })
}

pub fn uguu(job: &Job) -> Result {
    let answer = job.ask(&post("https://uguu.se/upload?output=text", Form::new().file("files[]", job.file, FILE)))?;
    let url = answer.text.trim();
    Ok(if url.starts_with("https://") || url.starts_with("http://") {
        Outcome::link(url)
    } else {
        Outcome::error(format!("Uguu error: {url}"))
    })
}

pub fn gofile(job: &Job) -> Result {
    let answer = job.ask(&post("https://upload.gofile.io/uploadfile", Form::new().file("file", job.file, FILE)))?;
    let fine = answer.ok() && text_at(&answer.json, &["status"]).is_some_and(|status| status.eq_ignore_ascii_case("ok"));
    let url = ["downloadPage", "directLink", "link"].iter().find_map(|name| text_at(&answer.json, &["data", name]));
    Ok(match url.filter(|url| fine && is_url(url)) {
        Some(url) => Outcome { provider_name: "Gofile".to_owned(), ..Outcome::link(url) },
        None => answer.failed("Gofile"),
    })
}

pub fn imgpile(job: &Job) -> Result {
    let form = Form::new().file("file", job.file, FILE);
    let answer = job.ask(&post("https://cdn.imgpile.com/api/v1/media", form).bearer(&job.settings.imgpile_api_token))?;
    Ok(match text_at(&answer.json, &["media", "urls", "original"]).filter(|_| answer.ok()) {
        Some(url) => Outcome { provider_name: "imgpile".to_owned(), ..Outcome::link(url) },
        None => answer.failed("imgpile"),
    })
}

pub fn tmpfiles(job: &Job) -> Result {
    let answer = job.ask(&post("https://tmpfiles.org/api/v1/upload", Form::new().file("file", job.file, FILE)))?;
    let url = text_at(&answer.json, &["data", "url"]).filter(|_| answer.ok()).and_then(tmpfiles_download);
    Ok(url.map_or_else(|| answer.failed("tmpfiles.org"), Outcome::link))
}

/// It gives the address of a page. The image itself is under "dl".
fn tmpfiles_download(page: &str) -> Option<String> {
    let page = Url::parse(page).ok()?;
    let path = page.path().trim_start_matches('/');
    let is_download = path.get(..3).is_some_and(|start| start.eq_ignore_ascii_case("dl/"));
    Some(format!("https://tmpfiles.org/{}{path}", if is_download { "" } else { "dl/" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::upload;
    use crate::{Destination as To, Settings};

    #[test]
    fn tmpfiles_links_go_to_the_image() {
        for (page, expected) in [
            ("https://tmpfiles.org/123/shot.png", Some("https://tmpfiles.org/dl/123/shot.png")),
            ("https://tmpfiles.org/dl/123/shot.png", Some("https://tmpfiles.org/dl/123/shot.png")),
            ("http://tmpfiles.org/456/x.gif", Some("https://tmpfiles.org/dl/456/x.gif")),
            ("not a url", None),
            ("", None),
        ] {
            assert_eq!(tmpfiles_download(page).as_deref(), expected);
        }
    }

    #[test]
    fn every_host_gets_the_file_and_gives_its_link() {
        let settings = Settings {
            imgur_client_id: "id".into(),
            imgbb_api_key: "a&b".into(),
            gyazo_access_token: "gyazo".into(),
            imgpile_api_token: "pile".into(),
            ..Settings::default()
        };
        let link = "https://x.example/a.png";
        for (to, url, field, answer) in [
            (To::Imgur, "https://api.imgur.com/3/image", "image", r#"{"success":true,"data":{"link":"LINK","deletehash":"h"}}"#),
            (To::ImgBb, "https://api.imgbb.com/1/upload?key=a%26b", "image", r#"{"success":true,"data":{"url":"LINK","delete_url":"https://del"}}"#),
            (To::Catbox, "https://catbox.moe/user/api.php", "fileToUpload", "LINK\n"),
            (To::Litterbox, "https://litterbox.catbox.moe/resources/internals/api.php", "fileToUpload", "LINK"),
            (To::Gyazo, "https://upload.gyazo.com/api/upload", "imagedata", r#"{"permalink_url":"LINK"}"#),
            (To::FileIo, "https://file.io", "file", r#"{"success":true,"link":"LINK"}"#),
            (To::Uguu, "https://uguu.se/upload?output=text", "files[]", "LINK"),
            (To::Gofile, "https://upload.gofile.io/uploadfile", "file", r#"{"status":"ok","data":{"downloadPage":"LINK"}}"#),
            (To::ImgPile, "https://cdn.imgpile.com/api/v1/media", "file", r#"{"media":{"urls":{"original":"LINK"}}}"#),
        ] {
            let (outcome, asked) = upload(to, &settings, [(200, &answer.replace("LINK", link))]);
            assert_eq!((outcome.success, outcome.url.as_str()), (true, link), "{to:?} {}", outcome.error);
            assert_eq!((asked[0].method, asked[0].url.as_str(), asked[0].field(field)), ("POST", url, Some("picture")));
            assert!(asked[0].body.contains("filename=\"shot #1.png\""));
            match to {
                To::Imgur => {
                    assert_eq!(asked[0].header("Authorization"), Some("Client-ID id"));
                    assert_eq!(outcome.delete_url, "https://imgur.com/delete/h");
                }
                To::ImgBb => assert_eq!((asked[0].field("name"), outcome.delete_url.as_str()), (Some("shot #1"), "https://del")),
                To::Litterbox => assert_eq!((asked[0].field("reqtype"), asked[0].field("time")), (Some("fileupload"), Some("72h"))),
                To::Gyazo => assert_eq!(asked[0].field("access_token"), Some("gyazo")),
                To::ImgPile => assert_eq!(asked[0].header("Authorization"), Some("Bearer pile")),
                _ => {}
            }
        }
    }

    #[test]
    fn refusals_are_shown() {
        let error = |to, status, body: &str| {
            let settings = Settings { imgur_client_id: "id".into(), imgur_access_token: "token".into(), ..Settings::default() };
            upload(to, &settings, [(status, body)]).0.error
        };
        assert_eq!(error(To::Imgur, 200, r#"{"success":false,"data":{"error":"Bad file"}}"#), "Bad file");
        assert_eq!(error(To::Catbox, 200, "No file"), "Catbox error: No file");
        assert_eq!(error(To::Litterbox, 429, "slow"), "Litterbox error (TooManyRequests): slow");
        assert_eq!(error(To::FileIo, 200, r#"{"success":true,"link":"nothing"}"#), "file.io did not return a usable link.");
        assert_eq!(error(To::FileIo, 200, "<html>"), "file.io returned an HTML error page (200)");
        assert_eq!(error(To::Uguu, 500, " down "), "Uguu error: down");
        assert_eq!(error(To::Gofile, 200, r#"{"status":"error-auth","data":{"link":"https://a"},"message":"No"}"#), "No");
        assert_eq!(error(To::TmpFiles, 429, ""), "tmpfiles.org rate limit reached");
    }
}
