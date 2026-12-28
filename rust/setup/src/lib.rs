//! Installing, updating and removing, and what the system knows about the program. [`here`] has the same functions on
//! every system.
//!
//! # What 0.11.4 needs to update to this version, on Windows
//!
//! Its updater is Velopack 0.0.1298: a library inside OddSnap, and `Update.exe` next to it. This version keeps both
//! the packages and `Update.exe`, so nothing in 0.11.4 has to change. Tried with that library, that `Update.exe` and a
//! made-up program that went from C# to Rust and back.
//!
//! **What it downloads.** `https://github.com/jasperdevs/odd-snap/releases/latest/download/releases.<channel>.json`,
//! where the channel is `win-x64`, `win-x86`, `win-arm64`, `osx-x64`, `osx-arm64`, `linux-x64` or `linux-arm64`. The
//! newest release has to have the list of every channel, also of systems that still have the C# version. The list has
//! `Assets`, each with `PackageId`, `Version` (three numbers), `Type` (`Full` or `Delta`), `FileName`, `SHA1`,
//! `SHA256` and `Size`. The files are in the same place, as `OddSnap-Update-<version>-<channel>-full.nupkg` and
//! `-delta.nupkg`. The names are free, but `-full.nupkg` at the end is how packages are found again.
//!
//! **What it checks.** That the version is higher than its own, and the size and SHA-256 of each file. No signature.
//! With a delta, `Update.exe patch` makes the full package from the one that was kept from the last update. If that
//! fails, it downloads the full one.
//!
//! **What is in a package.** A zip with `JasperDevs.OddSnap.nuspec`, and in `lib/app` the program, `sq.version` (the
//! same text as the nuspec) and `Squirrel.exe`, which becomes the new `Update.exe`. `vpk pack` makes it. These have to
//! stay as they are: the id `JasperDevs.OddSnap`, the main program `OddSnap.exe`, the channel, and the shortcuts
//! `Desktop,StartMenuRoot` (what `vpk` takes when nothing is said). The parts it wants installed (`--framework`) are
//! asked for before the update, so .NET has to go from that list.
//!
//! **What it runs.** `Update.exe apply --package <file> --waitPid <process>`. That one:
//!
//! 1. waits up to 60 seconds until OddSnap ended, and unpacks the new version beside the old one;
//! 2. runs the old `current\OddSnap.exe --veloapp-obsolete <old version>`;
//! 3. ends every program in its folder, and replaces the folder `current` with the new one. If that fails it puts the
//!    old one back;
//! 4. writes its entry in the list of apps, `Uninstall\JasperDevs.OddSnap` (not for a portable copy);
//! 5. runs the new `current\OddSnap.exe --veloapp-updated <new version>` and waits for it, 15 seconds at most;
//! 6. corrects shortcuts that lead into its folder, but makes none that the user deleted;
//! 7. starts `current\OddSnap.exe` with `VELOPACK_RESTART=true` in its environment, and arguments if it got any.
//!
//! Setup runs it with `--veloapp-install <version>`, and then with `VELOPACK_FIRSTRUN=true`. `Update.exe --uninstall`
//! runs it with `--veloapp-uninstall <version>`, and then deletes its whole folder.
//!
//! **What this program has to do.** Ask [`start`] first of all, before the settings, the lock or a window. For a
//! [`Hook`] it ends at once with 0. The path of the program stays the same, so the entry for starting with Windows, the
//! Start menu and the list of apps keep working. Settings and history are outside of `current`, and nobody touches
//! them. [`Places`] finds them for each kind of copy.
//!
//! # What 0.11.4 needs on Linux and macOS
//!
//! The same library and the same lists, files and checks. This is from the source of Velopack 0.0.1298 and of .NET 9.
//! Nothing of it was tried yet. What is not the same:
//!
//! **Linux.** The program is one file, an AppImage, which the user can keep anywhere. When it starts, it is mounted at
//! another place every time, and `APPIMAGE` has the path of the file. Inside, `usr/bin` has the program, `UpdateNix` and
//! `sq.version`. All three have to be there. Packages are in `/var/tmp/velopack/JasperDevs.OddSnap/packages`. In
//! `lib/app` of a package there is a file that ends with `.AppImage`, and the updater puts the first one in place of the
//! file from `APPIMAGE`, with `mv`. The file keeps its path and name, so entries for it still work. If the folder can't be
//! written, it asks for the password with `pkexec`. Then it starts the file.
//!
//! **macOS.** The program is `OddSnap.app`. In `Contents/MacOS` there are the program, `UpdateMac` and `sq.version`.
//! Packages are in `~/Library/Caches/velopack/JasperDevs.OddSnap/packages`. In a package, `lib/app` has what is in the
//! bundle, so it starts with `lib/app/Contents`. Links in it are files that end with `.__symlink`. The updater moves the
//! old bundle away and the new one to its place, so it keeps its path and name. If that is not allowed, it asks for the
//! password. Then it starts it with `open -n <bundle> --args ...`. What asks for permission in macOS goes by the
//! identifier `com.jasperdevs.oddsnap` and the certificate, so both stay.
//!
//! **Both.** The updater is told the same as on Windows: `apply --waitPid <process> --package <file>`. It has no
//! `--uninstall`. It never starts the program with `--veloapp-...`: those are only for Windows. After an update, and also
//! after one that failed, the program is started with `VELOPACK_RESTART=true`; there is no `VELOPACK_FIRSTRUN`. On macOS
//! that is given to `open`, which should pass it on. The updater is not taken out of the new package, as it is a part of
//! the program. The list of packages is locked with `lockf` on `.velopack_lock`.
//!
//! **What was left by 0.11.4**, and is found again:
//!
//! | | Linux | macOS |
//! |---|---|---|
//! | settings, logs, parts | `$XDG_CONFIG_HOME/OddSnap`, or `~/.config/OddSnap` | `~/Library/Application Support/OddSnap` |
//! | history | `OddSnap History` in the folder for pictures, from `user-dirs.dirs` | `~/Pictures/OddSnap History` |
//! | starting with the system | `~/.config/autostart/com.jasperdevs.oddsnap.desktop` | `~/Library/LaunchAgents/com.jasperdevs.oddsnap.plist` |
//! | menu | `~/.local/share/applications/com.jasperdevs.oddsnap.desktop`, and its picture in `icons/hicolor` | |
//! | pictures from KDE | `com.jasperdevs.oddsnap.pictures.desktop` beside it, which `oddsnap-desktop` writes | |
//! | commands | the socket `CoreFxPipe_OddSnapScreenshotTool_Activation_<user>` in `$TMPDIR`, or `/tmp` | the same |
//!
//! The lock is another one: that of .NET is a file with a format of its own, and only counts for programs of the same
//! session. The socket tells whether the C# version runs. It does not see this version, so going back while this one still
//! runs would give two.
//!
//! # Going back
//!
//! - From inside: [`updates::Updater::to_version`] downloads the package of 0.11.4 and [`updates::apply`] puts it in
//!   place. `Update.exe` takes older versions too. No newer package may stay in `packages`, or 0.11.4 would put it in
//!   place at its next start. `download` takes care of that.
//! - For everyone: a release of the C# version with a higher number.
//!
//! # How the app uses it
//!
//! 1. [`here::this_copy`], then [`start`]. [`Start::Update`] goes to [`updates::apply`], and the program ends.
//!    [`Hook::Uninstall`] calls [`here::Entries::remove_all`].
//! 2. [`here::use_app_id`], [`Places::of`], [`Places::rescue_old_data`], and only then the settings.
//! 3. [`here::OnlyOne::take`]. Without it: [`here::pass_on`], with `settings` when nothing was asked, and the
//!    program ends. A Store copy that Windows started itself passes nothing on.
//! 4. [`here::Listener`], and [`here::Entries::at_start`] on another thread. The Store copy has
//!    [`here::StoreStart`] instead: it is only set at the first start.
//! 5. To uninstall: `Entries::remove_all`, [`remove_data`], [`remove_program`], and the program ends. [`texts`] has what is asked and told.

mod commands;
mod files;
pub mod here;
mod names;
mod notes;
mod place;
mod remove;
mod start;
#[cfg(test)]
mod testing;
pub mod texts;
#[cfg(any(unix, test))]
mod unix;
pub mod updates;
pub mod version;
#[cfg(windows)]
pub mod windows;

pub use commands::{Asked, Command};
pub use names::{Folders, Names};
pub use notes::{load as load_notes, read as read_notes, Note};
pub use place::{Copy, Kind, Known, Package, Places};
pub use remove::{remove_data, remove_program};
pub use start::{start, Hook, Normal, Start};
