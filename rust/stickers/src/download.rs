//! Gets what stickers need the first time: the library that runs models, and the models. A file that is not what it
//! should be is not kept.

use crate::maker::Maker;
use crate::models::Places;
use crate::settings::Engine;
use crate::{Error, Result};
use flate2::read::DeflateDecoder;
use md5::Md5;
use oddsnap_uploads::{Limits, Request, Response, Stop};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A connection where nothing moves for this long is broken.
const LONGEST_WAIT: Duration = Duration::from_secs(120);

const LIBRARY: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else {
    "libonnxruntime.so"
};
const LIBRARY_VERSION: &str = "1.32.0";

/// Where the library is inside of its package. The package has it for every system and is large, so only this part of
/// it is downloaded.
struct Part {
    start: u64,
    packed: u64,
    bytes: u64,
    sha256: &'static str,
}

/// Only Windows downloads it. Elsewhere it comes with OddSnap.
const PART: Option<Part> = if !cfg!(windows) {
    None
} else if cfg!(target_arch = "x86_64") {
    Some(Part { start: 171_375_588, packed: 7_192_376, bytes: 20_602_168, sha256: "348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042" })
} else if cfg!(target_arch = "aarch64") {
    Some(Part { start: 159_012_390, packed: 6_884_614, bytes: 19_053_920, sha256: "d9db6113549a3bd1eae55dbcb96bd95ee1f35c2823f39a42972664abab6517d2" })
} else {
    None
};

/// In small letters.
pub(crate) fn hash<D: Digest>(mut from: impl Read) -> io::Result<String> {
    let mut hash = D::new();
    let mut piece = vec![0; 1 << 16];
    loop {
        match from.read(&mut piece)? {
            0 => return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()),
            length => hash.update(&piece[..length]),
        }
    }
}

/// Deletes a file that was only needed for a while.
pub(crate) struct Temporary(pub PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn downloaded_library(places: &Places) -> PathBuf {
    places.data.join("parts").join(format!("onnxruntime-{LIBRARY_VERSION}")).join(LIBRARY)
}

/// While OddSnap is developed, the library lies next to it.
fn find_library(places: &Places) -> Option<PathBuf> {
    let system = if cfg!(windows) { "win" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let processor = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let own = [places.app.join(format!("runtimes/{system}-{processor}/native")), places.app.clone()];
    own.into_iter().map(|folder| folder.join(LIBRARY)).find(|path| path.is_file()).or_else(|| {
        let path = downloaded_library(places);
        let part = PART?;
        fs::metadata(&path).is_ok_and(|file| file.is_file() && file.len() == part.bytes).then_some(path)
    })
}

impl Maker<'_> {
    fn get(&self, from: &str, url: String, headers: Vec<(String, String)>, stop: &Stop) -> Result<Response> {
        let request = Request { method: "GET", url, headers, body: Vec::new(), ask_first: false };
        let limits = Limits { gap: LONGEST_WAIT, answer: LONGEST_WAIT, stop: stop.clone() };
        let response = self.client.send(&request, &limits).map_err(|failure| if stop.is_over() { Error::Stopped } else { Error::no_answer(from, failure) })?;
        if !(200..300).contains(&response.status) {
            return Err(Error::new(format!("{from} answered with error {}.", response.status)));
        }
        Ok(response)
    }

    /// The library that runs models. It is downloaded if it is not there.
    pub(crate) fn library(&self, stop: &Stop) -> Result<PathBuf> {
        match (find_library(self.places), PART) {
            (Some(path), _) => Ok(path),
            (None, Some(part)) => self.download_library(&part, stop),
            (None, None) => Err(Error::new(format!("{LIBRARY} does not come for this processor."))),
        }
    }

    fn download_library(&self, part: &Part, stop: &Stop) -> Result<PathBuf> {
        const HEADER: u64 = 30;
        const LONGEST_NAMES: u64 = 1024;
        let damaged = || Error::new((self.translate)("The download was damaged. Try again."));
        let package = "microsoft.ml.onnxruntime";
        let url = format!("https://api.nuget.org/v3-flatcontainer/{package}/{LIBRARY_VERSION}/{package}.{LIBRARY_VERSION}.nupkg");
        let range = format!("bytes={}-{}", part.start, part.start + HEADER + LONGEST_NAMES + part.packed);
        let response = self.get("NuGet", url, vec![("Range".to_owned(), range)], stop)?;
        if response.status != 206 {
            return Err(Error::new("The server only offers the whole package."));
        }
        let mut body = response.body;
        let mut header = [0; HEADER as usize];
        body.read_exact(&mut header)?;
        let length = |at: usize| u64::from(u16::from_le_bytes([header[at], header[at + 1]]));
        let names = length(26) + length(28);
        if !header.starts_with(b"PK\x03\x04") || names > LONGEST_NAMES {
            return Err(damaged());
        }
        io::copy(&mut body.by_ref().take(names), &mut io::sink())?;

        let path = downloaded_library(self.places);
        let partial = partial(&path)?;
        copy(DeflateDecoder::new(body).take(part.bytes + 1), &partial.0, stop, |_| ()).map_err(|error| match error.kind() {
            io::ErrorKind::InvalidInput => damaged(),
            _ => stopped_or(error, stop),
        })?;
        if hash::<Sha256>(File::open(&partial.0)?)? != part.sha256 {
            return Err(damaged());
        }
        oddsnap_core::patient::rename(&partial.0, &path)?;
        Ok(path)
    }

    /// `progress` gets texts like "U2Netp: 40%".
    pub(crate) fn download_model(&self, engine: Engine, progress: &mut dyn FnMut(&str), stop: &Stop) -> Result<()> {
        let response = self.get("GitHub", engine.url(), Vec::new(), stop)?;
        let total = response.length.filter(|total| *total > 0);
        let path = self.places.new_model(engine);
        let partial = partial(&path)?;
        let mut last = None;
        let done = copy(response.body, &partial.0, stop, |done| {
            let percent = total.map(|total| done * 100 / total);
            if let Some(percent) = percent.filter(|_| percent != last) {
                progress(&format!("{}: {percent}%", engine.label()));
            }
            last = percent;
        })
        .map_err(|error| stopped_or(error, stop))?;
        let is_whole = total.is_none_or(|total| total == done)
            && match engine.md5() {
                Some(expected) => hash::<Md5>(File::open(&partial.0)?)? == expected,
                None => true,
            };
        if !is_whole {
            return Err(Error::new("The sticker model did not arrive complete. Try downloading it again."));
        }
        Ok(oddsnap_core::patient::rename(&partial.0, path)?)
    }
}

/// Where a file is until it is known to be good.
fn partial(path: &Path) -> io::Result<Temporary> {
    fs::create_dir_all(path.parent().expect("it is in a folder"))?;
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    Ok(Temporary(name.into()))
}

fn stopped_or(error: io::Error, stop: &Stop) -> Error {
    if stop.is_over() { Error::Stopped } else { error.into() }
}

/// Returns how many bytes there were. `report` gets how many there are so far.
fn copy(mut from: impl Read, to: &Path, stop: &Stop, mut report: impl FnMut(u64)) -> io::Result<u64> {
    let mut file = File::create(to)?;
    let mut piece = vec![0; 1 << 16];
    let mut done = 0;
    loop {
        let length = from.read(&mut piece);
        if stop.is_over() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        let length = length?;
        if length == 0 {
            return Ok(done);
        }
        file.write_all(&piece[..length])?;
        done += length as u64;
        report(done);
    }
}
