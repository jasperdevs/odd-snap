//! Finding FFmpeg and running it.

use crate::{Error, Result};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

const PROGRAM: &str = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
/// FFmpeg that does nothing at all for this long is stuck.
const IDLE: Duration = Duration::from_secs(30);

pub struct Finder {
    /// The folder of the program and the one with its data. An FFmpeg in there comes first.
    own: Vec<PathBuf>,
    known: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    found: Option<PathBuf>,
    /// What those can do that were asked. They are not asked again each time, unless they are changed.
    asked: Vec<(Asked, Can)>,
}

/// What an FFmpeg is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Can {
    /// The one of Fedora cannot make an MP4.
    Little,
    /// The usual one of Homebrew has nothing that draws captions.
    Record,
    All,
}

impl Can {
    fn of(ffmpeg: &Path) -> Self {
        match (has_encoder(ffmpeg, "libx264"), draws_captions(ffmpeg)) {
            (false, _) => Self::Little,
            (true, false) => Self::Record,
            (true, true) => Self::All,
        }
    }
}

/// A program, and when it was changed last.
type Asked = (PathBuf, Option<SystemTime>);

impl Finder {
    pub fn new(own: Vec<PathBuf>) -> Self {
        Self { own, known: Mutex::default() }
    }

    pub fn find(&self) -> Option<PathBuf> {
        // One that OddSnap got itself can come later, and has everything.
        if let Some(own) = self.own.iter().map(|folder| folder.join(PROGRAM)).find(|path| path.is_file()) {
            return Some(own);
        }
        let mut known = self.known.lock().unwrap();
        // An update can move it: the folder is often named after the version.
        if known.found.as_ref().is_none_or(|path| !path.is_file()) {
            known.found = if cfg!(windows) { search_windows() } else { best(search_path(&MORE_FOLDERS), &mut known.asked, Can::of) };
        }
        known.found.clone()
    }
}

/// Programs that are started from the desktop do not always get these.
const MORE_FOLDERS: [&str; 6] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"];

/// All of them, in their order.
fn search_path(more: &[&str]) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders = std::env::split_paths(&path).filter(|folder| !folder.as_os_str().is_empty()).chain(more.iter().map(PathBuf::from));
    folders.map(|folder| folder.join(PROGRAM)).filter(|path| path.is_file()).collect()
}

/// The first that can do everything, or else the first that can at least record.
fn best(all: Vec<PathBuf>, known: &mut Vec<(Asked, Can)>, ask: impl Fn(&Path) -> Can) -> Option<PathBuf> {
    let mut records = None;
    for path in all {
        let asked = (path.clone(), path.metadata().and_then(|file| file.modified()).ok());
        let can = known.iter().find(|(other, _)| *other == asked).map(|(_, can)| *can).unwrap_or_else(|| {
            let can = ask(&path);
            known.retain(|((other, _), _)| *other != path);
            known.push((asked, can));
            can
        });
        match can {
            Can::All => return Some(path),
            Can::Record => records = records.or(Some(path)),
            Can::Little => {}
        }
    }
    records
}

pub fn has_encoder(ffmpeg: &Path, name: &str) -> bool {
    lists(ffmpeg, "-encoders", name)
}

/// Whether captions can become part of the picture. That needs libass.
pub fn draws_captions(ffmpeg: &Path) -> bool {
    lists(ffmpeg, "-filters", " ass ")
}

fn lists(ffmpeg: &Path, what: &str, name: &str) -> bool {
    let list = command(ffmpeg).args(["-hide_banner", what]).stderr(Stdio::null()).output();
    list.is_ok_and(|list| String::from_utf8_lossy(&list.stdout).contains(name))
}

fn search_windows() -> Option<PathBuf> {
    let is_there = |path: &PathBuf| path.is_file();
    if let Some(found) = search_path(&[]).into_iter().next() {
        return Some(found);
    }
    let folder = |name| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(local) = folder("LOCALAPPDATA") {
        let others = [r"Microsoft\WinGet\Links\ffmpeg.exe", r"Programs\FFmpeg\bin\ffmpeg.exe", r"scoop\shims\ffmpeg.exe"];
        let found = search_below(&local.join(r"Microsoft\WinGet\Packages"));
        if let Some(found) = found.or_else(|| others.map(|other| local.join(other)).into_iter().find(is_there)) {
            return Some(found);
        }
    }
    let others = [("ProgramFiles", r"ffmpeg\bin\ffmpeg.exe"), ("ChocolateyInstall", r"bin\ffmpeg.exe")];
    others.into_iter().filter_map(|(name, path)| Some(folder(name)?.join(path))).find(is_there)
}

