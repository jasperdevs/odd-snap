//! Small questions to the system.

use super::x::{self, X};
use super::{portal, screen, surface, window_list};
use crate::events::Handle;
use gtk4::glib::DateTime;
use std::ffi::CStr;
use std::time::SystemTime;

/// "fr_FR.UTF-8" is "fr-FR".
pub fn language() -> String {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    // Only LANGUAGE is a list. It counts for nothing with the plain locale.
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(set).unwrap_or_default();
    let is_plain = locale.is_empty() || locale == "C" || locale == "POSIX" || locale.starts_with("C.");
    let name = set("LANGUAGE").filter(|_| !is_plain).and_then(|all| all.split(':').next().map(str::to_owned)).filter(|name| !name.is_empty()).unwrap_or(locale);
    if is_plain {
        return "en-US".into();
    }
    name.split(['.', '@']).next().unwrap_or("en").replace('_', "-")
}

pub fn set_direction(_right_to_left: bool) {}

pub fn decimal() -> char {
    // SAFETY: the C library keeps this text until the locale is set again, which only GTK does, at the start.
    let text = unsafe { CStr::from_ptr(libc::nl_langinfo(libc::RADIXCHAR)) };
    text.to_str().ok().and_then(|text| text.chars().next()).unwrap_or('.')
}

/// The time here at that moment.
pub fn local(moment: SystemTime) -> Option<DateTime> {
    let seconds = moment.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    DateTime::from_unix_local(seconds as i64).ok()
}

fn format(moment: SystemTime, how: &str) -> String {
    local(moment).and_then(|time| time.format(how).ok()).map(String::from).unwrap_or_default()
}

pub fn date(moment: SystemTime) -> String {
    format(moment, "%x")
}

/// Without the seconds, which `%X` has.
pub fn time(moment: SystemTime) -> String {
    // SAFETY: as in `decimal`.
    let has_halves = unsafe { !CStr::from_ptr(libc::nl_langinfo(libc::T_FMT_AMPM)).is_empty() && CStr::from_ptr(libc::nl_langinfo(libc::T_FMT)).to_bytes().windows(2).any(|two| matches!(two, b"%r" | b"%I" | b"%p")) };
    format(moment, if has_halves { "%-I:%M %p" } else { "%H:%M" })
}

fn is_full(x: &X, window: u32) -> bool {
    x.has(window, "_NET_WM_STATE", "_NET_WM_STATE_FULLSCREEN")
}

/// Steam and most others tell the desktop nothing more than that they have the whole screen.
pub fn has_game() -> bool {
    let Some((x, window)) = x::any().zip(window_list::active()) else { return false };
    if surface::is_ours(window) || !is_full(x, window) {
        return false;
    }
    // Those that ask not to go through the compositor are games and players.
    let skips_compositor = x.number(window, "_NET_WM_BYPASS_COMPOSITOR") == Some(1);
    let name = x.text(window, "WM_CLASS").unwrap_or_default().to_lowercase();
    skips_compositor || name.contains("steam_app") || name.contains("gamescope") || name.contains(".exe")
}

pub fn is_in_front() -> bool {
    let is_own = |x: &X| window_list::active().and_then(|window| x.number(window, "_NET_WM_PID")) == Some(std::process::id());
    !surface::focused().is_null() || x::any().is_some_and(is_own) || gtk4::Window::list_toplevels().iter().any(is_active)
}

/// Those of GTK can be windows of Wayland, which X does not know.
fn is_active(window: &gtk4::Widget) -> bool {
    use gtk4::prelude::*;
    window.downcast_ref::<gtk4::Window>().is_some_and(|window| window.is_active())
}

/// One of ours that the window manager does not know has no other way to say so.
pub fn window_in_front() -> Handle {
    let own = surface::focused();
    if own.is_null() { window_list::active().map_or(own, |window| Handle(window.into())) } else { own }
}

pub fn set_language(chosen: &str) {
    let texts = oddsnap_languages::Texts::new(chosen, &language());
    *super::TEXTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(texts);
}

pub fn give_memory_back() {
    surface::give_memory_back();
    screen::give_memory_back();
    // Only the C library of GNU has it.
    #[cfg(target_env = "gnu")]
    // SAFETY: may be called at any time.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Without what it shares with other programs.
pub fn memory_in_use() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/statm").ok()?;
    let mut pages = text.split_whitespace().skip(1).map_while(|pages| pages.parse::<u64>().ok());
    let (all, shared) = (pages.next()?, pages.next()?);
    // SAFETY: only a question.
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    Some(all.saturating_sub(shared) * page)
}

pub fn keep_awake(why: &str) -> portal::Awake {
    portal::keep_awake(why)
}
