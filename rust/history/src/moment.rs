//! Dates the way .NET writes them.

use std::time::{Duration, SystemTime};

const LOCAL: u64 = 1 << 63;
const UTC: u64 = 1 << 62;
const SECOND: i64 = 10_000_000;
const DAY: i64 = 86_400 * SECOND;
/// 1970 in ticks since the year 1.
const EPOCH: i64 = 621_355_968_000_000_000;
/// `DateTime.MaxValue.Ticks`. The C# app cannot open a database with a later date in it.
const LAST: i64 = 3_155_378_975_999_999_999;

/// `DateTime.ToBinary()`: 100 ns ticks since the year 1. With the highest bit it was a local time and the ticks are in
/// UTC, with the second highest it was UTC, and with neither the time zone is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Moment(pub i64);

/// A moment as people read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    /// One more for every day, to tell which day is before another.
    pub day_number: i64,
}

/// The clock and time zone of the user, asked for by the app.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub utc: SystemTime,
    /// How far local time is ahead of UTC.
    pub offset_minutes: i32,
}

impl Now {
    pub fn moment(self) -> Moment {
        Moment::local(self.utc)
    }

    /// `(yyyy-MM, yyyyMMdd_HHmmss_fff)` in local time.
    pub(crate) fn names(self) -> (String, String) {
        let ticks = utc_ticks(self.utc) + minutes(self.offset_minutes);
        let (year, month, day) = date(ticks.div_euclid(DAY));
        let rest = ticks.rem_euclid(DAY);
        let (seconds, ms) = (rest / SECOND, rest % SECOND / 10_000);
        let time = format!("{:02}{:02}{:02}_{ms:03}", seconds / 3600, seconds / 60 % 60, seconds % 60);
        (format!("{year:04}-{month:02}"), format!("{year:04}{month:02}{day:02}_{time}"))
    }
}

impl Moment {
    /// As `DateTime.Now` and the dates of files are saved.
    pub fn local(time: SystemTime) -> Self {
        Self((utc_ticks(time) as u64 | LOCAL) as i64)
    }

    /// From ticks in UTC, as the search index counts.
    pub fn from_utc_ticks(ticks: i64) -> Self {
        Self((ticks as u64 | UTC) as i64)
    }

    /// The day and time that a clock shows which is this far ahead of UTC.
    pub fn on_clock(self, offset_minutes: i32) -> Clock {
        let ticks = self.utc_ticks(offset_minutes) + minutes(offset_minutes);
        let day_number = ticks.div_euclid(DAY);
        let ((year, month, day), minute) = (date(day_number), ticks.rem_euclid(DAY) / SECOND / 60);
        Clock { year: year as i32, month: month as u32, day: day as u32, hour: (minute / 60) as u32, minute: (minute % 60) as u32, day_number }
    }

    /// The offset is only needed for a date without a time zone, which is taken as local time.
    pub fn utc_ticks(self, offset_minutes: i32) -> i64 {
        let ticks = self.0 & (UTC - 1) as i64;
        match self.0 as u64 & (LOCAL | UTC) {
            0 => ticks - minutes(offset_minutes),
            // The first hours of the year 1 are before it in UTC.
            LOCAL if ticks > UTC as i64 - DAY => ticks - UTC as i64,
            _ => ticks,
        }
    }

    pub fn system_time(self, offset_minutes: i32) -> SystemTime {
        let ticks = self.utc_ticks(offset_minutes) - EPOCH;
        let distance = Duration::new(ticks.unsigned_abs() / SECOND as u64, (ticks.unsigned_abs() % SECOND as u64) as u32 * 100);
        if ticks < 0 { SystemTime::UNIX_EPOCH - distance } else { SystemTime::UNIX_EPOCH + distance }
    }

    /// `2026-07-30T18:45:00.1234567+02:00`, as in the JSON of the first versions. The end can be `Z` or missing.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let number = |from: usize, length: usize| {
            let part = text.get(from..from + length)?;
            part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse::<i64>().ok())?
        };
        let is = |at: usize, what: u8| (text.as_bytes().get(at) == Some(&what)).then_some(());
        is(4, b'-').and(is(7, b'-'))?;
        let (year, month, day) = (number(0, 4)?, number(5, 2)?, number(8, 2)?);
        let days = days(year, month, day);
        if year < 1 || date(days) != (year, month, day) {
            return None;
        }
        let mut ticks = days * DAY;
        if text.len() == 10 {
            return Some(Self(ticks));
        }

        is(10, b'T').and(is(13, b':'))?;
        let (hour, minute) = (number(11, 2)?, number(14, 2)?);
        let mut at = 16;
        let mut second = 0;
        if is(at, b':').is_some() {
            second = number(17, 2)?;
            at = 19;
            if is(at, b'.').is_some() {
                let digits = text[20..].bytes().take_while(u8::is_ascii_digit).count();
                if digits == 0 {
                    return None;
                }
                ticks += format!("{:0<7.7}", &text[20..20 + digits]).parse::<i64>().ok()?;
                at = 20 + digits;
            }
        }
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        ticks += (hour * 3600 + minute * 60 + second) * SECOND;

        let sign = match text.as_bytes().get(at) {
            None => return Some(Self(ticks)),
            Some(b'Z') if text.len() == at + 1 => return Some(Self(ticks | UTC as i64)),
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return None,
        };
        is(at + 3, b':')?;
        let offset = number(at + 1, 2)? * 60 + number(at + 4, 2)?;
        if text.len() != at + 6 || offset > 14 * 60 {
            return None;
        }
        let utc = ticks - sign * offset * 60 * SECOND;
        if utc > LAST {
            return None;
        }
        Some(Self(((utc & (UTC - 1) as i64) as u64 | LOCAL) as i64))
    }

    /// `DateTime.UtcNow.ToString("O")`.
    pub(crate) fn utc_text(time: SystemTime) -> String {
        let ticks = utc_ticks(time);
        let (year, month, day) = date(ticks.div_euclid(DAY));
        let rest = ticks.rem_euclid(DAY);
        let seconds = rest / SECOND;
        let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:07}Z", rest % SECOND)
    }
}

