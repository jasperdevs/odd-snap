//! Gets FFmpeg for Linux and macOS, without a password or another program: most Macs have no Homebrew, and some
//! distributions have no FFmpeg that can make every format. It comes from the package imageio-ffmpeg on PyPI, which holds
//! one file that runs by itself. On Windows winget does this.

use crate::captions::{Stopping, LONGEST_WAIT};
use crate::winget::{or_too_long, Progress, LONGEST};
use crate::{other, Error, Here, Kind, Ran, Result};
use oddsnap_uploads::{Client, Failure, Limits, Request, Stop, Translate};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use zip::ZipArchive;

/// Where the package is, and the SHA-256 it must have.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Package {
    url: String,
    sha256: String,
}

/// `processor` is as in `std::env::consts::ARCH`.
fn package(kind: Kind, processor: &str) -> Option<Package> {
    let (folder, system, sha256) = match (kind, processor) {
        (Kind::Mac, "aarch64") => ("dc/4d/6dd3d55215c69761ffcdd5042ac761cc8b70f2777f363e0e7850336523d0", "macosx_12_0_arm64", "113f7c0b6ea4bbc67005ddb0d8b63ed27a35b01c13c79ea9c459442f627aa4f3"),
        (Kind::Mac, "x86_64") => ("9a/ba/3fec33193ac1ac28eb1a096d753955fa1db6cb09affc9eb935f3f6abbb2f", "macosx_10_13_x86_64", "f9cbd6416cf0238f0e94167d91b3326b22d4588eeae1fd788c2e7cac9fc0c7c5"),
        (Kind::Linux, "aarch64") => ("1f/bb/215ed2738b3bc7ecfd2021d6017fcecfdd596615ff2ee4316e04ddd34868", "manylinux_2_28_aarch64", "adc2265a001ea60b92b11898c01e47a4d1f3ff8443d7d5992c8e907dbfe8da92"),
        (Kind::Linux, "x86_64") => ("5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15", "manylinux_2_28_x86_64", "4749aa8d7c46c0c194373e97d0dba0b8cee66cd1c4fcea84a91ac37d46f79dc1"),
        _ => return None,
    };
    let url = format!("https://files.pythonhosted.org/packages/{folder}/imageio_ffmpeg-0.8.2-py3-none-{system}.whl");
    Some(Package { url, sha256: sha256.to_owned() })
}

/// Waits. Puts FFmpeg into the folder of the settings, where the `Finder` of recordings has to look first. What went wrong
/// is in what this gives, as if a program had said it.
pub fn run(here: &Here, client: &dyn Client, data: &Path, report: &mut dyn FnMut(Progress), stop: &Stop) -> Result<Ran> {
    let limit = stop.until(Instant::now() + LONGEST);
    let done = match package(here.computer.kind(), std::env::consts::ARCH) {
        Some(package) => get(client, &*here.translate, &package, data, report, &limit),
        None => Err(other("FFmpeg does not come for this processor.")),
    };
    or_too_long(
        match done {
            Ok(()) => Ok(Ran::default()),
            Err(Error::Stopped) => Err(Error::Stopped),
            Err(Error::Other(errors)) => Ok(Ran { code: -1, output: String::new(), errors }),
        },
        stop,
    )
}

/// Gone at the end, whatever happens.
struct Unfinished(PathBuf);

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn get(client: &dyn Client, translate: &Translate, package: &Package, folder: &Path, report: &mut dyn FnMut(Progress), stop: &Stop) -> Result<()> {
    let damaged = || other(translate("The download was damaged. Try again."));
    let mut get = || {
        fs::create_dir_all(folder)?;
        // One that stayed after OddSnap was ended is written over.
        let archive = Unfinished(folder.join("ffmpeg.part.zip"));
        let program = Unfinished(folder.join("ffmpeg.part"));
        let mut file = File::options().read(true).write(true).create(true).truncate(true).open(&archive.0)?;
        if download(client, package, &mut file, report, stop)? != package.sha256 {
            return Err(damaged());
        }
        file.rewind()?;
        unpack(file, &program.0, stop, damaged)?;
        #[cfg(unix)]
        fs::set_permissions(&program.0, std::os::unix::fs::PermissionsExt::from_mode(0o744))?;
        Ok(oddsnap_core::patient::rename(&program.0, folder.join("ffmpeg"))?)
    };
    get().map_err(|error| if stop.is_over() { Error::Stopped } else { error })
}

