//! OddSnap in Rust. Not released yet.
#![cfg_attr(not(test), windows_subsystem = "windows")]
// The letters that tests use have nothing in them.
#![allow(clippy::default_constructed_unit_structs)]

mod dialogs;
mod drawings;
mod drawn;
mod editor_window;
mod files;
mod history;
#[cfg_attr(not(windows), path = "office_none.rs")]
mod office;
mod opening;
mod program;
mod recording_window;
mod settings_window;
mod sticker_window;
mod windows_app;

#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX};

fn main() -> std::process::ExitCode {
    // Time counts from here.
    oddsnap_desktop::this_pc::running_for();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a.starts_with("--test") || a == "--made-up-screen") {
        files::be_silent();
    }
    // A library or a disk that is missing is an error here, and not a question of Windows.
    #[cfg(windows)]
    // SAFETY: only a number.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX) };
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    program::run(&args, after("--settings").map(std::path::PathBuf::from), args.iter().any(|a| a == "--made-up-screen"))
}
