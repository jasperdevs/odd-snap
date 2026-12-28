//! Servers of the user: FTP, SFTP, WebDAV, and any that takes a web form.

use crate::request::{Failure, Form, FtpUpload, Outcome, Request, SftpUpload};
use crate::text::{blank, escape, escape_path, or, start};
use crate::uploader::Job;
use base64::{engine::general_purpose::STANDARD, Engine};
use percent_encoding::percent_decode_str;
use url::Url;

type Result = std::result::Result<Outcome, Failure>;

const FILE: &str = "application/octet-stream";

/// Where others can see the file, if that is another address than where it was sent.
fn public(address: &str, name: &str, usual: String) -> Outcome {
    Outcome::link(if blank(address) { usual } else { format!("{}/{}", address.trim_end_matches('/'), escape(name)) })
}

pub fn ftp(job: &Job) -> Result {
    let s = job.settings;
    let url = s.ftp_url.trim();
    let url = if url.contains("://") { url.to_owned() } else { format!("ftp://{url}") };
    let parsed = Url::parse(&format!("{}/", url.trim_end_matches('/'))).ok();
    let Some(mut url) = parsed.filter(|url| matches!(url.scheme(), "ftp" | "ftps") && url.host_str().is_some_and(|host| !host.is_empty())) else {
        return Ok(Outcome::error("FTP URL must be a valid ftp:// or ftps:// address."));
    };
    // The link is for others, so no password in it.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    let folder = percent_decode_str(url.path()).decode_utf8_lossy().trim_end_matches('/').to_owned();
    let upload = FtpUpload {
        file: job.file,
        host: url.host_str().unwrap_or_default().trim_matches(['[', ']']).to_owned(),
        port: url.port().unwrap_or(21),
        username: &s.ftp_username,
        password: &s.ftp_password,
        remote_path: format!("{folder}/{}", job.name),
    };
    job.client().ftp(&upload, &job.limits)?;
    Ok(public(&s.ftp_public_url, &job.name, format!("{url}{}", escape(&job.name))))
}

pub fn sftp(job: &Job) -> Result {
    let s = job.settings;
    let Some(fingerprint) = fingerprint(&s.sftp_host_key_fingerprint) else {
        return Ok(Outcome::error("SFTP host key fingerprint not configured or invalid (expected 64 hex chars)."));
    };
    let remote_path = format!("{}/{}", or(&s.sftp_remote_path, "/").trim_end_matches('/'), job.name);
    let link = format!("sftp://{}{}{}", s.sftp_host, if remote_path.starts_with('/') { "" } else { "/" }, escape_path(&remote_path));
    let port = u16::try_from(s.sftp_port).ok().filter(|port| *port > 0).unwrap_or(22);
    let upload = SftpUpload { file: job.file, host: &s.sftp_host, port, username: &s.sftp_username, password: &s.sftp_password, remote_path, fingerprint };
    job.client().sftp(&upload, &job.limits)?;
    Ok(public(&s.sftp_public_url, &job.name, link))
}

/// SHA-256 in small hex letters, from one with colons or spaces in it.
pub fn fingerprint(text: &str) -> Option<String> {
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_lowercase();
    (hex.len() == 64).then_some(hex)
}

pub fn webdav(job: &Job) -> Result {
    let s = job.settings;
    let url = format!("{}/{}", s.webdav_url.trim_end_matches('/'), escape(&job.name));
    let who = STANDARD.encode(format!("{}:{}", s.webdav_username, s.webdav_password));
    let upload = Request::new("PUT", &url).header("Authorization", format!("Basic {who}")).file(job.file, FILE).asking_first();
    Ok(match job.refused(&upload)? {
        None => public(&s.webdav_public_url, &job.name, url),
        Some(answer) => answer.failed("WebDAV upload"),
    })
}

pub fn custom(job: &Job) -> Result {
    let s = job.settings;
    let mut request = Request::new("POST", &s.custom_upload_url).form(Form::new().file(or(&s.custom_file_form_name, "file"), job.file, FILE));
    for line in custom_header_lines(&s.custom_headers) {
        match check_custom_header(line) {
            Ok(header) => request.headers.extend(header),
            Err(error) => return Ok(Outcome::error(error)),
        }
    }
    let answer = job.ask(&request)?;
    if !answer.ok() {
        return Ok(answer.failed("Custom upload"));
    }

    let path: Vec<_> = s.custom_response_url_path.split('.').collect();
    let url = path.iter().try_fold(&answer.json, |json, name| json.get(name)).and_then(|url| url.as_str());
    let url = url.unwrap_or(answer.text.trim());
    Ok(if url.starts_with("http://") || url.starts_with("https://") {
        Outcome::link(url)
    } else if let Some(url) = first_url(&answer.text) {
        Outcome::link(url)
    } else {
        Outcome::error(format!("Upload returned: {}", start(&answer.text, 200)))
    })
}