/// Gives the SHA-256 of what came.
fn download(client: &dyn Client, package: &Package, to: &mut File, report: &mut dyn FnMut(Progress), stop: &Stop) -> Result<String> {
    let request = Request { method: "GET", url: package.url.clone(), headers: Vec::new(), body: Vec::new(), ask_first: false };
    let limits = Limits { gap: LONGEST_WAIT, answer: LONGEST_WAIT, stop: stop.clone() };
    let response = client.send(&request, &limits).map_err(|failure| match failure {
        Failure::TimedOut => other("PyPI did not answer in time."),
        Failure::Unreachable => other("PyPI could not be reached."),
        Failure::File(error) => error.into(),
        Failure::Other(text) => Error::Other(text),
    })?;
    if !(200..300).contains(&response.status) {
        return Err(other(format!("PyPI answered with error {}.", response.status)));
    }
    let all = response.length.filter(|length| *length > 0);
    let mut body = Stopping(response.body, stop.clone());
    let (mut sum, mut piece, mut done, mut last) = (Sha256::new(), vec![0; 1 << 16], 0, None);
    loop {
        let length = body.read(&mut piece)?;
        if length == 0 {
            return Ok(sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect());
        }
        sum.update(&piece[..length]);
        to.write_all(&piece[..length])?;
        done += length as u64;
        let percent = all.map(|all| (done * 100 / all).min(100));
        if percent != last {
            last = percent;
            report(Progress { downloaded: percent.map(|percent| percent as f64 / 100.0), is_replacing: false });
        }
    }
}

fn unpack(archive: File, to: &Path, stop: &Stop, damaged: impl Fn() -> Error) -> Result<()> {
    let mut archive = ZipArchive::new(archive).map_err(|_| damaged())?;
    let names: Vec<String> = archive.file_names().filter(|name| name.starts_with("imageio_ffmpeg/binaries/ffmpeg-")).map(str::to_owned).collect();
    let [name] = &names[..] else { return Err(damaged()) };
    let program = archive.by_name(name).map_err(|_| damaged())?;
    let mut to = File::create(to)?;
    io::copy(&mut Stopping(program, stop.clone()), &mut to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, Offline, Server};
    use zip::write::{SimpleFileOptions, ZipWriter};

    #[test]
    fn every_computer_with_a_download_of_oddsnap_has_its_own() {
        let all: Vec<Package> = [Kind::Linux, Kind::Mac].into_iter().flat_map(|kind| ["x86_64", "aarch64"].map(|processor| package(kind, processor).unwrap())).collect();
        for (i, one) in all.iter().enumerate() {
            assert!(one.sha256.len() == 64 && one.url.ends_with(".whl"));
            assert!(all[..i].iter().all(|other| other.url != one.url && other.sha256 != one.sha256));
        }
        assert_eq!((package(Kind::Windows, "x86_64"), package(Kind::Linux, "riscv64")), (None, None));
    }

    fn archive(names: &[&str], program: &[u8]) -> Vec<u8> {
        let mut out = io::Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(&mut out);
        for name in names {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(program).unwrap();
        }
        zip.finish().unwrap();
        out.into_inner()
    }

    fn sum(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }

    #[test]
    fn it_is_downloaded_checked_and_unpacked() {
        let program: Vec<u8> = (0..300_000u32).flat_map(|i| i.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
        let whole = archive(&["imageio_ffmpeg/__init__.py", "imageio_ffmpeg/binaries/README.md", "imageio_ffmpeg/binaries/ffmpeg-linux-x86_64-v8.0"], &program);
        let package = |bytes: &[u8]| Package { url: "https://files.pythonhosted.org/packages/a.whl".into(), sha256: sum(bytes) };
        let serve = |bytes: Vec<u8>| Server::new(move |path| {
            assert_eq!(path, "/files.pythonhosted.org/packages/a.whl");
            (200, bytes.len(), bytes.clone())
        });
        let folder = Folder::new();
        let data = folder.path("data");
        let english = oddsnap_uploads::english;
        let mut told = Vec::new();
        get(&serve(whole.clone()), &english, &package(&whole), &data, &mut |now| told.push(now.downloaded.unwrap()), &Stop::default()).unwrap();
        assert_eq!(files(&data), ["ffmpeg"]);
        assert!(fs::read(data.join("ffmpeg")).unwrap() == program);
        assert!(told.is_sorted() && told.last() == Some(&1.0) && told.len() <= 101);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(data.join("ffmpeg")).unwrap().permissions()) & 0o777, 0o744);

        // What is there stays when a later one is not right: another file, none in it, or two.
        let damaged = Err(other("The download was damaged. Try again."));
        let none = archive(&["imageio_ffmpeg/binaries/README.md"], b"x");
        let two = archive(&["imageio_ffmpeg/binaries/ffmpeg-a", "imageio_ffmpeg/binaries/ffmpeg-b"], b"x");
        for (bytes, expected) in [(&whole, sum(b"")), (&none, sum(&none)), (&two, sum(&two)), (&program, sum(&program))] {
            let package = Package { sha256: expected, ..package(b"") };
            assert_eq!(get(&serve(bytes.clone()), &english, &package, &data, &mut |_| (), &Stop::default()), damaged);
        }
        let stop = Stop::default();
        assert_eq!(get(&serve(whole.clone()), &english, &package(&whole), &data, &mut |_| stop.cancel(), &stop), Err(Error::Stopped));
        assert_eq!(get(&Offline, &english, &package(&whole), &data, &mut |_| (), &Stop::default()), Err(other("PyPI could not be reached.")));
        let missing = Server::new(|_| (404, 0, Vec::new()));
        assert_eq!(get(&missing, &english, &package(&whole), &data, &mut |_| (), &Stop::default()), Err(other("PyPI answered with error 404.")));
        assert_eq!(files(&data), ["ffmpeg"]);
        assert!(fs::read(data.join("ffmpeg")).unwrap() == program);
    }
}