/// `ToUniversalTime().Ticks`
pub(crate) fn utc_ticks(time: SystemTime) -> i64 {
    let ticks = |d: Duration| (d.as_nanos() / 100) as i64;
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => EPOCH + ticks(after),
        Err(before) => EPOCH - ticks(before.duration()),
    }
}

pub(crate) fn minutes(count: i32) -> i64 {
    i64::from(count) * 60 * SECOND
}

pub(crate) fn whole_days(count: i64) -> i64 {
    count * DAY
}

/// Days since the first of January of the year 1. Years are counted from March, so the leap day is the last one.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + day_of_year - 306
}

fn date(days: i64) -> (i64, i64, i64) {
    let days = days + 306;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The numbers are what .NET gives for these dates.
    #[test]
    fn reads_the_dates_of_dotnet() {
        const NOON: i64 = 638_791_056_000_000_000; // 2025-04-01 12:00
        let local = |ticks: i64| Some(Moment((ticks as u64 | LOCAL) as i64));
        assert_eq!(Moment::parse("2025-04-01T12:00:00"), Some(Moment(NOON)));
        assert_eq!(Moment::parse("2025-04-01T12:00:00Z"), Some(Moment(NOON | UTC as i64)));
        assert_eq!(Moment::parse("2025-04-01T14:00:00+02:00"), local(NOON));
        assert_eq!(Moment::parse("2025-04-01T08:30:00.5-03:30"), local(NOON + SECOND / 2));
        assert_eq!(Moment::parse("2025-04-01T12:00:00.12345678Z"), Some(Moment((NOON + 1_234_567) | UTC as i64)));
        assert_eq!(Moment::parse("0001-01-01T00:00:00"), Some(Moment(0)));
        assert_eq!(Moment::parse("1970-01-01"), Some(Moment(EPOCH)));
        assert_eq!(Moment::parse("9999-12-31T23:59:59.9999999+00:00"), local(LAST));
        for wrong in ["9999-12-31T23:59:59-10:00", "", "yesterday", "2025-02-29T00:00:00", "2025-04-01 12:00:00", "2025-04-01T25:00:00", "2025-04-01T12:00:00.", "2025-04-01T12:00:00+2", "é025-04-01"] {
            assert_eq!(Moment::parse(wrong), None, "{wrong}");
        }
        let moment = local(NOON).unwrap();
        assert_eq!(Moment(NOON).utc_ticks(120), NOON - minutes(120));
        assert_eq!(moment.utc_ticks(120), NOON);
        assert_eq!(Moment::local(moment.system_time(0)), moment);
        assert_eq!(Moment::utc_text(moment.system_time(0)), "2025-04-01T12:00:00.0000000Z");
        // Midnight of the first day, in a time zone ahead of UTC.
        assert_eq!(Moment::parse("0001-01-01T00:00:00+01:00").unwrap().utc_ticks(0), -minutes(60));
    }

    #[test]
    fn every_day_has_one_number() {
        assert_eq!(days(1, 1, 1), 0);
        for day in 0..800_000 {
            let (year, month, date) = date(day);
            assert_eq!(days(year, month, date), day);
        }
    }

    #[test]
    fn a_clock_shows_local_time() {
        let late = Moment::parse("2026-12-31T23:30:05Z").unwrap();
        let clock = late.on_clock(60);
        assert_eq!((clock.year, clock.month, clock.day, clock.hour, clock.minute), (2027, 1, 1, 0, 30));
        assert_eq!(late.on_clock(0).day_number + 1, clock.day_number);
        assert_eq!(Moment::from_utc_ticks(late.utc_ticks(0)), late);
        // Without a time zone it is what the clock showed.
        assert_eq!(Moment::parse("2026-07-01T08:15:00").unwrap().on_clock(-300).hour, 8);
    }

    #[test]
    fn names_use_local_time() {
        let utc = Moment::parse("2026-12-31T23:30:05.0070000Z").unwrap().system_time(0);
        assert_eq!(Now { utc, offset_minutes: 60 }.names(), ("2027-01".into(), "20270101_003005_007".into()));
    }
}
