//! Dates in UTC, for signatures and names.

use std::time::{SystemTime, UNIX_EPOCH};

const TICKS_BEFORE_1970: i128 = 621_355_968_000_000_000;

pub(crate) struct Utc {
    /// 20260430
    pub date: String,
    /// 141503
    pub time: String,
    /// 2026-04-30T14:15:03.0000000+00:00
    pub iso: String,
}

/// Tenths of a microsecond since the year 1, as .NET counts them.
pub(crate) fn ticks(time: SystemTime) -> i128 {
    TICKS_BEFORE_1970
        + match time.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_nanos() as i128 / 100,
            Err(before) => -(before.duration().as_nanos() as i128) / 100,
        }
}

pub(crate) fn utc(time: SystemTime) -> Utc {
    let ticks = ticks(time) - TICKS_BEFORE_1970;
    let (seconds, fraction) = (ticks.div_euclid(10_000_000) as i64, ticks.rem_euclid(10_000_000));
    let (days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (hour, minute, second) = (second / 3600, second / 60 % 60, second % 60);

    // Howard Hinnant's days_from_civil, backwards. Years start in March, so the leap day is the last.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    Utc {
        date: format!("{year:04}{month:02}{day:02}"),
        time: format!("{hour:02}{minute:02}{second:02}"),
        iso: format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{fraction:07}+00:00"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dates() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00.0000000+00:00"),
            (951_782_399, "2000-02-28T23:59:59.0000000+00:00"),
            (951_782_400, "2000-02-29T00:00:00.0000000+00:00"),
            (1_369_353_600, "2013-05-24T00:00:00.0000000+00:00"),
            (1_798_761_599, "2026-12-31T23:59:59.0000000+00:00"),
        ] {
            assert_eq!(utc(UNIX_EPOCH + Duration::from_secs(seconds)).iso, expected);
        }
        let time = UNIX_EPOCH + Duration::from_nanos(1_369_353_661_123_456_700);
        let utc = utc(time);
        assert_eq!((utc.date.as_str(), utc.time.as_str()), ("20130524", "000101"));
        assert!(utc.iso.ends_with(".1234567+00:00"));
        assert_eq!(ticks(UNIX_EPOCH + Duration::from_secs(1)), 621_355_968_010_000_000);
    }
}
