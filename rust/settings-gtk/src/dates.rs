//! Dates in every language of OddSnap, for History and for the recent captures.

use gtk4::glib;
use oddsnap_gallery::Dates;
use oddsnap_history::{Clock, Moment, Now};
use std::ffi::CString;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct SystemDates;

/// 1970 in ticks since the year 1.
const EPOCH: i64 = 621_355_968_000_000_000;

/// How far the clock here is ahead of UTC at a moment. Summer time is another one than winter time.
fn offset(utc_ticks: i64) -> i32 {
    let there = glib::DateTime::from_unix_utc((utc_ticks - EPOCH).div_euclid(10_000_000)).and_then(|time| time.to_local());
    there.map_or(0, |time| time.utc_offset().as_minutes() as i32)
}

/// Where most of those live who speak it. The dates of Linux need a country.
fn country(language: &str) -> &'static str {
    match language {
        "en" => "en_US",
        "ar" => "ar_AE",
        "bg" => "bg_BG",
        "ca" => "ca_ES",
        "zh-Hans" => "zh_CN",
        "zh-Hant" => "zh_TW",
        "hr" => "hr_HR",
        "cs" => "cs_CZ",
        "da" => "da_DK",
        "nl" => "nl_NL",
        "et" => "et_EE",
        "fi" => "fi_FI",
        "fr" => "fr_FR",
        "de" => "de_DE",
        "el" => "el_GR",
        "he" => "he_IL",
        "hi" => "hi_IN",
        "hu" => "hu_HU",
        "id" => "id_ID",
        "it" => "it_IT",
        "ja" => "ja_JP",
        "ko" => "ko_KR",
        "lv" => "lv_LV",
        "lt" => "lt_LT",
        "ms" => "ms_MY",
        "nb" => "nb_NO",
        "pl" => "pl_PL",
        "pt-BR" => "pt_BR",
        "pt-PT" => "pt_PT",
        "ro" => "ro_RO",
        "ru" => "ru_RU",
        "sr-Latn" => "sr_RS@latin",
        "sk" => "sk_SK",
        "sl" => "sl_SI",
        "es" => "es_ES",
        "sv" => "sv_SE",
        "th" => "th_TH",
        "tr" => "tr_TR",
        "uk" => "uk_UA",
        "vi" => "vi_VN",
        _ => "",
    }
}

/// The names that a language can have here: first with the country of the user, when it is their language too.
fn names(language: &str, own: Option<&str>) -> Vec<String> {
    let usual = country(language);
    let start = usual.split('_').next().unwrap_or_default();
    // Chinese and Portuguese are other languages in another country.
    let is_fixed = language.contains('-');
    let own = own.filter(|own| !is_fixed && own.split(['_', '.', '@']).next() == Some(start)).map(str::to_owned);
    let (place, kind) = usual.split_once('@').map_or((usual, String::new()), |(place, kind)| (place, format!("@{kind}")));
    own.into_iter().chain([format!("{place}.UTF-8{kind}"), format!("{place}.utf8{kind}")]).collect()
}

/// A language that this system has.
struct Language(libc::locale_t);

impl Language {
    fn new(language: &str) -> Option<Self> {
        let own = ["LC_ALL", "LC_TIME", "LANG"].into_iter().find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
        names(language, own.as_deref()).into_iter().find_map(|name| {
            let name = CString::new(name).ok()?;
            // SAFETY: the name lives until the call is done, and there is nothing to change.
            let made = unsafe { libc::newlocale(libc::LC_TIME_MASK | libc::LC_CTYPE_MASK, name.as_ptr(), std::ptr::null_mut()) };
            // Not `then_some`: that would make one of nothing, and freeing it ends the program.
            (!made.is_null()).then(|| Self(made))
        })
    }

