//! What the tests share. Nothing here goes on the internet or touches files of the user.

use crate::models::Places;
use oddsnap_core::image::Image;
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::{Client, Failure, FtpUpload, Limits, Request, Response, SftpUpload};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Any numbers, the same each time.
pub fn noise(width: i32, height: i32, see_through: bool) -> Image {
    let mut last = 1u32;
    let mut pixels = Vec::new();
    for _ in 0..width * height {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let next = last ^ last >> 15;
        pixels.push(if see_through { next } else { next | 0xFF00_0000 });
    }
    Image { pixels, width, height }
}

/// A model made by hand: its answer is the average of the three colors. As the real ones, it has more answers than one,
/// and is over a megabyte.
pub fn tiny_model(size: usize) -> Vec<u8> {
    fn number(field: u8, value: usize) -> Vec<u8> {
        [vec![field << 3], length(value)].concat()
    }
    fn bytes(field: u8, value: &[u8]) -> Vec<u8> {
        [&[field << 3 | 2], &length(value.len())[..], value].concat()
    }
    fn length(mut value: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while value > 127 {
            out.push(value as u8 | 128);
            value >>= 7;
        }
        out.push(value as u8);
        out
    }
    let node = |kind: &str, to: &str| {
        let axes = [bytes(1, b"axes"), number(8, 1), vec![0xA0, 1, 7]].concat();
        bytes(1, &[bytes(1, b"picture"), bytes(2, to.as_bytes()), bytes(4, kind.as_bytes()), bytes(5, &axes)].concat())
    };
    let value = |field: u8, name: &str, colors: usize| {
        let shape: Vec<u8> = [1, colors, size, size].iter().flat_map(|size| bytes(1, &number(1, *size))).collect();
        let kind = bytes(1, &[number(1, 1), bytes(2, &shape)].concat());
        bytes(field, &[bytes(1, name.as_bytes()), bytes(2, &kind)].concat())
    };
    let graph = [
        node("ReduceMean", "mask"), node("ReduceMax", "other"), bytes(2, b"tiny"),
        value(11, "picture", 3), value(12, "mask", 1), value(12, "other", 1),
    ];
    [number(1, 8), bytes(6, &vec![b' '; 1 << 20]), bytes(7, &graph.concat()), bytes(8, &number(2, 13))].concat()
}

/// A folder of its own, deleted at the end.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let name = format!("oddsnap-rust-stickers-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn places(&self) -> Places {
        Places { data: self.path("data"), home: self.path("home"), app: self.path("app") }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a server was asked: the lines at the start, and what came after them.
pub struct Asked {
    pub head: String,
    pub body: Vec<u8>,
}

/// A server on this computer that plays all the others. The address asks for "/host/path". It stays until the tests end.
pub struct Local {
    port: u16,
    pub asked: Arc<Mutex<Vec<Asked>>>,
}

impl Local {
    /// `answer` gets what comes after the method, and gives a status, more header lines and the body.
    pub fn new(answer: impl Fn(&str) -> (u16, String, Vec<u8>) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let all = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).unwrap() > 0 {}
                let length = head.to_lowercase().split("content-length: ").nth(1).map_or(0, |rest| rest.lines().next().unwrap().parse().unwrap());
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                let (status, more, answer) = answer(head.split(' ').nth(1).unwrap());
                all.lock().unwrap().push(Asked { head, body });
                let start = format!("HTTP/1.1 {status} x\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
                // Who asked may have stopped listening.
                let _ = stream.get_mut().write_all(&[start.as_bytes(), &answer].concat());
            }
        });
        Self { port, asked }
    }
}

impl Client for Local {
    fn send(&self, request: &Request, limits: &Limits) -> Result<Response, Failure> {
        let host = request.url.strip_prefix("https://").unwrap();
        let request = Request {
            method: request.method,
            url: format!("http://127.0.0.1:{}/{host}", self.port),
            headers: request.headers.clone(),
            body: request.body.clone(),
            ask_first: request.ask_first,
        };
        Internet.send(&request, limits)
    }

    fn ftp(&self, _: &FtpUpload, _: &Limits) -> Result<(), Failure> {
        unreachable!()
    }

    fn sftp(&self, _: &SftpUpload, _: &Limits) -> Result<(), Failure> {
        unreachable!()
    }
}