fn search_below(folder: &Path) -> Option<PathBuf> {
    let mut below = Vec::new();
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        // A link is not followed, so this cannot go round in circles.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => below.push(entry.path()),
            Ok(_) if entry.file_name().eq_ignore_ascii_case(PROGRAM) => return Some(entry.path()),
            _ => {}
        }
    }
    below.iter().find_map(|folder| search_below(folder))
}

/// From what `ffmpeg -version` says.
pub fn version(output: &str) -> Option<&str> {
    let word = output.strip_prefix("ffmpeg version ")?.split_whitespace().next()?;
    let number = word.strip_prefix('n').unwrap_or(word);
    let end = number.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(number.len());
    let number = number[..end].trim_end_matches('.');
    Some(if number.contains('.') && number.starts_with(|c: char| c.is_ascii_digit()) { number } else { word })
}

pub fn read_version(ffmpeg: &Path) -> Option<String> {
    let output = command(ffmpeg).args(["-hide_banner", "-version"]).stderr(Stdio::null()).output().ok()?;
    version(&String::from_utf8_lossy(&output.stdout)).map(str::to_owned)
}

/// Arguments one by one, so nothing in a path needs quotes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args(pub Vec<OsString>);

impl Args {
    /// Several, with spaces between them.
    pub fn new(text: &str) -> Self {
        Self::default().words(text)
    }

    pub fn words(mut self, text: &str) -> Self {
        self.0.extend(text.split_whitespace().map(OsString::from));
        self
    }

    /// Exactly one, which can have spaces in it.
    pub fn one(mut self, argument: impl AsRef<OsStr>) -> Self {
        self.0.push(argument.as_ref().to_owned());
        self
    }

    pub fn and(mut self, more: Args) -> Self {
        self.0.extend(more.0);
        self
    }

    /// For the log and tests.
    pub fn text(&self) -> String {
        self.0.join(OsStr::new(" ")).to_string_lossy().into_owned()
    }
}

/// As short as possible, with at most this many digits after the point.
pub(crate) fn number(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Shows no window, and does not wait for keys.
pub(crate) fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    command.stdin(Stdio::null());
    command
}

/// The end of what a program says, read as it comes so the program never has to wait.
#[derive(Default)]
pub(crate) struct Said {
    text: Arc<Mutex<String>>,
    reader: Option<JoinHandle<()>>,
}

impl Said {
    const MOST: usize = 32_768;

    pub fn listen(from: impl Read + Send + 'static) -> Self {
        let text = Arc::new(Mutex::new(String::new()));
        let to = text.clone();
        let reader = std::thread::spawn(move || {
            let mut lines = BufReader::new(from);
            let mut line = Vec::new();
            while matches!(lines.read_until(b'\n', &mut line), Ok(1..)) {
                let said = String::from_utf8_lossy(&line);
                let mut text = to.lock().unwrap();
                if !said.trim().is_empty() {
                    text.push_str(said.trim_end());
                    text.push('\n');
                }
                if text.len() > Self::MOST {
                    let cut = (text.len() - Self::MOST..).find(|at| text.is_char_boundary(*at)).unwrap_or(0);
                    text.drain(..cut);
                }
                line.clear();
            }
        });
        Self { text, reader: Some(reader) }
    }

    /// Only after the program has ended.
    pub fn finish(&mut self) -> String {
        // Something it started may still hold the pipe.
        let start = Instant::now();
        while self.reader.as_ref().is_some_and(|reader| !reader.is_finished()) && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.now()
    }

    pub fn now(&self) -> String {
        self.text.lock().unwrap().trim_end().to_owned()
    }
}

