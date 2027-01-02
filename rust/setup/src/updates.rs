//! Looks for a new version, downloads it and hands it to the updater, which puts it in place: Update.exe on Windows,
//! UpdateNix on Linux and UpdateMac on macOS.

use crate::files::{hex, patiently};
use crate::names::Names;
use crate::place::{Copy, Kind, Package};
use crate::version::{installer_name, label, plan, read_feed, Asset, Plan};
use crate::texts::fill;
use oddsnap_uploads::{Client, Failure, Limits, Request, Response, Stop, Translate};
use semver::Version;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const MOST_OF_A_FEED: u64 = 1024 * 1024;
const CHECK: Duration = Duration::from_secs(8);
/// A whole package on a slow connection can take minutes, so only standing still counts.
const STALL: Duration = Duration::from_secs(60);
const PATCHING: Duration = Duration::from_secs(5 * 60);
const KEPT: Duration = Duration::from_secs(15 * 60);

/// What a check found.
#[derive(Clone, Debug)]
pub struct Found {
    /// "v0.12.0", the newest version.
    pub label: String,
    pub is_update: bool,
    /// The installer for this computer, for when the program can't update itself.
    pub installer: String,
    assets: Vec<Asset>,
}

pub struct Updater {
    client: Box<dyn Client + Send + Sync>,
    names: Names,
    current: Version,
    channel: String,
    /// The folder on the internet that has the list and its files.
    source: String,
    kept: Mutex<Option<(Instant, Found)>>,
}

