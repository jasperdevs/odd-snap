//! The free hosts that need no setup. When one doesn't work, the next gets the file.

use crate::destination::Destination;
use crate::request::{upload_seconds, Outcome, Stop};
use crate::text::{blank, clean_error, format, Translate};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const FREE: [Destination; 5] =
    [Destination::Litterbox, Destination::TmpFiles, Destination::Uguu, Destination::Gofile, Destination::Catbox];

const FOR_GOOGLE_LENS: [Destination; 7] = [
    Destination::Litterbox,
    Destination::TmpFiles,
    Destination::Uguu,
    Destination::Gofile,
    Destination::ImgBb,
    Destination::Imgur,
    Destination::Catbox,
];

const REMEMBERED: Duration = Duration::from_secs(10 * 60);

/// Remembers which hosts just failed, so that the next upload doesn't wait for them again.
#[derive(Default)]
pub struct FailedHosts(Mutex<HashMap<Destination, Instant>>);

impl FailedHosts {
    /// The same hosts in the same order, but those that just failed come last.
    fn put_last(&self, hosts: &[Destination], now: Instant) -> Vec<Destination> {
        let failed = self.0.lock().unwrap();
        let mut hosts = hosts.to_vec();
        hosts.sort_by_key(|host| failed.get(host).is_some_and(|at| now.saturating_duration_since(*at) < REMEMBERED));
        hosts
    }

    /// Only called when a host worked. If all of them fail, it is the connection and not the hosts.
    fn remember(&self, failed: &[Destination], worked: Destination, now: Instant) {
        let mut all = self.0.lock().unwrap();
        all.extend(failed.iter().map(|host| (*host, now)));
        all.remove(&worked);
    }
}

pub(crate) struct Round {
    hosts: Vec<Destination>,
    seconds_for_one: u64,
    seconds_for_all: u64,
    too_long: &'static str,
    clean_errors: bool,
}

impl Round {
    pub fn free(bytes: u64) -> Self {
        Self {
            hosts: FREE.to_vec(),
            seconds_for_one: upload_seconds(25, bytes),
            seconds_for_all: upload_seconds(90, bytes * 2),
            too_long: "Temp Hosts timed out after {0} seconds. Check your connection or choose a specific upload destination in Settings -> Uploads.",
            clean_errors: false,
        }
    }

    /// Google Lens needs an address of the image itself, which not every host gives. Someone waits for it, so it is quick.
    pub fn google_lens(chosen: Destination) -> Self {
        let mut hosts = Vec::new();
        if !matches!(chosen, Destination::None | Destination::AiChat | Destination::TempHosts | Destination::FileIo) {
            hosts.push(chosen);
        }
        hosts.extend(FOR_GOOGLE_LENS.into_iter().filter(|host| *host != chosen));
        Self {
            hosts,
            seconds_for_one: 18,
            seconds_for_all: 60,
            too_long: "Google Lens upload timed out after {0} seconds. Check your connection or choose another Lens upload destination in Settings -> Uploads.",
            clean_errors: true,
        }
    }