/// In an answer of any shape.
fn first_url(text: &str) -> Option<&str> {
    let (at, _) = text.match_indices("http").find(|(at, _)| {
        let rest = &text[at + 4..];
        let rest = rest.strip_prefix('s').unwrap_or(rest).strip_prefix("://");
        rest.is_some_and(|rest| rest.starts_with(|letter: char| !letter.is_whitespace()))
    })?;
    Some(text[at..].split_whitespace().next()?.trim_end_matches(['"', '\'', '}', ']']))
}

/// The text box ends lines with both characters.
pub fn custom_header_lines(headers: &str) -> impl Iterator<Item = &str> {
    headers.split(['\r', '\n']).map(str::trim).filter(|line| !line.is_empty())
}

/// What the connection needs for itself.
const MANAGED: [&str; 11] = [
    "Connection",
    "Content-Length",
    "Content-Type",
    "Expect",
    "Host",
    "Keep-Alive",
    "Proxy-Connection",
    "TE",
    "Trailer",
    "Transfer-Encoding",
    "Upgrade",
];

/// These belong to the file and not to the request.
const OF_THE_CONTENT: [&str; 9] = [
    "Allow",
    "Content-Disposition",
    "Content-Encoding",
    "Content-Language",
    "Content-Location",
    "Content-MD5",
    "Content-Range",
    "Expires",
    "Last-Modified",
];