/// Why there is no update.
#[derive(Debug, PartialEq)]
pub enum Problem {
    Canceled,
    /// Nothing came for a minute.
    Stalled,
    /// Another copy is updating.
    Busy,
    Failed(String),
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl Updater {
    /// The files of the newest release. These are plain downloads: GitHub's API only allows 60 questions an hour for
    /// everyone behind the same address.
    pub fn new(client: Box<dyn Client + Send + Sync>, names: Names, current: Version, channel: &str) -> Self {
        let source = format!("{}/latest/download", names.releases());
        Self::from(client, names, current, channel, source)
    }

    /// The files of one version, to go back to it.
    pub fn to_version(client: Box<dyn Client + Send + Sync>, names: Names, current: Version, channel: &str, version: &Version) -> Self {
        let source = format!("{}/download/{}", names.releases(), label(version));
        Self::from(client, names, current, channel, source)
    }

    pub fn from(client: Box<dyn Client + Send + Sync>, names: Names, current: Version, channel: &str, source: String) -> Self {
        Self { client, names, current, channel: channel.to_owned(), source, kept: Mutex::new(None) }
    }

    /// Takes up to 8 seconds. The answer is kept for 15 minutes, unless `again`. An error is a text to show.
    pub fn check(&self, again: bool, translate: &Translate) -> Result<Found, String> {
        // Held during the download, so two at once ask only once.
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, found)) = kept.as_ref().filter(|(at, _)| !again && at.elapsed() < KEPT) {
            return Ok(found.clone());
        }
        let found = self.read(&self.feed(translate)?).map_err(translate)?;
        *kept = Some((Instant::now(), found.clone()));
        Ok(found)
    }

    fn feed(&self, translate: &Translate) -> Result<String, String> {
        let stop = Stop::default().until(Instant::now() + CHECK);
        let problem = |failure| match failure {
            Failure::TimedOut => translate("The update check timed out. Check your connection and try again."),
            _ => translate("OddSnap could not reach GitHub Releases. Check your internet connection and try again."),
        };
        let url = format!("{}/releases.{}.json", self.source, self.channel);
        let response = get(self.client.as_ref(), &self.names, &label(&self.current), &url, &stop).map_err(problem)?;
        let detail = match response.status {
            200..=299 => return read_text(response, MOST_OF_A_FEED).map_err(problem),
            403 | 429 => translate("GitHub is rate-limiting update checks right now."),
            404 => translate("GitHub did not return a latest OddSnap release."),
            503 => translate("GitHub Releases is temporarily unavailable."),
            504 => translate("GitHub Releases timed out."),
            status => fill(translate, "GitHub returned HTTP {0}.", &status.to_string()),
        };
        Err(format!("{detail} {}", translate("Try again later or open GitHub Releases manually.")))
    }

    fn read(&self, feed: &str) -> Result<Found, &'static str> {
        let mut assets = read_feed(feed).ok_or("GitHub returned an unreadable update response. Try again later or open GitHub Releases manually.")?;
        assets.retain(|asset| asset.package.eq_ignore_ascii_case(&self.names.package));
        let none = "GitHub did not return a latest OddSnap release. Try again later or open GitHub Releases manually.";
        let latest = assets.iter().filter(|asset| !asset.is_delta).map(|asset| &asset.version).max().ok_or(none)?;
        let label = label(latest);
        let installer = installer_name(&self.names.title, &self.channel);
        Ok(Found {
            is_update: *latest > self.current,
            installer: format!("{}/download/{label}/{installer}", self.names.releases()),
            label,
            assets,
        })
    }

    /// Gives the package for `apply`. Tells how far it is in percent. The user may still say no after it: then the
    /// package waits, and the next start puts it in place.
    pub fn download(&self, copy: &Copy, found: &Found, stop: &Stop, progress: &mut dyn FnMut(u8)) -> Result<PathBuf, Problem> {
        let folder = copy.packages();
        fs::create_dir_all(&folder)?;
        if !is_ours(&folder) {
            return Err(Problem::Failed("The folder for updates belongs to another user.".into()));
        }
        let _lock = lock(&folder)?;
        // Installing over an older copy can leave its package behind. A patch for this copy cannot use it.
        let here = newest(&folder).filter(|(_, cached)| {
            copy.package.as_ref().is_some_and(|own| own.version == cached.version && own.id.eq_ignore_ascii_case(&cached.id))
        });
        let plan = plan(&found.assets, here.as_ref().map(|(_, package)| &package.version))
            .filter(|plan| copy.package.as_ref().is_some_and(|own| own.id.eq_ignore_ascii_case(&plan.full.package)))
            .ok_or_else(|| Problem::Failed("The release has no update for this copy.".into()))?;
        let target = folder.join(&plan.full.file);
        if !(target.exists() && check_file(&target, &plan.full).is_ok()) {
            let partial = target.with_extension("partial");
            let done = match here {
                Some((base, _)) if !plan.deltas.is_empty() => self.patch(copy, &base, &plan, &partial, stop, progress),
                _ => Err(Problem::Stalled),
            };
            match done {
                Ok(()) => {}
                Err(Problem::Canceled) => return Err(Problem::Canceled),
                // The small way is only a shortcut.
                Err(_) => self.fetch(&plan.full, &partial, stop, progress)?,
            }
            patiently(|| fs::rename(&partial, &target))?;
        }
        progress(100);
        // Newer versions may bring a newer one. The one that is here can do it too. In an AppImage and in a bundle it is a
        // part of the program: a bundle that was changed would not start any more.
        if !matches!(copy.kind, Kind::AppImage | Kind::Bundle) {
            let _ = take_updater(&target, &copy.updater());
        }
        // One that is older is of no use, and one that is newer would undo going back.
        clear(&folder, &target);
        Ok(target)
    }

    fn patch(&self, copy: &Copy, base: &Path, plan: &Plan, to: &Path, stop: &Stop, progress: &mut dyn FnMut(u8)) -> Result<(), Problem> {
        let mut command = Command::new(copy.updater());
        command.arg("patch").arg("--old").arg(base).arg("--output").arg(to);
        for (n, delta) in plan.deltas.iter().enumerate() {
            let file = copy.packages().join(&delta.file);
            let count = plan.deltas.len();
            self.fetch(delta, &file, stop, &mut |part| progress(((n * 100 + usize::from(part)) * 70 / 100 / count) as u8))?;
            command.arg("--delta").arg(file);
        }
        let mut child = quiet(&mut command).spawn()?;
        let end = Instant::now() + PATCHING;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if stop.is_over() || Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if stop.is_over() { Problem::Canceled } else { Problem::Stalled });
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        // It has the same files, but is packed differently, so its hash is not the one in the list. The updater checks
        // each file.
        let is_right = status.success() && read_package(to).is_some_and(|package| package.version == plan.full.version);
        is_right.then_some(()).ok_or_else(|| Problem::Failed("The small update did not fit.".into()))
    }

    fn fetch(&self, asset: &Asset, to: &Path, stop: &Stop, progress: &mut dyn FnMut(u8)) -> Result<(), Problem> {
        let failed = |failure| match failure {
            _ if stop.is_over() => Problem::Canceled,
            Failure::TimedOut => Problem::Stalled,
            Failure::Unreachable => Problem::Failed("The connection to GitHub broke.".into()),
            Failure::File(error) => error.into(),
            Failure::Other(text) => Problem::Failed(text),
        };
        let url = format!("{}/{}", self.source, asset.file);
        let mut response = get(self.client.as_ref(), &self.names, &label(&self.current), &url, stop).map_err(failed)?;
        if !(200..300).contains(&response.status) {
            return Err(Problem::Failed(format!("GitHub returned HTTP {}.", response.status)));
        }
        let mut save = |mut file: File| {
            let mut piece = vec![0; 64 * 1024];
            let (mut size, mut last) = (0, 0);
            while !stop.is_over() {
                let read = response.body.read(&mut piece).map_err(|error| failed(read_failure(&error)))?;
                if read == 0 || stop.is_over() {
                    break;
                }
                size += read as u64;
                if size > asset.size {
                    return Err(Problem::Failed("The download is damaged.".into()));
                }
                file.write_all(&piece[..read])?;
                let percent = (size * 100 / asset.size.max(1)) as u8;
                if percent != last {
                    last = percent;
                    progress(percent);
                }
            }
            if stop.is_over() {
                return Err(Problem::Canceled);
            }
            file.sync_all()?;
            Ok(())
        };
        save(File::create(to)?).and_then(|()| check_file(to, asset)).inspect_err(|_| {
            let _ = fs::remove_file(to);
        })
    }
}

