//! OddSnap in Rust, for Windows. Not released: a first part of the move from C#.
#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod beside;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod clipboard_read;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
mod drag;
#[cfg(windows)]
mod drawings;
// Those of all systems. Windows still has its own ones, until its part of `oddsnap-desktop` is complete.
#[cfg(any(test, not(windows)))]
#[cfg_attr(windows, allow(dead_code))]
mod drawn;
#[cfg(windows)]
mod editor_window;
#[cfg(windows)]
mod events;
#[cfg(windows)]
mod files;
#[cfg(windows)]
mod flash;
#[cfg(windows)]
mod frames;
#[cfg(windows)]
mod graphics_card;
#[cfg(windows)]
mod history;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod ocr;
#[cfg(windows)]
mod office;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod pane_window;
#[cfg(windows)]
mod pin;
#[cfg(windows)]
mod pointer;
#[cfg(windows)]
mod popup;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod print;
#[cfg(windows)]
mod program;
#[cfg(windows)]
mod quick_bar;
#[cfg(windows)]
mod readable;
mod recent;
#[cfg(windows)]
mod recording;
#[cfg(windows)]
mod recording_window;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod scrolling;
#[cfg(windows)]
mod secrets;
#[cfg(windows)]
mod selftest;
#[cfg(windows)]
mod share;
#[cfg(windows)]
mod shortcuts;
#[cfg(windows)]
mod sticker_window;
#[cfg(windows)]
mod text;
#[cfg(windows)]
mod this_pc;
#[cfg(windows)]
mod tip;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod unseen;
#[cfg(windows)]
mod white;
#[cfg(windows)]
mod window_list;
#[cfg(windows)]
mod window_parts;
#[cfg(windows)]
mod windows_app;

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX};

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    this_pc::use_real_pixels();
    if args.iter().any(|a| a.starts_with("--test") || a == "--made-up-screen") {
        files::be_silent();
    }
    // A library or a disk that is missing is an error here, and not a question of Windows.
    // SAFETY: only a number.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX) };
    match args.first().map(String::as_str) {
        Some("--test") => selftest::run(args.get(1).and_then(|n| n.parse().ok()).unwrap_or(20), args.get(2).map(String::as_str)),
        Some("--test-preview") => selftest::preview(args.get(1).map(String::as_str)),
        Some("--test-clipboard") => selftest::clipboard(),
        _ => {
            let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            program::run(&args, after("--settings").map(std::path::PathBuf::from), args.iter().any(|a| a == "--made-up-screen"))
        }
    }
}

#[cfg(not(windows))]
fn main() {}
