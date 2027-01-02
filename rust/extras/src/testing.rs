//! What the tests share. Nothing here goes on the internet, installs anything or touches files of the user.

use crate::{lock, Computer, Event, Extras, Heard, Kind, Parts, Programs, Progress, Ran, Result, Talk, Talks};
use oddsnap_uploads::client::Internet;
use oddsnap_uploads::{Client, Failure, FtpUpload, Limits, Request, Response, SftpUpload, Stop};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A folder of its own, deleted at the end.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let name = format!("oddsnap-rust-extras-{}-{}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn write(&self, name: &str, content: &[u8]) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // The programs of other tests can hold a file that Whisper had open when they started, until they end.
        for _ in 0..200 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

pub fn wait_for(what: &str, mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(start.elapsed() < Duration::from_secs(60), "waited too long for: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

type Answer = Box<dyn Fn(&str, &Stop) -> Ran + Send + Sync>;

/// Made-up programs. `answer` gets the name of the program and its arguments, with spaces between them.
pub struct MadeUp {
    answer: Answer,
    pub asked: Mutex<Vec<String>>,
    /// The translators cannot find their packages.
    pub lacks_packages: std::sync::atomic::AtomicBool,
}

pub fn said(output: &str) -> Ran {
    Ran { output: output.to_owned(), ..Ran::default() }
}

pub fn broke(code: i32, errors: &str) -> Ran {
    Ran { code, output: String::new(), errors: errors.to_owned() }
}

impl MadeUp {
    pub fn new(answer: impl Fn(&str, &Stop) -> Ran + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self { answer: Box::new(answer), asked: Mutex::default(), lacks_packages: Default::default() })
    }

    pub fn was_asked(&self, part: &str) -> usize {
        lock(&self.asked).iter().filter(|line| line.contains(part)).count()
    }
}

impl Programs for MadeUp {
    fn run(&self, program: &Path, arguments: &[&str], _: &[(&str, &str)], stop: &Stop) -> Result<Ran> {
        let name = program.file_name().unwrap().to_string_lossy();
        let line = format!("{} {}", name.trim_end_matches(".exe"), arguments.join(" "));
        lock(&self.asked).push(line.clone());
        let ran = (self.answer)(&line, stop);
        if stop.is_over() { Err(crate::Error::Stopped) } else { Ok(ran) }
    }
}

/// Answers with what it was asked.
struct Echo(Mutex<Option<String>>, bool);

impl Talks for MadeUp {
    fn open(&self, program: &Path, _: &[&str], _: &[(&str, &str)]) -> std::io::Result<Box<dyn Talk>> {
        lock(&self.asked).push(format!("open {}", program.display()));
        Ok(Box::new(Echo(Mutex::default(), self.lacks_packages.load(std::sync::atomic::Ordering::Relaxed))))
    }
}

impl Talk for Echo {
    fn say(&self, line: &str) {
        *lock(&self.0) = (!self.1).then(|| line.to_owned());
    }

    fn hear(&self, _: Duration) -> Heard {
        lock(&self.0).take().map_or(Heard::Ended, |line| Heard::Line(serde_json::json!({ "text": line }).to_string()))
    }

    fn has_ended(&self) -> bool {
        false
    }

    fn forget_errors(&self) {}

    fn stop(&self) {}

    fn last_words(&self) -> Ran {
        if self.1 { broke(1, "ModuleNotFoundError: No module named 'ctranslate2'") } else { broke(-1, "") }
    }
}

pub struct MadeUpComputer {
    pub kind: Kind,
    /// The programs that it has. `Set` looks for FFmpeg by itself.
    pub has: Mutex<Vec<PathBuf>>,
    pub is_in_use: std::sync::atomic::AtomicBool,
    pub has_store_update: bool,
}

impl Default for MadeUpComputer {
    fn default() -> Self {
        Self { kind: Kind::Windows, has: Mutex::default(), is_in_use: Default::default(), has_store_update: false }
    }
}

impl Computer for MadeUpComputer {
    fn kind(&self) -> Kind {
        self.kind
    }

    fn find(&self, name: &str) -> Option<PathBuf> {
        lock(&self.has).iter().find(|path| path.file_name().is_some_and(|own| own == name)).cloned()
    }

    fn runs_from(&self, _: &Path, _: &[&str]) -> bool {
        self.is_in_use.load(Ordering::Relaxed)
    }

    /// Half of 2 MB.
    fn filled(&self, _: &Path) -> Option<u64> {
        Some(1_000_000)
    }

    fn has_store_update(&self, _: &str, _: &Stop) -> Result<bool> {
        Ok(self.has_store_update)
    }

    fn update_from_store(&self, _: &str, report: &mut dyn FnMut(Progress), _: &Stop) -> Result<()> {
        report(Progress { downloaded: Some(0.4), is_replacing: false });
        Ok(())
    }
}

/// All of it in a folder of its own.
pub struct Set {
    pub extras: Extras,
    pub events: Arc<Mutex<Vec<Event>>>,
    pub folder: Folder,
    pub programs: Arc<MadeUp>,
}

impl Set {
    pub fn new(folder: Folder, programs: Arc<MadeUp>, computer: MadeUpComputer, client: impl Client + Send + Sync + 'static) -> Self {
        let events: Arc<Mutex<Vec<Event>>> = Arc::default();
        let (all, ffmpeg) = (events.clone(), [folder.path("data/ffmpeg"), folder.path("ffmpeg.exe")]);
        // The app looks at everything as soon as it is told, on the same thread.
        let looks = Arc::new(OnceLock::<Extras>::new());
        let look = looks.clone();
        let extras = Extras::new(Parts {
            data: folder.path("data"),
            temporary: folder.path("temp"),
            find_ffmpeg: Arc::new(move || ffmpeg.iter().find(|path| path.is_file()).cloned()),
            programs: programs.clone(),
            computer: Arc::new(computer),
            client: Arc::new(client),
            translate: Arc::new(oddsnap_uploads::english),
            tell: Arc::new(move |event| {
                lock(&all).push(event);
                let Some(extras) = look.get() else { return };
                for name in ["ffmpeg-install", "speech-model", "ffmpeg", "python", "local-translation", "argos"] {
                    extras.live(name);
                    extras.button(name);
                }
                extras.has_ffmpeg();
            }),
        });
        let _ = looks.set(extras.clone());
        Self { extras, events, folder, programs }
    }

    /// The title, text and button of each message so far.
    pub fn messages(&self) -> Vec<(String, String)> {
        let read = |event: &Event| if let Event::Message(message) = event { Some((message.title.clone(), message.text.clone())) } else { None };
        lock(&self.events).iter().filter_map(read).collect()
    }

    /// What the settings show: the text, the button and whether it is on.
    pub fn row(&self, live: &str, action: &str) -> (Option<String>, usize, bool) {
        let button = self.extras.button(action).unwrap();
        (self.extras.live(live), button.label, button.enabled)
    }

    pub fn wait_for_row(&self, live: &str, action: &str, expected: (&str, usize, bool)) {
        let expected = (Some(expected.0.to_owned()).filter(|text| !text.is_empty()), expected.1, expected.2);
        let start = Instant::now();
        while self.row(live, action) != expected {
            assert!(start.elapsed() < Duration::from_secs(20), "{:?} is not {expected:?}", self.row(live, action));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for Set {
    fn drop(&mut self) {
        self.extras.close(Duration::from_secs(5));
    }
}

/// No connection at all.
pub struct Offline;

impl Client for Offline {
    fn send(&self, _: &Request, _: &Limits) -> std::result::Result<Response, Failure> {
        Err(Failure::Unreachable)
    }

    fn ftp(&self, _: &FtpUpload, _: &Limits) -> std::result::Result<(), Failure> {
        unreachable!()
    }

    fn sftp(&self, _: &SftpUpload, _: &Limits) -> std::result::Result<(), Failure> {
        unreachable!()
    }
}

/// A server on this computer that plays all the others. The address asks for "/host/path". It stays until the tests end.
#[derive(Clone)]
pub struct Server {
    port: u16,
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// `answer` gets what comes after the method, and gives a status, how long the body is said to be, and the body.
    pub fn new(answer: impl Fn(&str) -> (u16, usize, Vec<u8>) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let all = asked.clone();
        std::thread::spawn(move || {
            // Kept open, so an answer that is shorter than it said goes on.
            let mut open = Vec::new();
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).unwrap() > 0 {}
                let length = head.to_lowercase().split("content-length: ").nth(1).map_or(0, |rest| rest.lines().next().unwrap().parse().unwrap());
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                let (status, length, answer) = answer(head.split(' ').nth(1).unwrap());
                lock(&all).push(head + &String::from_utf8(body).unwrap());
                let start = format!("HTTP/1.1 {status} x\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
                let _ = stream.get_mut().write_all(&[start.as_bytes(), &answer].concat());
                if answer.len() < length {
                    open.push(stream);
                }
            }
        });
        Self { port, asked }
    }
}

impl Client for Server {
    fn send(&self, request: &Request, limits: &Limits) -> std::result::Result<Response, Failure> {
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

    fn ftp(&self, _: &FtpUpload, _: &Limits) -> std::result::Result<(), Failure> {
        unreachable!()
    }

    fn sftp(&self, _: &SftpUpload, _: &Limits) -> std::result::Result<(), Failure> {
        unreachable!()
    }
}

/// A speech model made by hand, as small as it can be and with any numbers in it. It hears nonsense.
pub fn tiny_whisper() -> Vec<u8> {
    const WORDS: i32 = 51_865;
    const SIDE: i32 = 8;
    let mut out = Vec::new();
    let mut last = 1u32;
    let mut any = move || {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        last ^ last >> 15
    };
    let number = |out: &mut Vec<u8>, value: i32| out.extend(value.to_le_bytes());
    // Words, times and parts of the sound, parts of text, layers, bands, and that numbers have 16 bits.
    for value in [0x6767_6D6C, WORDS, 1500, SIDE, 1, 4, 448, SIDE, 1, 1, 80, 1, 80, 201] {
        number(&mut out, value);
    }
    (0..80 * 201).for_each(|_| out.extend((any() as f32 / u32::MAX as f32 / 100.0).to_le_bytes()));
    number(&mut out, 50_257);
    for word in 0..50_257 {
        // Whisper needs one that is only a space.
        let word = if word == 220 { " ".to_owned() } else { format!(" w{word}") };
        number(&mut out, word.len() as i32);
        out.extend(word.as_bytes());
    }
    let mut part = |name: &str, sides: &[i32], is_small: bool| {
        for value in [sides.len() as i32, name.len() as i32, i32::from(is_small)].iter().chain(sides) {
            number(&mut out, *value);
        }
        out.extend(name.as_bytes());
        for _ in 0..sides.iter().product::<i32>() {
            if is_small {
                // From 0.25 to 0.5, with any sign.
                out.extend(((any() & 0x83FF | 0x3400) as u16).to_le_bytes());
            } else {
                out.extend((any() as f32 / u32::MAX as f32).to_le_bytes());
            }
        }
    };
    part("encoder.positional_embedding", &[SIDE, 1500], false);
    part("encoder.conv1.weight", &[3, 80, SIDE], true);
    part("encoder.conv1.bias", &[1, SIDE], false);
    part("encoder.conv2.weight", &[3, SIDE, SIDE], true);
    part("encoder.conv2.bias", &[1, SIDE], false);
    for name in ["encoder.ln_post", "decoder.ln"] {
        part(&format!("{name}.weight"), &[SIDE], false);
        part(&format!("{name}.bias"), &[SIDE], false);
    }
    part("decoder.positional_embedding", &[SIDE, 448], false);
    part("decoder.token_embedding.weight", &[SIDE, WORDS], true);
    let blocks = (0..4).map(|i| (format!("encoder.blocks.{i}"), &["attn"][..])).chain([("decoder.blocks.0".to_owned(), &["attn", "cross_attn"][..])]);
    for (block, looks) in blocks {
        let mut both = |name: String, sides: &[i32], bias: i32| {
            part(&format!("{name}.weight"), sides, sides.len() == 2);
            if bias > 0 {
                part(&format!("{name}.bias"), &[bias], false);
            }
        };
        both(format!("{block}.mlp_ln"), &[SIDE], SIDE);
        both(format!("{block}.mlp.0"), &[SIDE, 4 * SIDE], 4 * SIDE);
        both(format!("{block}.mlp.2"), &[4 * SIDE, SIDE], SIDE);
        for look in looks {
            both(format!("{block}.{look}_ln"), &[SIDE], SIDE);
            for (name, bias) in [("query", SIDE), ("key", 0), ("value", SIDE), ("out", SIDE)] {
                both(format!("{block}.{look}.{name}"), &[SIDE, SIDE], bias);
            }
        }
    }
    out
}