pub(crate) fn get(client: &dyn Client, names: &Names, version: &str, url: &str, stop: &Stop) -> Result<Response, Failure> {
    let headers = vec![("User-Agent".to_owned(), format!("{}/{version}", names.title))];
    let request = Request { method: "GET", url: url.to_owned(), headers, body: Vec::new(), ask_first: false };
    client.send(&request, &Limits { gap: STALL, answer: STALL, stop: stop.clone() })
}

pub(crate) fn read_text(response: Response, most: u64) -> Result<String, Failure> {
    let mut bytes = Vec::new();
    response.body.take(most + 1).read_to_end(&mut bytes).map_err(|error| read_failure(&error))?;
    if bytes.len() as u64 > most {
        return Err(Failure::Other("The answer is too long.".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn read_failure(error: &io::Error) -> Failure {
    match error.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Failure::TimedOut,
        _ => Failure::Unreachable,
    }
}

/// The same file as in the C# version, so the two never download at once. It is free again when it is closed.
fn lock(folder: &Path) -> Result<File, Problem> {
    let mut options = File::options();
    options.write(true).create(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    let file = options.open(folder.join(".velopack_lock")).map_err(|_| Problem::Busy)?;
    // The updater asks for it this way, which does not see the locks of `File::lock`.
    // SAFETY: the file is open.
    #[cfg(unix)]
    if unsafe { libc::lockf(std::os::fd::AsRawFd::as_raw_fd(&file), libc::F_TLOCK, 0) } != 0 {
        return Err(Problem::Busy);
    }
    Ok(file)
}

/// On Linux updates wait in a folder that everyone can write to, and another user must not put one there.
fn is_ours(path: &Path) -> bool {
    #[cfg(unix)]
    // SAFETY: takes nothing and can't fail.
    return fs::metadata(path).is_ok_and(|about| std::os::unix::fs::MetadataExt::uid(&about) == unsafe { libc::geteuid() });
    #[cfg(not(unix))]
    path.exists()
}

fn check_file(path: &Path, asset: &Asset) -> Result<(), Problem> {
    let mut file = File::open(path)?;
    let (mut sha1, mut sha256) = (Sha1::new(), Sha256::new());
    let mut piece = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        let read = file.read(&mut piece)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        sha1.update(&piece[..read]);
        sha256.update(&piece[..read]);
    }
    let is_right = if asset.sha256.is_empty() {
        hex(&sha1.finalize()).eq_ignore_ascii_case(&asset.sha1)
    } else {
        hex(&sha256.finalize()).eq_ignore_ascii_case(&asset.sha256)
    };
    if size != asset.size || !is_right {
        return Err(Problem::Failed("The download is damaged.".into()));
    }
    Ok(())
}

fn read_package(path: &Path) -> Option<Package> {
    let mut zip = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let name = zip.file_names().find(|name| name.ends_with(".nuspec"))?.to_owned();
    let mut text = String::new();
    zip.by_name(&name).ok()?.take(MOST_OF_A_FEED).read_to_string(&mut text).ok()?;
    Package::read(&text)
}

fn packages(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter(|path| path.extension().is_some_and(|ending| ending == "nupkg" || ending == "partial")).collect()
}

fn newest(folder: &Path) -> Option<(PathBuf, Package)> {
    let full = packages(folder).into_iter().filter(|path| path.to_string_lossy().ends_with("-full.nupkg") && is_ours(path));
    full.filter_map(|path| read_package(&path).map(|package| (path, package))).max_by(|a, b| a.1.version.cmp(&b.1.version))
}

fn clear(folder: &Path, keep: &Path) {
    for path in packages(folder).iter().filter(|path| *path != keep) {
        // It is tried again after the next update.
        let _ = fs::remove_file(path);
    }
}

/// In the package it still has its first name.
fn take_updater(package: &Path, updater: &Path) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(File::open(package)?)?;
    let name = zip.file_names().find(|name| name.ends_with("Squirrel.exe")).ok_or(io::ErrorKind::NotFound)?.to_owned();
    let new = updater.with_extension("new");
    let done = File::create(&new).and_then(|mut file| {
        io::copy(&mut zip.by_name(&name)?, &mut file)?;
        file.sync_all()?;
        drop(file);
        patiently(|| fs::rename(&new, updater))
    });
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

/// A newer version that was downloaded and not put in place.
pub(crate) fn waiting(copy: &Copy) -> Option<PathBuf> {
    let own = copy.package.as_ref()?;
    let (path, package) = newest(&copy.packages()).filter(|_| is_ours(&copy.packages()))?;
    (package.id.eq_ignore_ascii_case(&own.id) && package.version > own.version).then_some(path)
}

/// What the updater is told, the same on every system. Without `restart` the program stays closed. It waits up to a minute for this one to end.
fn apply_arguments(package: &Path, process: u32, restart: Option<&[String]>) -> Vec<std::ffi::OsString> {
    let mut all: Vec<std::ffi::OsString> = vec!["apply".into(), "--waitPid".into(), process.to_string().into(), "--package".into(), package.into()];
    match restart {
        None => all.push("--norestart".into()),
        Some([]) => {}
        Some(arguments) => {
            all.push("--".into());
            all.extend(arguments.iter().map(Into::into));
        }
    }
    all
}

/// Starts the updater, which waits for this program to end: end it right after. The settings must be saved before.
/// `restart` has the arguments that the new version is started with.
pub fn apply(copy: &Copy, package: &Path, restart: Option<&[String]>) -> io::Result<()> {
    let mut command = Command::new(copy.updater());
    command.args(apply_arguments(package, std::process::id(), restart)).current_dir(&copy.root);
    let mut child = quiet(&mut command).spawn()?;
    // Its question about missing parts must not open behind other windows.
    #[cfg(windows)]
    crate::windows::allow_in_front(child.id());
    still_runs(&mut child)
}

/// Removes the program, its entry in the list of apps and its shortcuts. It ends every program in its folder. Only the
/// updater for Windows can do it: [`crate::remove_program`] is for every system.
pub fn remove(copy: &Copy) -> io::Result<()> {
    if matches!(copy.kind, Kind::AppImage | Kind::Bundle | Kind::Bare) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut command = Command::new(copy.updater());
    // The folder that a program runs in can't be deleted.
    command.args(["--uninstall", "--silent"]).current_dir(std::env::temp_dir());
    quiet(&mut command).spawn().map(drop)
}

fn still_runs(child: &mut Child) -> io::Result<()> {
    std::thread::sleep(Duration::from_millis(300));
    match child.try_wait()? {
        Some(status) => Err(io::Error::other(format!("The updater ended too soon ({status})."))),
        None => Ok(()),
    }
}

pub(crate) fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000); // CREATE_NO_WINDOW
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
