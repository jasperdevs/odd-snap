use super::kit::{app, main_thread};
use super::window_list::{self, Found};
use crate::events::{Handle, NO_WINDOW};
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::CFString;
use objc2_foundation::{ns_string, NSDate, NSDateFormatter, NSDateFormatterStyle, NSLocale, NSString, NSURL, NSUserDefaults};
use objc2_io_kit::{IOPMAssertionCreateWithName, IOPMAssertionRelease};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn defaults() -> Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

/// macOS only asks once, or never for some things. After that it is a switch in its settings, so the page with that is shown.
pub fn ask_or_show(asked: &NSString, never_asks: bool, page: &str, ask: impl FnOnce()) {
    let kept = defaults();
    if never_asks || kept.objectForKey(asked).is_some() {
        let page = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
        if let Some(page) = NSURL::URLWithString(&NSString::from_str(&page)) {
            NSWorkspace::sharedWorkspace().openURL(&page);
        }
    }
    // SAFETY: a text can be kept there.
    unsafe { kept.setObject_forKey(Some(asked), asked) };
    ask();
}

pub fn language() -> String {
    NSLocale::preferredLanguages().firstObject().map_or_else(|| "en-US".into(), |language| language.to_string())
}

/// By itself it would go by the language of the Mac.
pub fn set_direction(right_to_left: bool) {
    let kept = defaults();
    for key in [ns_string!("AppleTextDirection"), ns_string!("NSForceRightToLeftWritingDirection")] {
        if kept.boolForKey(key) != right_to_left {
            kept.setBool_forKey(right_to_left, key);
        }
    }
}

fn written(moment: SystemTime, date: NSDateFormatterStyle, time: NSDateFormatterStyle) -> String {
    let since = moment.duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(&NSDate::dateWithTimeIntervalSince1970(since), date, time).to_string()
}

pub fn date(moment: SystemTime) -> String {
    written(moment, NSDateFormatterStyle::ShortStyle, NSDateFormatterStyle::NoStyle)
}

pub fn time(moment: SystemTime) -> String {
    written(moment, NSDateFormatterStyle::NoStyle, NSDateFormatterStyle::ShortStyle)
}

fn front() -> Option<Found> {
    let process = NSWorkspace::sharedWorkspace().frontmostApplication()?.processIdentifier();
    window_list::found().into_iter().find(|window| window.process == process)
}

/// Any program that covers a whole monitor counts, as everywhere in OddSnap.
pub fn has_game() -> bool {
    let monitors = super::screen::monitors();
    front().is_some_and(|window| monitors.iter().any(|monitor| window.area.intersect(monitor.area) == monitor.area))
}

pub fn end_now() -> ! {
    // SAFETY: it only ends this process.
    unsafe { libc::_exit(0) }
}

pub fn is_in_front() -> bool {
    main_thread();
    let app = app();
    app.isActive() || app.keyWindow().is_some()
}

pub fn window_in_front() -> Handle {
    front().map_or(NO_WINDOW, |window| window.handle)
}

/// Everything that this system says for OddSnap is translated before.
pub fn set_language(_chosen: &str) {}

pub fn give_memory_back() {
    extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // SAFETY: nothing means all of it.
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}

pub fn memory_in_use() -> Option<u64> {
    let size = size_of::<libc::proc_taskinfo>() as i32;
    // SAFETY: only numbers, which macOS fills in. It gets the real size and says how much it wrote.
    let (found, written) = unsafe {
        let mut found: libc::proc_taskinfo = std::mem::zeroed();
        let written = libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&raw mut found).cast(), size);
        (found, written)
    };
    (written == size).then_some(found.pti_resident_size)
}

struct Awake(u32);

impl Drop for Awake {
    fn drop(&mut self) {
        IOPMAssertionRelease(self.0);
    }
}

pub fn keep_awake(why: &str) -> impl Send + 'static {
    const ON: u32 = 255;
    let mut made = 0;
    let what = CFString::from_static_str("PreventUserIdleDisplaySleep");
    // SAFETY: texts, and a place for the number that is given back later.
    let done = unsafe { IOPMAssertionCreateWithName(Some(&what), ON, Some(&CFString::from_str(why)), &mut made) };
    (done == 0).then(|| Awake(made))
}
