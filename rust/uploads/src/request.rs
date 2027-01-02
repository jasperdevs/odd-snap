//! What is asked of a server and what it answers, as plain values. The connection behind it is a `Client`.

use crate::text::{http_error, size};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The connection. `client::Internet` is the real one, and tests have their own.
pub trait Client {
    /// Any answer is `Ok`, also one that refuses.
    fn send(&self, request: &Request, limits: &Limits) -> Result<Response, Failure>;
    fn ftp(&self, upload: &FtpUpload, limits: &Limits) -> Result<(), Failure>;
    fn sftp(&self, upload: &SftpUpload, limits: &Limits) -> Result<(), Failure>;
}

pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// Pieces that are sent one after another. A request without a body has none.
    pub body: Vec<Piece>,
    /// Ask with "Expect: 100-continue" when the body is over `ASK_FIRST`, so an expired token is refused before
    /// the file is sent and not after. Not every server can handle the question, so it is only for some.
    pub ask_first: bool,
}

pub const ASK_FIRST: u64 = 5 * 1024 * 1024;

#[derive(Clone)]
pub enum Piece {
    Text(String),
    File(PathBuf),
    /// The file in base64, for a server that wants it inside of JSON.
    FileBase64(PathBuf),
}

impl Request {
    pub(crate) fn new(method: &'static str, url: impl Into<String>) -> Self {
        Self { method, url: url.into(), headers: Vec::new(), body: Vec::new(), ask_first: false }
    }

    pub(crate) fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    pub(crate) fn bearer(self, token: &str) -> Self {
        self.header("Authorization", format!("Bearer {token}"))
    }

    pub(crate) fn json(mut self, json: &Value) -> Self {
        self.body = vec![Piece::Text(json.to_string())];
        self.header("Content-Type", "application/json; charset=utf-8")
    }

    pub(crate) fn file(mut self, path: &Path, kind: &str) -> Self {
        self.body = vec![Piece::File(path.to_owned())];
        self.header("Content-Type", kind)
    }

    pub(crate) fn form(mut self, form: Form) -> Self {
        let boundary = form.boundary;
        self.body = form.pieces;
        self.body.push(Piece::Text(format!("--{boundary}--\r\n")));
        self.header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
    }

    pub(crate) fn asking_first(mut self) -> Self {
        self.ask_first = true;
        self
    }

    /// The length and the bytes. The files are opened here, so one that can't be read is known before connecting.
    pub fn open_body(&self) -> io::Result<(u64, Box<dyn Read + Send>)> {
        let mut length = 0;
        let mut body: Box<dyn Read + Send> = Box::new(io::empty());
        for piece in &self.body {
            let piece: Box<dyn Read + Send> = match piece {
                Piece::Text(text) => {
                    length += text.len() as u64;
                    Box::new(io::Cursor::new(text.clone().into_bytes()))
                }
                Piece::File(path) => {
                    let file = Whole::open(path)?;
                    length += file.left;
                    Box::new(file)
                }
                Piece::FileBase64(path) => {
                    let file = Whole::open(path)?;
                    length += file.left.div_ceil(3) * 4;
                    Box::new(Base64 { file, ready: io::Cursor::default() })
                }
            };
            body = Box::new(body.chain(piece));
        }
        Ok((length, body))
    }
}

/// A file with the length that it had when it was opened, because that is what the server was told.
struct Whole {
    file: File,
    left: u64,
}

impl Whole {
    fn open(path: &Path) -> io::Result<Self> {
        let file = oddsnap_core::patient::open(path)?;
        let left = file.metadata()?.len();
        Ok(Self { file, left })
    }
}

impl Read for Whole {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let most = out.len().min(self.left.try_into().unwrap_or(usize::MAX));
        let read = self.file.read(&mut out[..most])?;
        if read == 0 && most > 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "The file got shorter."));
        }
        self.left -= read as u64;
        Ok(read)
    }
}

struct Base64 {
    file: Whole,
    ready: io::Cursor<Vec<u8>>,
}

