//! What the tests of the services share. Nothing here goes on the internet.

use crate::request::{Client, Failure, FtpUpload, Limits, Outcome, Request, Response, SftpUpload, Stop};
use crate::{Destination, Settings, Uploader};
use std::collections::VecDeque;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub struct TempFile(PathBuf);

impl TempFile {
    /// Windows allows no quotes in names, so there they are gone.
    pub fn new(name: &str, content: &[u8]) -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let folder = format!("oddsnap-rust-uploads-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(if cfg!(windows) { name.replace('"', "") } else { name.to_owned() });
        std::fs::write(&path, content).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn name(&self) -> String {
        crate::request::file_name(&self.0)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

pub fn bytes_of(request: &Request) -> Vec<u8> {
    let (length, mut body) = request.open_body().unwrap();
    let mut bytes = Vec::new();
    body.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, length);
    bytes
}

/// What a server was asked.
#[derive(Clone)]
pub struct Asked {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub ask_first: bool,
}

impl Asked {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(other, _)| other == name).map(|(_, value)| value.as_str())
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }

    /// The value of a field of a form.
    pub fn field(&self, name: &str) -> Option<&str> {
        let rest = self.body.split_once(&format!("name=\"{name}\""))?.1;
        rest.split_once("\r\n\r\n")?.1.split_once("\r\n--").map(|(value, _)| value)
    }
}

type Reply = Result<Response, Failure>;

/// Answers in the order that was given, and remembers the questions.
#[derive(Clone, Default)]
pub struct Script {
    replies: Arc<Mutex<VecDeque<Reply>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

pub fn reply(status: u16, body: &str) -> Response {
    Response { status, location: None, length: None, body: Box::new(Cursor::new(body.to_owned().into_bytes())) }
}

impl Script {
    pub fn new(replies: impl IntoIterator<Item = Reply>) -> Self {
        Self { replies: Arc::new(Mutex::new(replies.into_iter().collect())), ..Self::default() }
    }

    pub fn answers<const N: usize>(answers: [(u16, &str); N]) -> Self {
        Self::new(answers.map(|(status, body)| Ok(reply(status, body))))
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    fn next(&self, asked: Asked) -> Reply {
        self.asked.lock().unwrap().push(asked);
        self.replies.lock().unwrap().pop_front().expect("no more requests")
    }
}

impl Client for Script {
    fn send(&self, request: &Request, _: &Limits) -> Reply {
        self.next(Asked {
            method: request.method,
            url: request.url.clone(),
            headers: request.headers.clone(),
            body: String::from_utf8_lossy(&bytes_of(request)).into_owned(),
            ask_first: request.ask_first,
        })
    }

    fn ftp(&self, upload: &FtpUpload, _: &Limits) -> Result<(), Failure> {
        let url = format!("{}:{}@{}:{} {}", upload.username, upload.password, upload.host, upload.port, upload.remote_path);
        self.next(Asked { method: "ftp", url, headers: Vec::new(), body: String::new(), ask_first: false }).map(|_| ())
    }

    fn sftp(&self, upload: &SftpUpload, _: &Limits) -> Result<(), Failure> {
        let url = format!("{}:{}@{}:{} {}", upload.username, upload.password, upload.host, upload.port, upload.remote_path);
        self.next(Asked { method: "sftp", url, headers: Vec::new(), body: upload.fingerprint.clone(), ask_first: false }).map(|_| ())
    }
}

/// Uploads "picture" as "shot #1.png".
pub fn upload<const N: usize>(to: Destination, settings: &Settings, answers: [(u16, &str); N]) -> (Outcome, Vec<Asked>) {
    upload_file(&TempFile::new("shot #1.png", b"picture"), to, settings, &Script::answers(answers))
}

pub fn upload_file(file: &TempFile, to: Destination, settings: &Settings, script: &Script) -> (Outcome, Vec<Asked>) {
    let outcome = Uploader::new(script.clone()).upload(file.path(), to, settings, &Stop::default());
    assert!(script.replies.lock().unwrap().is_empty(), "too few requests, {}", outcome.error);
    (outcome, script.asked())
}