    fn write(&self, picture: &str, at: &Clock) -> Option<String> {
        let picture = CString::new(picture).ok()?;
        let mut text = [0u8; 256];
        // SAFETY: a time of only zeros is a good one, and the length of the text is the real one.
        let length = unsafe {
            let mut time: libc::tm = std::mem::zeroed();
            time.tm_year = at.year - 1900;
            time.tm_mon = at.month as i32 - 1;
            time.tm_mday = at.day as i32;
            time.tm_hour = at.hour as i32;
            time.tm_min = at.minute as i32;
            // The first day of the year 1 was a Monday.
            time.tm_wday = (at.day_number + 1).rem_euclid(7) as i32;
            libc::strftime_l(text.as_mut_ptr().cast(), text.len(), picture.as_ptr(), &time, self.0)
        };
        let text = std::str::from_utf8(&text[..length]).ok()?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

impl Drop for Language {
    fn drop(&mut self) {
        // SAFETY: it was made here, and nothing uses it any more.
        unsafe { libc::freelocale(self.0) };
    }
}

/// Without the words of its language, which would be a mix with English.
fn numbers(day: &Clock) -> String {
    format!("{:04}-{:02}-{:02}", day.year, day.month, day.day)
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn month(day: &Clock, language: &str, is_short: bool) -> Option<String> {
    // Every system has English, but not always under its name.
    if language == "en" {
        let name = MONTHS.get(day.month as usize - 1)?;
        return Some(if is_short { &name[..3] } else { name }.to_owned());
    }
    Language::new(language)?.write(if is_short { "%b" } else { "%B" }, day)
}

impl Dates for SystemDates {
    fn now(&self) -> Now {
        let now = Now { utc: SystemTime::now(), offset_minutes: 0 };
        let ticks = now.utc.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64 * 10_000_000);
        Now { offset_minutes: offset(EPOCH + ticks), ..now }
    }

    fn clock(&self, moment: Moment) -> Clock {
        moment.on_clock(offset(moment.utc_ticks(self.now().offset_minutes)))
    }

    fn long_day(&self, day: &Clock, language: &str) -> String {
        // Thailand counts from the Buddha, in .NET too.
        let year = if language == "th" { day.year + 543 } else { day.year };
        month(day, language, false).map_or_else(|| numbers(day), |month| format!("{month} {}, {year}", day.day))
    }

    fn short_day(&self, day: &Clock, language: &str) -> String {
        month(day, language, true).map_or_else(|| numbers(day), |month| format!("{month} {}", day.day))
    }

    fn day_and_time(&self, at: &Clock, language: &str) -> String {
        let made = Language::new(language);
        let write = |picture: &str| made.as_ref().and_then(|language| language.write(picture, at));
        // Whether it counts to 12 or to 24, asked with an hour that shows it.
        let evening = Clock { hour: 18, ..*at };
        let is_long = made.as_ref().and_then(|language| language.write("%X", &evening)).is_none_or(|time| time.contains("18"));
        let time = if is_long { None } else { write("%I:%M %p") };
        let time = time.unwrap_or_else(|| format!("{:02}:{:02}", at.hour, at.minute));
        format!("{} {time}", write("%x").unwrap_or_else(|| numbers(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_a_country_and_its_dates() {
        let day = Clock { year: 2026, month: 7, day: 30, hour: 18, minute: 45, day_number: 739_826 };
        assert_eq!((SystemDates.long_day(&day, "en"), SystemDates.short_day(&day, "en")), ("July 30, 2026".into(), "Jul 30".into()));
        for language in &oddsnap_languages::LANGUAGES {
            assert!(!country(language.code).is_empty(), "{}", language.code);
            let texts = [SystemDates.long_day(&day, language.code), SystemDates.short_day(&day, language.code), SystemDates.day_and_time(&day, language.code)];
            assert!(texts.iter().all(|text| text.len() > 3), "{}: {texts:?}", language.code);
        }
    }

    #[test]
    fn the_country_of_the_user_comes_first() {
        assert_eq!(names("de", Some("de_AT.UTF-8"))[0], "de_AT.UTF-8");
        assert_eq!(names("de", Some("fr_FR.UTF-8")), ["de_DE.UTF-8", "de_DE.utf8"]);
        assert_eq!(names("pt-BR", Some("pt_PT.UTF-8"))[0], "pt_BR.UTF-8");
        assert_eq!(names("sr-Latn", None)[0], "sr_RS.UTF-8@latin");
    }

    #[test]
    fn a_clock_agrees_with_itself() {
        let now = SystemDates.now();
        assert_eq!(SystemDates.clock(now.moment()), now.moment().on_clock(now.offset_minutes));
        assert!(now.offset_minutes % 15 == 0 && now.offset_minutes.abs() <= 14 * 60);
    }
}