impl Read for Base64 {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.ready.position() == self.ready.get_ref().len() as u64 {
            // Three bytes become four letters, so only the last piece may have another length.
            let mut bytes = Vec::new();
            self.file.by_ref().take(48 * 1024).read_to_end(&mut bytes)?;
            self.ready = io::Cursor::new(STANDARD.encode(bytes).into_bytes());
        }
        self.ready.read(out)
    }
}

/// The fields of a web form.
pub(crate) struct Form {
    boundary: String,
    pieces: Vec<Piece>,
}

impl Form {
    pub fn new() -> Self {
        Self { boundary: format!("oddsnap-{}", random()), pieces: Vec::new() }
    }

    fn part(mut self, name: &str, more: &str, content: Piece) -> Self {
        let name = quoted(name);
        self.pieces.push(Piece::Text(format!("--{}\r\nContent-Disposition: form-data; name=\"{name}\"{more}\r\n\r\n", self.boundary)));
        self.pieces.push(content);
        self.pieces.push(Piece::Text("\r\n".to_owned()));
        self
    }

    pub fn text(self, name: &str, value: &str) -> Self {
        self.part(name, "", Piece::Text(value.to_owned()))
    }

    pub fn json(self, name: &str, value: &Value) -> Self {
        self.part(name, "\r\nContent-Type: application/json; charset=utf-8", Piece::Text(value.to_string()))
    }

    pub fn file(self, name: &str, path: &Path, kind: &str) -> Self {
        let more = format!("; filename=\"{}\"\r\nContent-Type: {kind}", quoted(&file_name(path)));
        self.part(name, &more, Piece::File(path.to_owned()))
    }
}

