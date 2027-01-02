//! Dates as Windows writes them in every language of OddSnap, for History and for the recent captures.

use oddsnap_gallery::Dates;
use oddsnap_history::{Clock, Moment, Now};
use std::ptr::null;
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, TIME_NOSECONDS};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};

pub struct WindowsDates;

/// From the first day of .NET to that of Windows.
const START: i64 = 504_911_232_000_000_000;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// How far the clock here is ahead of UTC at a moment. Summer time is another one than winter time.
fn offset(utc_ticks: i64) -> i32 {
    let ticks = (utc_ticks - START).max(0);
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    // SAFETY: only fills in numbers.
    unsafe {
        let (mut utc, mut here, mut back): (SYSTEMTIME, SYSTEMTIME, FILETIME) = std::mem::zeroed();
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut here) == 0
            || SystemTimeToFileTime(&here, &mut back) == 0
        {
            return 0;
        }
        let back = i64::from(back.dwHighDateTime) << 32 | i64::from(back.dwLowDateTime);
        // Half a second of rounding does not matter for minutes.
        ((back - ticks) as f64 / 600_000_000.0).round() as i32
    }
}

/// Windows writes plain Arabic with the calendar of Saudi Arabia, and .NET with the usual one.
fn locale(language: &str) -> Vec<u16> {
    wide(if language == "ar" { "ar-AE" } else { language })
}

fn system(at: &Clock) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: at.year as u16, wMonth: at.month as u16, wDay: at.day as u16, wHour: at.hour as u16, wMinute: at.minute as u16,
        wDayOfWeek: 0, wSecond: 0, wMilliseconds: 0,
    }
}

fn date(at: &Clock, language: &str, picture: Option<&str>) -> String {
    let (language, picture) = (locale(language), picture.map(wide));
    let mut text = [0u16; 128];
    let (flags, picture) = picture.as_ref().map_or((DATE_SHORTDATE, null()), |picture| (0, picture.as_ptr()));
    // SAFETY: the texts live until the call is done, and the length of the buffer is the real one.
    let length = unsafe { GetDateFormatEx(language.as_ptr(), flags, &system(at), picture, text.as_mut_ptr(), text.len() as i32, null()) };
    String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize])
}

impl Dates for WindowsDates {
    fn now(&self) -> Now {
        let now = Now { utc: SystemTime::now(), offset_minutes: 0 };
        Now { offset_minutes: offset(now.moment().utc_ticks(0)), ..now }
    }

    fn clock(&self, moment: Moment) -> Clock {
        moment.on_clock(offset(moment.utc_ticks(self.now().offset_minutes)))
    }

    fn long_day(&self, day: &Clock, language: &str) -> String {
        date(day, language, Some("MMMM d, yyyy"))
    }

    fn short_day(&self, day: &Clock, language: &str) -> String {
        date(day, language, Some("MMM d"))
    }

    fn day_and_time(&self, at: &Clock, language: &str) -> String {
        let name = locale(language);
        let mut text = [0u16; 64];
        // SAFETY: as above.
        let length = unsafe { GetTimeFormatEx(name.as_ptr(), TIME_NOSECONDS, &system(at), null(), text.as_mut_ptr(), text.len() as i32) };
        format!("{} {}", date(at, language, None), String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_months() {
        let day = Clock { year: 2026, month: 7, day: 30, hour: 18, minute: 45, day_number: 0 };
        assert_eq!((WindowsDates.long_day(&day, "en"), WindowsDates.short_day(&day, "en")), ("July 30, 2026".into(), "Jul 30".into()));
        assert_eq!(WindowsDates.long_day(&day, "de"), "Juli 30, 2026");
        assert!(WindowsDates.day_and_time(&day, "de").starts_with("30.07.2026 "));
        for language in &oddsnap_languages::LANGUAGES {
            let texts = [WindowsDates.long_day(&day, language.code), WindowsDates.short_day(&day, language.code), WindowsDates.day_and_time(&day, language.code)];
            assert!(texts.iter().all(|text| text.trim().len() > 3), "{}: {texts:?}", language.code);
            // Thailand counts from the Buddha, in .NET too.
            assert!(texts[0].contains(if language.code == "th" { "2569" } else { "2026" }), "{texts:?}");
        }
    }

    #[test]
    fn a_clock_agrees_with_itself() {
        let now = WindowsDates.now();
        assert_eq!(WindowsDates.clock(now.moment()), now.moment().on_clock(now.offset_minutes));
        assert!(now.offset_minutes % 15 == 0 && now.offset_minutes.abs() <= 14 * 60);
    }
}
