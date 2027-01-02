//! Small things with files and folders.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Without `..` and with one kind of slash. Does not ask the disk.
fn full(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

fn parts(path: &Path) -> Vec<String> {
    let text = |part: std::path::Component| part.as_os_str().to_string_lossy().into_owned();
    let parts = full(path).components().map(text).collect::<Vec<_>>();
    if cfg!(any(windows, target_os = "macos")) {
        parts.iter().map(|part| part.to_lowercase()).collect()
    } else {
        parts
    }
}

pub fn same(a: &Path, b: &Path) -> bool {
    parts(a) == parts(b)
}

/// In the folder or in one inside it. The folder itself is not.
pub fn is_inside(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (parts(path), parts(folder));
    path.len() > folder.len() && path.starts_with(&folder)
}

/// Virus scanners and Windows itself keep new files open for a moment.
pub(crate) fn patiently<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for wait in [50, 100, 200, 400, 800] {
        match work() {
            Ok(done) => return Ok(done),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(wait)),
        }
    }
    work()
}

/// A folder that is not there is no error.
pub(crate) fn delete_folder(folder: &Path) -> io::Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)
    } else {
        Ok(())
    }
}

/// Never replaces a file that is there: the new one gets a number behind its name.
pub(crate) fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_all(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), free_name(&target))?;
        }
    }
    Ok(())
}

fn free_name(path: &Path) -> PathBuf {
    let text = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ending) = (text(path.file_stem()), text(path.extension()));
    let ending = if ending.is_empty() { ending } else { format!(".{ending}") };
    let numbered = (1..).map(|n| path.with_file_name(format!("{stem} ({n}){ending}")));
    std::iter::once(path.to_owned()).chain(numbered).find(|path| !path.exists()).unwrap_or_default()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