/// The way of the browsers.
fn quoted(name: &str) -> String {
    name.replace('"', "%22").replace('\r', "%0D").replace('\n', "%0A")
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// 32 letters that nobody can guess. An address with them is as good as a password.
pub(crate) fn random() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    hex(&bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub struct Response {
    pub status: u16,
    /// The `Location` header.
    pub location: Option<String>,
    /// The `Content-Length` header.
    pub length: Option<u64>,
    /// Read only when it is needed. After a file arrived, a connection that breaks doesn't matter.
    pub body: Box<dyn Read + Send>,
}

const MOST_OF_AN_ANSWER: u64 = 1024 * 1024;
const MOST_OF_AN_ERROR: u64 = 64 * 1024;

impl Response {
    pub(crate) fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub(crate) fn answer(self) -> Result<Answer, Failure> {
        let most = if self.ok() { MOST_OF_AN_ANSWER } else { MOST_OF_AN_ERROR };
        self.answer_up_to(most)
    }

    pub(crate) fn answer_up_to(self, most: u64) -> Result<Answer, Failure> {
        if let Some(length) = self.length.filter(|length| *length > most) {
            return Err(Failure::Other(format!("Response is {}, above the {} limit.", size(length), size(most))));
        }
        let mut bytes = Vec::new();
        self.body.take(most + 1).read_to_end(&mut bytes).map_err(|error| match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Failure::TimedOut,
            _ => Failure::Unreachable,
        })?;
        if bytes.len() as u64 > most {
            return Err(Failure::Other(format!("Response exceeded the {} limit.", size(most))));
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        // What is no JSON is `Null`, where every field is missing.
        let json = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok(Answer { status: self.status, location: self.location, text, json })
    }
}

pub(crate) struct Answer {
    pub status: u16,
    pub location: Option<String>,
    pub text: String,
    pub json: Value,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn failed(&self, service: &str) -> Outcome {
        Outcome { is_rate_limit: self.status == 429, ..Outcome::error(http_error(service, self.status, &self.text, &self.json)) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub success: bool,
    pub url: String,
    pub delete_url: String,
    pub error: String,
    pub is_rate_limit: bool,
    /// The host that took it, when it isn't just the destination.
    pub provider_name: String,
    /// The host is down or busy. It didn't refuse this file or these settings.
    pub host_failed: bool,
}

impl Outcome {
    pub(crate) fn link(url: impl Into<String>) -> Self {
        Self { success: true, url: url.into(), ..Self::default() }
    }

    pub(crate) fn error(error: impl Into<String>) -> Self {
        Self { error: error.into(), ..Self::default() }
    }
}

/// Why there is no answer.
#[derive(Debug)]
pub enum Failure {
    /// Also when it was stopped.
    TimedOut,
    Unreachable,
    /// The file can't be read.
    File(io::Error),
    /// With a text to show.
    Other(String),
}

pub struct FtpUpload<'a> {
    pub file: &'a Path,
    pub host: String,
    pub port: u16,
    pub username: &'a str,
    pub password: &'a str,
    /// With the name of the file. Missing folders are made.
    pub remote_path: String,
}

pub struct SftpUpload<'a> {
    pub file: &'a Path,
    pub host: &'a str,
    pub port: u16,
    pub username: &'a str,
    pub password: &'a str,
    pub remote_path: String,
    /// SHA-256 of the key that the server must have, in small hex letters.
    pub fingerprint: String,
}

/// How long to wait. Nothing moving is noticed long before the time that a slow connection needs for the whole file.
pub struct Limits {
    /// For connecting, and between two pieces of the file. A connection that is only slow moves one every few seconds.
    pub gap: Duration,
    /// After the last piece. The host may be storing or checking the file, and behind a proxy or virus scanner that
    /// takes all of it at once the slow part only starts then.
    pub answer: Duration,
    /// Has the end of the whole upload.
    pub stop: Stop,
}

impl Limits {
    /// `others_to_try` is when another host gets the file if this one doesn't answer. Without one it waits longer:
    /// the file may well have arrived, and trying again would upload it twice.
    pub(crate) fn new(bytes: u64, others_to_try: bool, stop: Stop) -> Self {
        let (gap, answer) = if others_to_try { (25, 30) } else { (120, 300) };
        Self { gap: Duration::from_secs(gap), answer: Duration::from_secs(answer + bytes / 64_000), stop }
    }
}

/// Seconds for a whole upload. A long recording on a slow connection needs more than a screenshot.
pub(crate) fn upload_seconds(for_small_files: u64, bytes: u64) -> u64 {
    for_small_files + bytes / 64_000
}

type OnCancel = Box<dyn FnOnce() + Send>;

/// Ends an upload early: when someone cancels it from another thread, or at a time. Clones belong together.
#[derive(Clone, Default)]
pub struct Stop {
    canceled: Arc<AtomicBool>,
    on_cancel: Arc<Mutex<Option<OnCancel>>>,
    until: Option<Instant>,
}

impl Stop {
    /// The file stops at its next piece. An upload that only waits for the answer can take longer to notice.
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::SeqCst);
        let action = self.on_cancel.lock().unwrap().take();
        if let Some(action) = action {
            action();
        }
    }

    /// The same, but not later than this.
    pub fn until(&self, end: Instant) -> Self {
        Self { until: Some(self.until.map_or(end, |until| until.min(end))), ..self.clone() }
    }

    pub fn is_over(&self) -> bool {
        self.is_over_at(Instant::now())
    }

    pub(crate) fn is_over_at(&self, now: Instant) -> bool {
        self.canceled.load(Ordering::SeqCst) || self.until.is_some_and(|until| now >= until)
    }

    /// Until it is over.
    pub fn left(&self) -> Duration {
        self.until.map_or(Duration::MAX, |until| until.saturating_duration_since(Instant::now()))
    }

    /// For a client that waits: what makes it stop waiting. There is one at a time.
    pub fn when_canceled(&self, action: impl FnOnce() + Send + 'static) {
        *self.on_cancel.lock().unwrap() = Some(Box::new(action));
        if self.canceled.load(Ordering::SeqCst) {
            self.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{bytes_of, TempFile};

    #[test]
    fn a_form_has_its_fields_and_its_length() {
        let file = TempFile::new("a \"b\".png", b"\x89PNG\r\n");
        let request = Request::new("POST", "x").form(Form::new().text("time", "72h").file("files[]", file.path(), "image/png"));
        let kind = &request.headers[0].1;
        let boundary = kind.strip_prefix("multipart/form-data; boundary=").unwrap();
        let expected = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"time\"\r\n\r\n72h\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{}\"\r\nContent-Type: image/png\r\n\r\n",
            file.name().replace('"', "%22")
        );
        let expected = [expected.as_bytes(), b"\x89PNG\r\n", format!("\r\n--{boundary}--\r\n").as_bytes()].concat();
        assert_eq!(bytes_of(&request), expected);
    }

    #[test]
    fn base64_of_a_large_file_is_whole() {
        for length in [0, 1, 2, 3, 48 * 1024 - 1, 48 * 1024 + 1, 200_000] {
            let content: Vec<u8> = (0..length).map(|i| (i * 7 % 251) as u8).collect();
            let file = TempFile::new("a.png", &content);
            let mut request = Request::new("PUT", "x");
            request.body = vec![Piece::FileBase64(file.path().to_owned())];
            assert_eq!(STANDARD.decode(bytes_of(&request)).unwrap(), content);
        }
    }

    #[test]
    fn a_file_that_gets_shorter_is_an_error() {
        let file = TempFile::new("a.png", b"1234");
        let request = Request::new("PUT", "x").file(file.path(), "image/png");
        let (length, mut body) = request.open_body().unwrap();
        assert_eq!(length, 4);
        std::fs::write(file.path(), b"12").unwrap();
        assert!(body.read_to_end(&mut Vec::new()).is_err());
    }

    #[test]
    fn long_answers_are_refused() {
        let response = |status, length: Option<u64>, bytes: usize| Response {
            status,
            length,
            location: None,
            body: Box::new(io::Cursor::new(vec![b'a'; bytes])),
        };
        let error = |response: Response| match response.answer() {
            Err(Failure::Other(error)) => error,
            _ => panic!(),
        };
        assert_eq!(error(response(200, Some(3 << 19), 0)), "Response is 1.5 MB, above the 1 MB limit.");
        assert_eq!(error(response(200, None, (1 << 20) + 1)), "Response exceeded the 1 MB limit.");
        assert_eq!(error(response(500, None, (64 << 10) + 1)), "Response exceeded the 64 KB limit.");
        assert_eq!(response(200, None, 1 << 20).answer().unwrap().text.len(), 1 << 20);
    }

    #[test]
    fn a_host_gets_longer_to_answer_than_to_take_the_next_piece() {
        for (bytes, others, gap, answer) in
            [(500_000_000, false, 120, 8112), (1_000_000, false, 120, 315), (100_000_000, true, 25, 1592), (1_000_000, true, 25, 45)]
        {
            let limits = Limits::new(bytes, others, Stop::default());
            assert_eq!((limits.gap.as_secs(), limits.answer.as_secs()), (gap, answer));
        }
        assert_eq!((upload_seconds(120, 60_000), upload_seconds(120, 102_400_000)), (120, 1720));
    }

    #[test]
    fn stopping() {
        let stop = Stop::default();
        let now = Instant::now();
        let limited = stop.until(now + Duration::from_secs(9)).until(now + Duration::from_secs(99));
        assert!(limited.is_over_at(now + Duration::from_secs(9)) && !stop.is_over_at(now + Duration::from_secs(999)));
        let told = Arc::new(AtomicBool::new(false));
        let tell = told.clone();
        limited.when_canceled(move || tell.store(true, Ordering::SeqCst));
        assert!(!limited.is_over());
        stop.cancel();
        assert!(limited.is_over() && told.swap(false, Ordering::SeqCst));
        let tell = told.clone();
        limited.when_canceled(move || tell.store(true, Ordering::SeqCst));
        assert!(told.load(Ordering::SeqCst));
    }
}
