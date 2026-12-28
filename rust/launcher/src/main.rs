//! Starts OddSnap on Linux. The windows of GNOME come from the system, so that they look like its own. Where it has none,
//! like some systems with KDE, OddSnap brings what it needs in `parts`, and only then those are used.

#[cfg(target_os = "linux")]
fn main() {
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};

    /// `more` before or after what is there already.
    fn with(name: &str, before: Option<&Path>, after: Option<&Path>, usual: &str) -> std::ffi::OsString {
        let now = std::env::var_os(name).filter(|now| !now.is_empty()).unwrap_or_else(|| usual.into());
        let all = before.map(PathBuf::from).into_iter().chain(std::env::split_paths(&now)).chain(after.map(PathBuf::from));
        std::env::join_paths(all.filter(|path| !path.as_os_str().is_empty())).unwrap_or(now)
    }

    let own = std::env::current_exe().unwrap_or_default();
    let folder = own.parent().unwrap_or(Path::new("."));
    let mut program = std::process::Command::new(folder.join("oddsnap-app"));
    program.args(std::env::args_os().skip(1));
    // SAFETY: they only set themselves up, as they do in every program.
    let has = |name: &str| unsafe { libloading::Library::new(name) }.is_ok();
    let parts = folder.join("parts");
    if parts.is_dir() && !(has("libgtk-4.so.1") && has("libadwaita-1.so.0")) {
        program.env("LD_LIBRARY_PATH", with("LD_LIBRARY_PATH", Some(&parts), None, ""));
        program.env("XDG_DATA_DIRS", with("XDG_DATA_DIRS", None, Some(&parts.join("share")), "/usr/local/share:/usr/share"));
        program.env("GSETTINGS_SCHEMA_DIR", parts.join("share/glib-2.0/schemas"));
        program.env("GDK_PIXBUF_MODULE_FILE", parts.join("loaders.cache"));
        // Asked for by `oddsnap_desktop`, which keeps all of this from the programs that it starts.
        program.env("ODDSNAP_PARTS", &parts);
    }
    let why = program.exec();
    eprintln!("OddSnap could not start: {why}");
    std::process::exit(1);
}

#[cfg(not(target_os = "linux"))]
fn main() {}
