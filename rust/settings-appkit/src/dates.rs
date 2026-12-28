//! Dates as a Mac writes them in every language of OddSnap, for History and for the recent captures.

use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_foundation::*;
use oddsnap_gallery::Dates;
use oddsnap_history::{Clock, Moment, Now};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::SystemTime;

pub struct SystemDates;

/// From the first day of .NET to that of Unix.
const START: i64 = 621_355_968_000_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum How {
    Long,
    Short,
    WithTime,
}

thread_local! {
    /// They take long to make, and a list asks for many dates.
    static FORMATS: RefCell<HashMap<(String, How), Retained<NSDateFormatter>>> = RefCell::default();
}

/// How far the clock here is ahead of UTC at a moment. Summer time is another one than winter time.
fn offset(utc_ticks: i64) -> i32 {
    let date = NSDate::dateWithTimeIntervalSince1970((utc_ticks - START) as f64 / 10_000_000.0);
    (NSTimeZone::localTimeZone().secondsFromGMTForDate(&date) / 60) as i32
}

fn calendar(language: &str) -> Option<Retained<NSCalendar>> {
    // SAFETY: the names are those of the system.
    let name = unsafe { if language == "th" { NSCalendarIdentifierBuddhist } else { NSCalendarIdentifierGregorian } };
    let calendar = NSCalendar::calendarWithIdentifier(name)?;
    calendar.setTimeZone(&NSTimeZone::timeZoneForSecondsFromGMT(0));
    Some(calendar)
}

fn format(language: &str, how: How) -> Retained<NSDateFormatter> {
    let format = NSDateFormatter::new();
    // As on Windows: plain Arabic would be written with other digits.
    let name = if language == "ar" { "ar-AE" } else { language };
    format.setLocale(Some(&NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(name))));
    // Not the one that the user chose for the Mac. Thailand counts from the Buddha, in .NET too.
    format.setCalendar(calendar(language).as_deref());
    format.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
    match how {
        How::Long => format.setDateFormat(Some(ns_string!("MMMM d, yyyy"))),
        How::Short => format.setDateFormat(Some(ns_string!("MMM d"))),
        How::WithTime => {
            format.setDateStyle(NSDateFormatterStyle::ShortStyle);
            format.setTimeStyle(NSDateFormatterStyle::ShortStyle);
        }
    }
    format
}

fn write(at: &Clock, language: &str, how: How) -> String {
    let parts = NSDateComponents::new();
    parts.setYear(at.year as NSInteger);
    parts.setMonth(at.month as NSInteger);
    parts.setDay(at.day as NSInteger);
    parts.setHour(at.hour as NSInteger);
    parts.setMinute(at.minute as NSInteger);
    let Some(date) = calendar("en").and_then(|calendar| calendar.dateFromComponents(&parts)) else { return String::new() };
    FORMATS.with_borrow_mut(|formats| {
        let format = formats.entry((language.to_owned(), how)).or_insert_with(|| format(language, how));
        format.stringFromDate(&date).to_string()
    })
}

impl Dates for SystemDates {
    fn now(&self) -> Now {
        let now = Now { utc: SystemTime::now(), offset_minutes: 0 };
        Now { offset_minutes: offset(now.moment().utc_ticks(0)), ..now }
    }

    fn clock(&self, moment: Moment) -> Clock {
        moment.on_clock(offset(moment.utc_ticks(self.now().offset_minutes)))
    }

    fn long_day(&self, day: &Clock, language: &str) -> String {
        write(day, language, How::Long)
    }

    fn short_day(&self, day: &Clock, language: &str) -> String {
        write(day, language, How::Short)
    }

    fn day_and_time(&self, at: &Clock, language: &str) -> String {
        write(at, language, How::WithTime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_months() {
        let day = Clock { year: 2026, month: 7, day: 30, hour: 18, minute: 45, day_number: 0 };
        assert_eq!((SystemDates.long_day(&day, "en"), SystemDates.short_day(&day, "en")), ("July 30, 2026".into(), "Jul 30".into()));
        assert_eq!(SystemDates.long_day(&day, "de"), "Juli 30, 2026");
        for language in &oddsnap_languages::LANGUAGES {
            let texts = [SystemDates.long_day(&day, language.code), SystemDates.short_day(&day, language.code), SystemDates.day_and_time(&day, language.code)];
            assert!(texts.iter().all(|text| text.trim().len() > 3), "{}: {texts:?}", language.code);
            assert!(texts[0].contains(if language.code == "th" { "2569" } else { "2026" }), "{texts:?}");
        }
    }

    #[test]
    fn a_clock_agrees_with_itself() {
        let now = SystemDates.now();
        assert_eq!(SystemDates.clock(now.moment()), now.moment().on_clock(now.offset_minutes));
        assert!(now.offset_minutes % 15 == 0 && now.offset_minutes.abs() <= 14 * 60);
    }
}