    pub fn run(
        &self,
        memory: &FailedHosts,
        clock: &dyn Fn() -> Instant,
        stop: &Stop,
        translate: &Translate,
        upload: &mut dyn FnMut(Destination, &Stop) -> Outcome,
    ) -> Outcome {
        let end = clock() + Duration::from_secs(self.seconds_for_all);
        let too_long = || format(translate, self.too_long, &[&self.seconds_for_all.to_string()]);
        let mut errors = Vec::new();
        let mut failed = Vec::new();
        for host in memory.put_last(&self.hosts, clock()) {
            if clock() >= end {
                errors.push(too_long());
                break;
            }
            let end_of_host = end.min(clock() + Duration::from_secs(self.seconds_for_one));
            let outcome = upload(host, &stop.until(end_of_host));
            if stop.is_over_at(clock()) {
                return Outcome::error("Upload canceled.");
            }
            if outcome.success && !blank(&outcome.url) {
                memory.remember(&failed, host, clock());
                let provider_name = if blank(&outcome.provider_name) { host.name().to_owned() } else { outcome.provider_name };
                return Outcome { provider_name, ..outcome };
            }

            let timed_out = clock() >= end_of_host;
            if timed_out || outcome.host_failed {
                failed.push(host);
            }
            if clock() >= end {
                errors.push(too_long());
                break;
            }
            errors.push(if timed_out {
                format(translate, "{0}: timed out after {1} seconds.", &[host.name(), &self.seconds_for_one.to_string()])
            } else {
                let error = if self.clean_errors { clean_error(&outcome.error) } else { outcome.error };
                format!("{}: {error}", host.name())
            });
        }
        Outcome::error(errors.join(" | "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::english;
    use std::cell::Cell;
    use Destination::{Catbox, GitHub, Gofile, Litterbox, TmpFiles, Uguu};

    struct Test {
        memory: FailedHosts,
        now: Cell<Instant>,
    }

    impl Test {
        fn new() -> Self {
            Self { memory: FailedHosts::default(), now: Cell::new(Instant::now()) }
        }

        fn pass(&self, seconds: u64) {
            self.now.set(self.now.get() + Duration::from_secs(seconds));
        }

        fn run(&self, round: &Round, host: impl Fn(Destination) -> Outcome) -> (Vec<Destination>, Outcome) {
            let mut asked = Vec::new();
            let outcome = round.run(&self.memory, &|| self.now.get(), &Stop::default(), &english, &mut |to, _| {
                asked.push(to);
                host(to)
            });
            (asked, outcome)
        }

        fn asked(&self, host: impl Fn(Destination) -> Outcome) -> Vec<Destination> {
            self.run(&Round::free(200_000), host).0
        }
    }

    fn worked() -> Outcome {
        Outcome::link("https://example.com/a.png")
    }

    fn down() -> Outcome {
        Outcome { host_failed: true, ..Outcome::error("down") }
    }

    fn first_is_down(host: Destination) -> Outcome {
        if host == Litterbox {
            down()
        } else {
            worked()
        }
    }

    #[test]
    fn a_host_that_is_down_is_asked_once_in_ten_minutes() {
        let test = Test::new();
        assert_eq!(test.asked(first_is_down), [Litterbox, TmpFiles]);
        for _ in 0..5 {
            assert_eq!(test.asked(first_is_down), [TmpFiles]);
        }
        test.pass(10 * 60);
        assert_eq!(test.asked(|_| worked()), [Litterbox]);
    }

    #[test]
    fn a_host_that_failed_is_still_asked_when_the_others_fail() {
        let test = Test::new();
        test.asked(first_is_down);
        let asked = test.asked(|host| if host == Litterbox { worked() } else { down() });
        assert_eq!(asked, [TmpFiles, Uguu, Gofile, Catbox, Litterbox]);
        assert_eq!(test.asked(|_| worked()), [Litterbox]);
    }

    #[test]
    fn without_a_connection_the_order_stays() {
        let test = Test::new();
        assert_eq!(test.asked(|_| down()).len(), 5);
        assert_eq!(test.asked(|_| worked()), [Litterbox]);
    }

    #[test]
    fn a_refused_file_does_not_count_against_the_host() {
        let test = Test::new();
        assert_eq!(test.asked(|host| if host == Litterbox { Outcome::error("no") } else { worked() }).len(), 2);
        assert_eq!(test.asked(|_| worked()), [Litterbox]);
    }

    #[test]
    fn a_canceled_upload_asks_no_other_host() {
        let test = Test::new();
        let stop = Stop::default();
        let mut asked = 0;
        let outcome = Round::free(1).run(&test.memory, &|| test.now.get(), &stop, &english, &mut |_, _| {
            asked += 1;
            stop.cancel();
            Outcome::error("Upload canceled.")
        });
        assert_eq!((asked, outcome.error.as_str()), (1, "Upload canceled."));
        assert_eq!(test.asked(|_| worked()), [Litterbox]);
    }

    #[test]
    fn slow_hosts_are_given_up() {
        let test = Test::new();
        let (_, outcome) = test.run(&Round::free(200_000), |host| {
            if host == Litterbox {
                test.pass(28);
                return Outcome::error("Upload canceled.");
            }
            worked()
        });
        assert_eq!((outcome.url.as_str(), outcome.provider_name.as_str()), ("https://example.com/a.png", "tmpfiles.org"));
        assert_eq!(test.asked(|_| worked()), [TmpFiles]);

        let test = Test::new();
        let (asked, outcome) = test.run(&Round::free(200_000), |_| {
            test.pass(28);
            Outcome::default()
        });
        assert_eq!(asked.len(), 4);
        assert!(outcome.error.starts_with("Litterbox: timed out after 28 seconds. | tmpfiles.org: timed out"));
        assert!(outcome.error.contains(" | Temp Hosts timed out after 96 seconds."));
    }

    #[test]
    fn google_lens_starts_with_the_chosen_host() {
        assert_eq!(Round::google_lens(GitHub).hosts[..2], [GitHub, Litterbox]);
        assert_eq!(Round::google_lens(Catbox).hosts[..2], [Catbox, Litterbox]);
        assert_eq!(Round::google_lens(Catbox).hosts.len(), 7);
        for page in [Destination::TempHosts, Destination::FileIo, Destination::None] {
            assert_eq!(Round::google_lens(page).hosts, FOR_GOOGLE_LENS);
        }
        let (_, outcome) = Test::new().run(&Round::google_lens(GitHub), |_| Outcome::error("<html><title>Busy</title></html>"));
        assert!(outcome.error.starts_with("GitHub: Busy | Litterbox: Busy"));
    }
}