/// A program that does not outlive this.
pub(crate) struct Running(pub Child, #[cfg(windows)] Option<crate::windows::Family>);

impl Running {
    /// Some FFmpegs, like those of Scoop and Chocolatey, only start another one. That one belongs to it.
    pub fn new(child: Child) -> Self {
        #[cfg(windows)]
        let family = crate::windows::Family::of(&child);
        Self(child, #[cfg(windows)] family)
    }

    /// For an installer: what it leaves running has to stay.
    pub fn alone(child: Child) -> Self {
        Self(child, #[cfg(windows)] None)
    }

    pub fn time_used(&mut self) -> Option<String> {
        #[cfg(windows)]
        if let Some(time) = self.1.as_ref().and_then(crate::windows::Family::time_used) {
            return Some(time.to_string());
        }
        time_used(&self.0)
    }

    pub fn kill(&mut self) {
        #[cfg(windows)]
        if let Some(family) = &self.1 {
            family.kill();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }

    pub fn has_ended(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }

    pub fn wait_for_exit(&mut self) -> bool {
        wait_while_working(self, Self::has_ended, Self::time_used, IDLE)
    }

    pub fn code(&mut self) -> i32 {
        self.0.wait().ok().and_then(|status| status.code()).unwrap_or(-1)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Waits for as long as something is busy, because a long recording simply takes longer. `used` is what the processor did
/// for it. False if it did nothing at all for a while.
pub(crate) fn wait_while_working<T>(what: &mut T, mut is_done: impl FnMut(&mut T) -> bool, mut used: impl FnMut(&mut T) -> Option<String>, idle: Duration) -> bool {
    let (mut before, mut since, mut looked) = (None, Instant::now(), Instant::now());
    let mut pause = Duration::from_millis(1);
    while !is_done(what) {
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(8));
        if looked.elapsed() < Duration::from_millis(250) {
            continue;
        }
        looked = Instant::now();
        let now = used(what);
        if now.is_some() && now != before {
            (before, since) = (now, Instant::now());
        } else if since.elapsed() >= idle {
            return false;
        }
    }
    true
}

/// How much the processor did for a program. Only compared with what it was before.
#[cfg(windows)]
fn time_used(child: &Child) -> Option<String> {
    crate::windows::time_used(child).map(|time| time.to_string())
}

#[cfg(target_os = "linux")]
fn time_used(child: &Child) -> Option<String> {
    let all = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).ok()?;
    // The name before this can have spaces. Then come 11 numbers that do not matter here.
    let (_, after) = all.rsplit_once(')')?;
    let times: Vec<_> = after.split_whitespace().skip(11).take(2).collect();
    Some(times.join(" "))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn time_used(child: &Child) -> Option<String> {
    let said = Command::new("ps").args(["-o", "time=", "-p", &child.id().to_string()]).output().ok()?;
    Some(String::from_utf8_lossy(&said.stdout).trim().to_owned())
}

pub(crate) struct Outcome {
    pub code: i32,
    pub said: String,
    pub timed_out: bool,
}

impl Outcome {
    pub fn is_good(&self) -> bool {
        !self.timed_out && self.code == 0
    }
}

/// Without a limit it can take as long as it works.
/// Runs it until it is done or the time is over.
pub fn succeeds(ffmpeg: &Path, args: &[OsString], patience: Duration) -> bool {
    run(ffmpeg, &Args(args.to_vec()), Some(patience)).is_ok_and(|ended| ended.is_good())
}

pub(crate) fn run(ffmpeg: &Path, args: &Args, limit: Option<Duration>) -> Result<Outcome> {
    let mut process = Running::new(command(ffmpeg).args(&args.0).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?);
    let mut said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
    let start = Instant::now();
    let ended = match limit {
        Some(limit) => {
            while !process.has_ended() && start.elapsed() < limit {
                std::thread::sleep(Duration::from_millis(5));
            }
            process.has_ended()
        }
        None => process.wait_for_exit(),
    };
    if !ended {
        process.kill();
        return Ok(Outcome { code: -1, said: said.now(), timed_out: true });
    }
    Ok(Outcome { code: process.code(), said: said.finish(), timed_out: false })
}

/// Runs it until it is done or no longer wanted. `line` gets what it writes.
pub(crate) fn run_quietly(ffmpeg: &Path, args: &Args, folder: Option<&Path>, cancel: &AtomicBool, mut line: impl FnMut(&str)) -> Result<()> {
    let mut command = command(ffmpeg);
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]).args(&args.0);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut process = Running::new(command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?);
    let mut said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
    let (send, lines) = std::sync::mpsc::channel();
    if let Some(output) = process.0.stdout.take() {
        std::thread::spawn(move || {
            let _ = BufReader::new(output).lines().map_while(|line| line.ok()).try_for_each(|line| send.send(line));
        });
    }
    loop {
        if cancel.load(Ordering::Relaxed) {
            process.kill();
            return Err(Error::Cancelled);
        }
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(text) => line(&text),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            // It closed its output, so it is about to end.
            Err(_) if process.has_ended() => break,
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    let code = process.code();
    if code == 0 {
        return Ok(());
    }
    let said = said.finish();
    Err(Error::new(said.lines().last().filter(|reason| !reason.is_empty()).unwrap_or("FFmpeg failed.")))
}

/// What FFmpeg says about a file: how long it is, and what is in it.
pub fn describe(ffmpeg: &Path, media: &Path) -> Option<String> {
    // Without an output it only describes the file, and calls that an error.
    let result = run(ffmpeg, &Args::new("-hide_banner -i").one(media), Some(Duration::from_secs(30))).ok()?;
    (!result.timed_out).then_some(result.said)
}

pub fn parse_duration(description: &str) -> Option<Duration> {
    let after = &description[description.to_ascii_lowercase().find("duration:")? + 9..];
    let text = after.split([',', '\n']).next()?.trim();
    let mut parts = text.split(':');
    let (hours, minutes, seconds) = (parts.next()?.parse::<u64>().ok()?, parts.next()?.parse::<u64>().ok()?, parts.next()?.parse::<f64>().ok()?);
    if parts.next().is_some() || minutes > 59 || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    let time = Duration::from_secs(hours * 3600 + minutes * 60) + Duration::from_secs_f64(seconds);
    (!time.is_zero()).then_some(time)
}

pub fn duration(ffmpeg: &Path, media: &Path) -> Option<Duration> {
    parse_duration(&describe(ffmpeg, media)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Tests that need FFmpeg do nothing without it.
    pub fn installed() -> Option<PathBuf> {
        static FINDER: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        let found = FINDER.get_or_init(|| Finder::new(Vec::new()).find()).clone();
        if found.is_none() {
            eprintln!("no FFmpeg on this computer: not tested");
        }
        found
    }

    /// As with the small program that winget puts before the real FFmpeg.
    #[cfg(windows)]
    #[test]
    fn what_a_program_started_ends_with_it() {
        let mut command = Command::new("cmd");
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no window
        let child = command.args(["/c", "ping -n 60 127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
        let mut process = Running::new(child);
        let mut output = std::io::BufReader::new(process.0.stdout.take().unwrap());
        // It says something once it runs, and its output only ends when it is gone too.
        let mut line = String::new();
        while line.trim().is_empty() {
            line.clear();
            assert!(output.read_line(&mut line).unwrap() > 0);
        }
        let start = Instant::now();
        process.kill();
        output.read_to_end(&mut Vec::new()).unwrap();
        assert!(start.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn versions_are_short() {
        for (output, expected) in [
            ("ffmpeg version 9.0.2-essentials_build-www.gyan.dev Copyright (c) 2000-2026", Some("9.0.2")),
            ("ffmpeg version n8.0.1 Copyright (c) 2000-2026", Some("8.0.1")),
            ("ffmpeg version N-124716-g054dffd133-20260531 Copyright (c) 2000-2026", Some("N-124716-g054dffd133-20260531")),
            ("", None),
        ] {
            assert_eq!(version(output), expected);
        }
    }

    #[test]
    fn reads_how_long_something_is() {
        assert_eq!(parse_duration("  Duration: 00:01:18.47, start: 0.0"), Some(Duration::from_millis(78_470)));
        for wrong in ["", "Duration: N/A, start", "Duration: 00:00:00.00, x", "Duration: 1:2, x"] {
            assert_eq!(parse_duration(wrong), None);
        }
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!([number(4.0, 3), number(0.5, 3), number(12.34567, 3), number(0.0, 4), number(100.0, 4)], ["4", "0.5", "12.346", "0", "100"]);
    }

    #[test]
    fn an_own_ffmpeg_comes_first_and_a_lost_one_is_searched_again() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let own = folder.0.join(PROGRAM);
        std::fs::write(&own, "x").unwrap();
        let finder = Finder::new(vec![folder.0.join("none"), folder.0.clone()]);
        assert_eq!(finder.find(), Some(own.clone()));
        std::fs::remove_file(&own).unwrap();
        assert_ne!(finder.find(), Some(own.clone()));
        // It was installed while another one was in use.
        std::fs::write(&own, "x").unwrap();
        assert_eq!(finder.find(), Some(own.clone()));
        std::fs::remove_file(&own).unwrap();
        let deep = folder.0.join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join(PROGRAM), "x").unwrap();
        assert_eq!(search_below(&folder.0), Some(deep.join(PROGRAM)));
    }

    #[test]
    fn the_one_that_can_do_most_is_found_and_each_is_asked_once() {
        let folder = crate::Folder::new("oddsnap_test_").unwrap();
        let [bad, some, other, good] = ["bad", "some", "other", "good"].map(|name| folder.0.join(name));
        for path in [&bad, &some, &other, &good] {
            std::fs::write(path, b"1").unwrap();
        }
        let (mut known, asked) = (Vec::new(), std::cell::Cell::new(0));
        let can = |path: &Path| {
            asked.set(asked.get() + 1);
            if path == good { Can::All } else if path == bad { Can::Little } else { Can::Record }
        };
        let cases = [
            (vec![&bad], None, 1),
            (vec![&bad], None, 1),
            (vec![&bad, &some, &other], Some(&some), 3),
            (vec![&bad, &some, &other], Some(&some), 3),
            (vec![&bad, &some, &good, &other], Some(&good), 4),
        ];
        for (all, found, expected) in cases {
            let all = all.into_iter().cloned().collect();
            assert_eq!((best(all, &mut known, can).as_ref(), asked.get()), (found, expected));
        }
        // Another one is there now.
        let later = SystemTime::now() + Duration::from_secs(60);
        std::fs::File::options().write(true).open(&bad).unwrap().set_modified(later).unwrap();
        assert_eq!((best(vec![bad.clone()], &mut known, can), asked.get()), (None, 5));
    }
}
