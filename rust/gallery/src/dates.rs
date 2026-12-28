//! How dates and sizes are written.

use oddsnap_history::{Clock, Moment, Now};
use oddsnap_languages::{Arg, Texts};

/// The system knows the calendar of every language, and how far its clock was ahead of UTC on a day in the past.
pub trait Dates {
    fn now(&self) -> Now;
    fn clock(&self, moment: Moment) -> Clock;
    /// "July 30, 2026", in the language with this code.
    fn long_day(&self, day: &Clock, language: &str) -> String;
    /// "Jul 30"
    fn short_day(&self, day: &Clock, language: &str) -> String;
    /// "7/30/2026 6:45 PM"
    fn day_and_time(&self, at: &Clock, language: &str) -> String;
}

/// Where the system cannot say it, and for tests.
pub struct English(pub fn() -> Now);

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn month(day: &Clock) -> &'static str {
    MONTHS[(day.month.clamp(1, 12) - 1) as usize]
}

impl Dates for English {
    fn now(&self) -> Now {
        self.0()
    }

    fn clock(&self, moment: Moment) -> Clock {
        moment.on_clock(self.now().offset_minutes)
    }

    fn long_day(&self, day: &Clock, _: &str) -> String {
        format!("{} {}, {}", month(day), day.day, day.year)
    }

    fn short_day(&self, day: &Clock, _: &str) -> String {
        format!("{} {}", &month(day)[..3], day.day)
    }

    fn day_and_time(&self, at: &Clock, _: &str) -> String {
        let half = if at.hour < 12 { "AM" } else { "PM" };
        format!("{}/{}/{} {}:{:02} {half}", at.month, at.day, at.year, (at.hour + 11) % 12 + 1, at.minute)
    }
}

/// What is above the captures of a day.
pub fn day_title(day: &Clock, dates: &dyn Dates, texts: &Texts) -> String {
    let now = dates.now();
    match now.moment().on_clock(now.offset_minutes).day_number - day.day_number {
        0 => texts.translate("Today").into_owned(),
        1 => texts.translate("Yesterday").into_owned(),
        _ => dates.long_day(day, texts.language.code),
    }
}

/// "5m ago". Anything older than a week has its date.
pub fn ago(moment: Moment, dates: &dyn Dates, texts: &Texts) -> String {
    let now = dates.now();
    let minutes = (now.moment().utc_ticks(now.offset_minutes) - moment.utc_ticks(now.offset_minutes)).div_euclid(600_000_000);
    let count = |n: i64, text: &str| texts.format(text, &[Arg::Number(n)]);
    match minutes {
        ..1 => texts.translate("Just now").into_owned(),
        1..60 => count(minutes, "{0}m ago"),
        60..1440 => count(minutes / 60, "{0}h ago"),
        1440..10_080 => count(minutes / 1440, "{0}d ago"),
        _ => dates.short_day(&dates.clock(moment), texts.language.code),
    }
}

/// `decimal` is the sign of the language.
pub fn size(bytes: i64, decimal: char) -> String {
    let of = |unit: i64| bytes as f64 / unit as f64;
    let text = match bytes {
        ..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", of(1024)),
        1_048_576..1_073_741_824 => format!("{:.1} MB", of(1_048_576)),
        _ => format!("{:.2} GB", of(1_073_741_824)),
    };
    text.replace('.', decimal.encode_utf8(&mut [0; 4]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{before, dates, texts};

    #[test]
    fn the_time_since_a_capture() {
        for (minutes, text) in [(-5, "Just now"), (0, "Just now"), (1, "1m ago"), (59, "59m ago"), (60, "1h ago"), (1439, "23h ago"), (1440, "1d ago"), (10_079, "6d ago"), (10_080, "Jul 23")] {
            assert_eq!(ago(before(minutes), &dates(), &texts("en")), text, "{minutes}");
        }
        assert_eq!(ago(before(5), &dates(), &texts("de")), "vor 5 Min.");
    }

    #[test]
    fn days_have_names_only_while_they_are_near() {
        let title = |minutes| day_title(&dates().clock(before(minutes)), &dates(), &texts("en"));
        assert_eq!([title(0), title(18 * 60), title(19 * 60), title(3 * 1440)], ["Today", "Today", "Yesterday", "July 27, 2026"]);
        assert_eq!(dates().day_and_time(&dates().clock(before(0)), "en"), "7/30/2026 6:45 PM");
        assert_eq!(dates().day_and_time(&dates().clock(before(18 * 60 + 40)), "en"), "7/30/2026 12:05 AM");
    }

    #[test]
    fn sizes() {
        for (bytes, text) in [(0, "0 B"), (1023, "1023 B"), (1536, "1.5 KB"), (5 << 20, "5.0 MB"), (3 << 30, "3.00 GB")] {
            assert_eq!(size(bytes, '.'), text);
        }
        assert_eq!(size(1536, texts("de").language.decimal), "1,5 KB");
    }
}