/// The name and value of a line like `X-Key: abc`, or what is wrong with it. An empty line has none.
pub fn check_custom_header(line: &str) -> std::result::Result<Option<(String, String)>, String> {
    if blank(line) {
        return Ok(None);
    }
    if line.chars().any(char::is_control) {
        return Err("Custom upload headers cannot contain control characters.".to_owned());
    }
    let Some((name, value)) = line.split_once(':').map(|(name, value)| (name.trim(), value.trim())).filter(|(name, _)| !name.is_empty()) else {
        return Err("Custom upload headers must use Name: Value format.".to_owned());
    };
    let is_in = |names: &[&str]| names.iter().any(|other| other.eq_ignore_ascii_case(name));
    if !name.chars().all(|letter| letter.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(letter)) {
        Err(format!("Custom upload header '{name}' has an invalid name."))
    } else if is_in(&MANAGED) {
        Err(format!("Custom upload header '{name}' is managed by OddSnap and cannot be overridden."))
    } else if is_in(&OF_THE_CONTENT) {
        Err(format!("Custom upload header '{name}' is not supported for this request."))
    } else {
        Ok(Some((name.to_owned(), value.to_owned())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::upload;
    use crate::{Destination as To, Settings};

    #[test]
    fn ftp_addresses() {
        let settings = |url: &str, public: &str| Settings {
            ftp_url: url.into(),
            ftp_username: "me".into(),
            ftp_password: "pw".into(),
            ftp_public_url: public.into(),
            ..Settings::default()
        };
        for (url, asked, link) in [
            ("example.com", "me:pw@example.com:21 /shot #1.png", "ftp://example.com/shot%20%231.png"),
            (" ftp://example.com:2121/my%20files/ ", "me:pw@example.com:2121 /my files/shot #1.png", "ftp://example.com:2121/my%20files/shot%20%231.png"),
            ("ftps://a:b@example.com/x", "me:pw@example.com:21 /x/shot #1.png", "ftps://example.com/x/shot%20%231.png"),
            ("ftp://[::1]", "me:pw@::1:21 /shot #1.png", "ftp://[::1]/shot%20%231.png"),
        ] {
            let (outcome, sent) = upload(To::Ftp, &settings(url, ""), [(200, "")]);
            assert_eq!((sent[0].url.as_str(), outcome.url.as_str()), (asked, link));
        }
        let (outcome, _) = upload(To::Ftp, &settings("example.com", "https://cdn.example/a/"), [(200, "")]);
        assert_eq!(outcome.url, "https://cdn.example/a/shot%20%231.png");
        for url in ["http://example.com", "ftp://", "a b"] {
            assert_eq!(upload(To::Ftp, &settings(url, ""), []).0.error, "FTP URL must be a valid ftp:// or ftps:// address.");
        }
    }

    #[test]
    fn sftp_addresses() {
        let settings = |path: &str, port| Settings {
            sftp_host: "example.com".into(),
            sftp_port: port,
            sftp_username: "me".into(),
            sftp_password: "pw".into(),
            sftp_remote_path: path.into(),
            sftp_host_key_fingerprint: ["AB"; 32].join(":"),
            ..Settings::default()
        };
        for (path, port, asked, link) in [
            ("/", 22, "me:pw@example.com:22 /shot #1.png", "sftp://example.com/shot%20%231.png"),
            ("/a b/", 0, "me:pw@example.com:22 /a b/shot #1.png", "sftp://example.com/a%20b/shot%20%231.png"),
            ("up", 2222, "me:pw@example.com:2222 up/shot #1.png", "sftp://example.com/up/shot%20%231.png"),
        ] {
            let (outcome, sent) = upload(To::Sftp, &settings(path, port), [(200, "")]);
            assert_eq!((sent[0].url.as_str(), outcome.url.as_str(), sent[0].body.as_str()), (asked, link, "ab".repeat(32).as_str()));
        }
    }

    #[test]
    fn webdav_puts_the_file() {
        let settings = Settings {
            webdav_url: "https://dav.example/files/".into(),
            webdav_username: "me".into(),
            webdav_password: "pässword".into(),
            ..Settings::default()
        };
        let (outcome, asked) = upload(To::WebDav, &settings, [(201, "")]);
        assert_eq!((asked[0].method, asked[0].body.as_str(), asked[0].ask_first), ("PUT", "picture", true));
        assert_eq!((outcome.url.as_str(), asked[0].url.as_str()), ("https://dav.example/files/shot%20%231.png", outcome.url.as_str()));
        assert_eq!(asked[0].header("Authorization"), Some("Basic bWU6cMOkc3N3b3Jk"));
        assert_eq!(upload(To::WebDav, &settings, [(401, "<html>")]).0.error, "WebDAV upload rejected the credentials");
    }

    #[test]
    fn custom_servers_answer_in_any_shape() {
        let custom = |path: &str, answer: &str| {
            let settings = Settings {
                custom_upload_url: "https://up.example".into(),
                custom_file_form_name: "f".into(),
                custom_response_url_path: path.into(),
                custom_headers: "X-Key: a:b\r\n\r\nUser-Agent: me\r\n".into(),
                ..Settings::default()
            };
            let (outcome, asked) = upload(To::CustomHttp, &settings, [(200, answer)]);
            assert_eq!((asked[0].header("X-Key"), asked[0].header("User-Agent"), asked[0].field("f")), (Some("a:b"), Some("me"), Some("picture")));
            if outcome.success {
                outcome.url
            } else {
                outcome.error
            }
        };
        assert_eq!(custom("data.link", r#"{"data":{"link":"https://a/1"}}"#), "https://a/1");
        assert_eq!(custom("url", " https://a/2\n"), "https://a/2");
        assert_eq!(custom("wrong", r#"{"x":["https://a/3"]}"#), "https://a/3");
        assert_eq!(custom("", "see http:// or http://a/4 now"), "http://a/4");
        assert_eq!(custom("url", "thanks"), "Upload returned: thanks");
    }

    #[test]
    fn custom_headers() {
        assert_eq!(custom_header_lines("A: 1\r\n\r\n B: 2\r\n").collect::<Vec<_>>(), ["A: 1", "B: 2"]);
        assert_eq!(check_custom_header(" "), Ok(None));
        assert_eq!(check_custom_header("A : b: c"), Ok(Some(("A".to_owned(), "b: c".to_owned()))));
        for (line, error) in [
            ("A: \u{1}", "Custom upload headers cannot contain control characters."),
            ("nothing", "Custom upload headers must use Name: Value format."),
            (": x", "Custom upload headers must use Name: Value format."),
            ("a b: x", "Custom upload header 'a b' has an invalid name."),
            ("host: x", "Custom upload header 'host' is managed by OddSnap and cannot be overridden."),
            ("Expires: 0", "Custom upload header 'Expires' is not supported for this request."),
        ] {
            assert_eq!(check_custom_header(line), Err(error.to_owned()));
        }
        let settings = Settings { custom_upload_url: "https://up.example".into(), custom_headers: "Host: x".into(), ..Settings::default() };
        assert!(upload(To::CustomHttp, &settings, []).0.error.contains("managed by OddSnap"));
    }
}
