//! With a pretend system: nothing is heard.

use crate::queue::Queue;
use crate::sound::RATE;
use crate::wave::{Wave, BARS, BAR_WIDTH, TALLEST};
use crate::*;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const PATIENCE: Duration = Duration::from_secs(20);

fn every_sound() -> impl Iterator<Item = (Pack, Event, u8)> {
    let events = || Event::ALL.map(|event| (event, 0)).into_iter().chain((1..5).map(|take| (Event::Capture, take)));
    Pack::ALL.into_iter().flat_map(move |pack| events().map(move |(event, take)| (pack, event, take)))
}

fn loudest(samples: &[i16]) -> i32 {
    samples.iter().map(|sample| i32::from(*sample).abs()).max().unwrap_or(0)
}

/// In decibels, over all of it.
fn loudness(sound: &Sound) -> f64 {
    10.0 * sound.samples.iter().map(|sample| (f64::from(*sample) / 32768.0).powi(2)).sum::<f64>().log10()
}

/// How many decibels lie between the quietest and the loudest.
fn apart(levels: &[f64]) -> f64 {
    levels.iter().copied().fold(f64::MIN, f64::max) - levels.iter().copied().fold(f64::MAX, f64::min)
}

fn sound(name: i16) -> Sound {
    Sound { rate: RATE, channels: 1, samples: vec![name; 10] }
}

// Making sounds

#[test]
fn sounds_are_those_of_the_csharp_app() {
    // For each sound its length and 64 samples from all over it. On this PC all samples were the same. Other systems
    // calculate a sine a hair differently.
    let mut theirs = include_bytes!("../tests/from-csharp.bin").as_slice();
    for (pack, event, take) in every_sound() {
        let ours = render(pack, event, take).samples;
        let (length, rest) = theirs.split_at(4);
        assert_eq!(ours.len(), u32::from_le_bytes(length.try_into().unwrap()) as usize, "{pack:?} {event:?}");
        let (samples, rest) = rest.split_at(128);
        for (i, two) in samples.chunks_exact(2).enumerate() {
            let (ours, theirs) = (i32::from(ours[i * 997 % ours.len()]), i32::from(i16::from_le_bytes([two[0], two[1]])));
            assert!((ours - theirs).abs() <= 2, "{pack:?} {event:?} {take}: {ours} instead of {theirs}");
        }
        theirs = rest;
    }
    assert!(theirs.is_empty());
}

#[test]
fn sounds_start_at_once_fade_out_and_are_about_as_loud_as_each_other() {
    for pack in Pack::ALL {
        let mut levels = Vec::new();
        for event in Event::ALL {
            let sound = render(pack, event, 0);
            let peak = loudest(&sound.samples);
            assert!((1500..i32::from(i16::MAX)).contains(&peak), "{pack:?} {event:?}: {peak}");
            assert!((20..600).contains(&sound.length().as_millis()));
            let start = sound.samples.iter().position(|sample| i32::from(*sample).abs() * 20 > peak).unwrap();
            assert!(start < 2 * RATE as usize * 3 / 1000, "{pack:?} {event:?} starts late");
            assert!(loudest(&sound.samples[sound.samples.len() - 400..]) * 100 < peak, "{pack:?} {event:?} is cut off");
            if !matches!(event, Event::UploadStart | Event::Capture) {
                levels.push(loudness(&sound));
            }
        }
        assert!(apart(&levels) < 6.0, "{pack:?}: {levels:?}");
    }
}

#[test]
fn a_recording_does_not_hear_its_own_start() {
    for pack in Pack::ALL {
        let start = render(pack, Event::RecordStart, 0);
        assert!(start.length() < Duration::from_millis(260), "{pack:?}");
        assert_ne!(start, render(pack, Event::RecordStop, 0));
    }
}

#[test]
fn captures_in_a_row_are_almost_the_same() {
    for pack in Pack::ALL {
        let takes: Vec<Sound> = (0..5).map(|take| render(pack, Event::Capture, take)).collect();
        for (i, take) in takes.iter().enumerate() {
            assert!(!takes[..i].contains(take), "{pack:?} {i}");
        }
        assert!(apart(&takes.iter().map(loudness).collect::<Vec<_>>()) < 2.0, "{pack:?}");
    }
}

#[test]
fn packs_have_the_numbers_of_the_settings_file() {
    assert_eq!((Pack::of(3), Pack::of(8)), (Pack::Shutter, Pack::Custom));
    assert_eq!((Pack::of(9), Pack::of(-1)), (Pack::Default, Pack::Default));
}

// One sound

#[test]
fn volume_makes_a_sound_quieter_and_keeps_its_length() {
    let whole = Arc::new(render(Pack::Default, Event::Capture, 0));
    let half = whole.clone().at_volume(50);
    assert!(Arc::ptr_eq(&whole, &whole.clone().at_volume(100)));
    assert_eq!(whole.length(), half.length());
    // About half as loud to ears.
    let share = f64::from(loudest(&half.samples)) / f64::from(loudest(&whole.samples));
    assert!((0.24..0.26).contains(&share), "{share}");
    assert_eq!(loudest(&whole.at_volume(0).samples), 0);
}

#[test]
fn levels_show_how_loud_each_part_is() {
    let sound = Sound { rate: RATE, channels: 2, samples: vec![0, 0, 100, -200, 50, 0, i16::MIN, 0] };
    let levels = sound.levels(4);
    assert_eq!((levels[0], levels[3]), (0.0, 1.0));
    assert!((levels[1] - (200.0f64 / 32768.0).powf(0.7)).abs() < 1e-12);
    let nothing = Sound { samples: vec![], ..sound };
    assert_eq!(nothing.levels(3), [0.0; 3]);
    // More parts than samples.
    assert_eq!(self::sound(5).levels(24).len(), 24);
}

#[test]
fn wav_files_come_back_as_they_were() {
    let sound = Sound { rate: 48_000, channels: 2, samples: vec![1, -2, i16::MAX, i16::MIN] };
    let file = sound.to_wav();
    assert_eq!(Sound::from_wav(&file).unwrap(), sound);

    // Something else before the samples, of an odd length, and a part that says it is longer than the file.
    let mut other = file[..36].to_vec();
    other.extend(b"LIST\x03\0\0\0abc\0data\xFF\xFF\xFF\xFF\x07\0\x08\0\x09");
    assert_eq!(Sound::from_wav(&other).unwrap().samples, [7, 8]);
}

#[test]
fn damaged_wav_files_give_an_error() {
    let file = sound(1).to_wav();
    for end in 0..44 {
        assert!(Sound::from_wav(&file[..end]).is_err(), "{end}");
    }
    for (at, value) in [(20, 3), (22, 6), (22, 0), (34, 24), (0, b'x')] {
        let mut bad = file.clone();
        bad[at] = value;
        assert!(Sound::from_wav(&bad).is_err(), "{at} {value}");
    }
}

// The queue

#[test]
fn closing_stops_a_long_sound_and_forgets_the_rest() {
    let (started, starts) = channel();
    let queue = Queue::new(move |name, stop| {
        started.send(name).unwrap();
        while !stop() {
            std::thread::yield_now();
        }
    });
    queue.add(1, true);
    assert_eq!(starts.recv_timeout(PATIENCE), Ok(1));
    queue.add(2, false);
    queue.add(3, false);
    assert!(queue.close(PATIENCE));
    queue.add(4, false);
    assert!(starts.try_recv().is_err());
}

#[test]
fn a_sound_that_will_not_stop_does_not_hold_up_closing() {
    let (go_on, wait) = channel::<()>();
    let (started, starts) = channel();
    let queue = Queue::new(move |_: u8, stop| {
        started.send(()).unwrap();
        wait.recv_timeout(PATIENCE).unwrap();
        assert!(stop());
    });
    queue.add(1, false);
    starts.recv_timeout(PATIENCE).unwrap();
    assert!(!queue.close(Duration::from_millis(50)));
    go_on.send(()).unwrap();
    assert!(queue.close(PATIENCE));
}

#[test]
fn a_waiting_sound_takes_over_unless_this_one_is_the_users_own() {
    for to_the_end in [false, true] {
        let (go_on, wait) = channel::<()>();
        let (said, says) = channel();
        let queue = Queue::new(move |name: u8, stop| {
            said.send((name, stop())).unwrap();
            if name == 1 {
                wait.recv_timeout(PATIENCE).unwrap();
                said.send((name, stop())).unwrap();
            }
        });
        queue.add(1, to_the_end);
        assert_eq!(says.recv_timeout(PATIENCE), Ok((1, false)));
        queue.add(2, false);
        go_on.send(()).unwrap();
        assert_eq!(says.recv_timeout(PATIENCE), Ok((1, !to_the_end)));
        assert_eq!(says.recv_timeout(PATIENCE), Ok((2, false)));
    }
}

#[test]
fn at_most_eight_wait() {
    let (go_on, wait) = channel::<()>();
    let (started, starts) = channel();
    let queue = Queue::new(move |name: u8, _| {
        started.send(name).unwrap();
        wait.recv_timeout(PATIENCE).unwrap();
    });
    queue.add(0, false);
    assert_eq!(starts.recv_timeout(PATIENCE), Ok(0));
    (1..=12).for_each(|name| queue.add(name, false));
    (0..9).for_each(|_| go_on.send(()).unwrap());
    assert_eq!((0..8).map(|_| starts.recv_timeout(PATIENCE).unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(queue.close(PATIENCE));
    assert!(starts.try_recv().is_err());
}

// All of it

/// Tells what it plays, and ends a sound when it is told to, or when it has to.
struct Pretend {
    played: Sender<Sound>,
    end: Mutex<Receiver<()>>,
    /// Says how a sound ended: by itself or not.
    ended: Sender<bool>,
    /// Answers for a file by its name.
    files: fn(&Path) -> Result<Sound>,
}

struct Test {
    sounds: Sounds,
    played: Receiver<Sound>,
    end: Sender<()>,
    ended: Receiver<bool>,
    log: Receiver<String>,
}

impl System for Pretend {
    fn play(&self, sound: &Sound, enough: &dyn Fn(Duration) -> bool) -> Result<()> {
        assert!(!enough(Duration::ZERO));
        self.played.send(sound.clone()).unwrap();
        let end = self.end.lock().unwrap();
        loop {
            if end.try_recv().is_ok() {
                self.ended.send(true).unwrap();
                return if sound.samples.is_empty() { Err(Error::new("Broken.")) } else { Ok(()) };
            }
            if enough(Duration::from_millis(181)) {
                self.ended.send(false).unwrap();
                return Ok(());
            }
            std::thread::yield_now();
        }
    }

    fn read(&self, path: &Path, longest: Duration) -> Result<Sound> {
        assert_eq!(longest, own::LONGEST);
        (self.files)(path)
    }
}

fn files(path: &Path) -> Result<Sound> {
    match path.to_str().unwrap() {
        "good.mp3" => Ok(sound(7)),
        "slow.mp3" => {
            std::thread::sleep(Duration::from_millis(150));
            Ok(sound(8))
        }
        "long.mp3" => Ok(Sound { rate: 1000, channels: 2, samples: vec![1; 20_001] }),
        "empty.mp3" => Ok(Sound { samples: vec![], ..sound(0) }),
        _ => Err(Error::new("Not audio.")),
    }
}

fn test() -> Test {
    let ((played, plays), (end, ends), (ended, was_ended), (log, logs)) = (channel(), channel(), channel(), channel());
    let system = Pretend { played, end: Mutex::new(ends), ended, files };
    let log = Mutex::new(log);
    let log = move |text: &str| drop(log.lock().unwrap().send(text.to_owned()));
    Test { sounds: Sounds::new(system, log), played: plays, end, ended: was_ended, log: logs }
}

impl Test {
    fn next(&self) -> Sound {
        self.played.recv_timeout(PATIENCE).unwrap()
    }

    fn end(&self) {
        self.end.send(()).unwrap();
        assert!(self.ended.recv_timeout(PATIENCE).unwrap());
    }

    /// Asks until the own sound is there, or not there anymore.
    fn wait_for_own(&self, name: Option<i16>) {
        let until = std::time::Instant::now() + PATIENCE;
        loop {
            self.sounds.play(Event::Capture);
            let is = self.next();
            self.end();
            if name.map_or(is.channels == 2, |name| is == sound(name)) {
                return;
            }
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn each_event_has_its_sound_and_captures_take_turns() {
    let test = test();
    test.sounds.set_pack(Pack::Pop);
    for event in Event::ALL {
        test.sounds.play(event);
        assert_eq!(test.next(), render(Pack::Pop, event, 0));
        test.end();
    }
    // The first capture is above, and choosing the same pack again changes nothing.
    test.sounds.set_pack(Pack::Pop);
    for take in [1, 2, 3, 4, 0, 1] {
        test.sounds.play(Event::Capture);
        assert_eq!(test.next(), render(Pack::Pop, Event::Capture, take));
        test.end();
    }
}

#[test]
fn a_newer_sound_takes_over_and_gets_the_newest_volume() {
    let test = test();
    test.sounds.play(Event::Error);
    test.next();
    test.sounds.play(Event::Color);
    test.sounds.set_volume(150);
    test.sounds.set_volume(-3);
    assert_eq!(test.ended.recv_timeout(PATIENCE), Ok(false));
    assert_eq!(loudest(&test.next().samples), 0);
}

#[test]
fn muting_leaves_only_the_preview() {
    let test = test();
    test.sounds.set_muted(true);
    test.sounds.play(Event::Error);
    test.sounds.play(Event::Capture);
    test.sounds.preview(Arc::new(sound(3)));
    assert_eq!(test.next(), sound(3));
}

#[test]
fn nothing_is_heard_while_desktop_sound_is_recorded() {
    let test = test();
    test.sounds.play(Event::Capture);
    test.next();
    test.sounds.play(Event::Color);
    let held = test.sounds.hold();
    // Stops what plays at once.
    assert_eq!(test.ended.recv_timeout(PATIENCE), Ok(false));
    let second = test.sounds.hold();
    drop(held);
    test.sounds.play(Event::RecordStart);
    test.sounds.preview(Arc::new(sound(3)));
    std::thread::sleep(Duration::from_millis(50));
    assert!(test.played.try_recv().is_err());
    drop(second);
    test.sounds.play(Event::RecordStop);
    assert_eq!(test.next(), render(Pack::Default, Event::RecordStop, 0));
}

#[test]
fn the_users_own_sound_is_only_for_captures_and_not_cut_short() {
    let test = test();
    test.sounds.set_own_sound("good.mp3");
    test.sounds.set_pack(Pack::Custom);
    test.wait_for_own(Some(7));
    test.sounds.play(Event::Capture);
    assert_eq!(test.next(), sound(7));
    test.sounds.play(Event::Color);
    std::thread::sleep(Duration::from_millis(50));
    assert!(test.ended.try_recv().is_err());
    test.end();
    assert_eq!(test.next(), render(Pack::Default, Event::Color, 0));
    test.end();

    // Another pack does not use it, and without a file or with a bad one the pack is heard.
    test.sounds.set_pack(Pack::Click);
    test.sounds.play(Event::Capture);
    assert_eq!(test.next(), render(Pack::Click, Event::Capture, 0));
    test.end();
    test.sounds.set_pack(Pack::Custom);
    test.wait_for_own(Some(7));
    test.sounds.set_own_sound("bad.mp3");
    assert_eq!(test.log.recv_timeout(PATIENCE).unwrap(), "Could not load the custom capture sound bad.mp3. Not audio.");
    test.wait_for_own(None);
    test.sounds.set_own_sound("good.mp3");
    test.wait_for_own(Some(7));
    test.sounds.set_own_sound(" ");
    test.wait_for_own(None);
}

#[test]
fn a_slow_file_does_not_replace_a_newer_one() {
    let test = test();
    test.sounds.set_pack(Pack::Custom);
    test.sounds.set_own_sound("slow.mp3");
    test.sounds.set_own_sound("good.mp3");
    test.wait_for_own(Some(7));
    std::thread::sleep(Duration::from_millis(250));
    test.wait_for_own(Some(7));
}

#[test]
fn a_sound_that_fails_is_skipped() {
    let test = test();
    test.sounds.preview(Arc::new(Sound { samples: vec![], ..sound(0) }));
    test.next();
    test.end();
    assert_eq!(test.log.recv_timeout(PATIENCE).unwrap(), "Failed to play a queued OddSnap sound. Broken.");
    test.sounds.play(Event::Text);
    assert_eq!(test.next(), render(Pack::Default, Event::Text, 0));
}

#[test]
fn the_settings_get_the_capture_sound_of_the_pack_or_the_file() {
    let test = test();
    let shown = |path: &str| {
        let (told, tells) = channel();
        test.sounds.show_capture(path, move |sound| told.send(sound).unwrap());
        tells.recv_timeout(PATIENCE).unwrap()
    };
    test.sounds.set_pack(Pack::Soft);
    assert_eq!(*shown("good.mp3"), render(Pack::Soft, Event::Capture, 0));
    test.sounds.set_pack(Pack::Custom);
    assert_eq!(*shown("good.mp3"), sound(7));
    assert_eq!(*shown(""), render(Pack::Custom, Event::Capture, 0));
    assert!(test.log.try_recv().is_err());
    assert_eq!(*shown("bad.mp3"), render(Pack::Custom, Event::Capture, 0));
    assert_eq!(test.log.recv_timeout(PATIENCE).unwrap(), "Could not read bad.mp3. Not audio.");

    // Only the last one answers.
    let (told, tells) = channel();
    let first = told.clone();
    test.sounds.show_capture("slow.mp3", move |sound| first.send(sound).unwrap());
    test.sounds.show_capture("good.mp3", move |sound| told.send(sound).unwrap());
    assert_eq!(tells.iter().map(|sound| sound.samples[0]).collect::<Vec<_>>(), [7]);
}

#[test]
fn files_are_checked_and_cut() {
    let test = test();
    let checked = |path: &str| {
        let (told, tells) = channel();
        test.sounds.check_file(path, move |sound| told.send(sound).unwrap());
        tells.recv_timeout(PATIENCE).unwrap()
    };
    let long = checked("long.mp3").unwrap();
    assert_eq!((long.samples.len(), long.length()), (10_000, own::LONGEST));
    assert_eq!(checked("empty.mp3"), Err(Error::new("The audio file has no sound.")));
    assert!(checked("bad.mp3").is_err());
}

#[test]
fn the_page_shows_the_name_of_the_file() {
    assert_eq!(own::shown_name(Pack::Custom, "/home/me/my sound.mp3"), Some("my sound.mp3"));
    assert_eq!(own::shown_name(Pack::Custom, " "), None);
    assert_eq!(own::shown_name(Pack::Soft, "/a.mp3"), None);
    assert!(own::needs_file(Pack::Custom, "") && !own::needs_file(Pack::Custom, "a.mp3") && !own::needs_file(Pack::Pop, ""));
    #[cfg(windows)]
    assert_eq!(own::shown_name(Pack::Custom, r"C:\Music\my sound.mp3"), Some("my sound.mp3"));
}

#[test]
fn texts_are_those_the_translations_know() {
    let texts = include_str!("../../../src/OddSnap/Localization/de.json");
    for text in [own::CHOOSE, own::NOT_SUPPORTED, own::TRY_ANOTHER, own::DESCRIPTION] {
        assert!(texts.contains(&format!("\"{text}\":")), "{text}");
    }
}

// The picture

#[test]
fn bars_move_to_a_new_sound_and_light_up_from_the_left() {
    let mut wave = Wave::default();
    let sound = Sound { rate: 1000, channels: 1, samples: (0..2400).map(|i| if i < 1200 { 1000 } else { 0 }).collect() };
    wave.show(&sound, None);
    let heights = |bars: [wave::Bar; BARS]| (bars[0].height, bars[BARS - 1].height);
    assert_eq!(heights(wave.bars(Some(Duration::ZERO), None)), (BAR_WIDTH, BAR_WIDTH));
    let half = wave.bars(Some(Duration::from_millis(110)), None)[0].height;
    assert!((half - TALLEST * 0.875).abs() < 1e-9, "{half}");
    assert_eq!(heights(wave.bars(None, None)), (TALLEST, BAR_WIDTH));

    // Chosen halfway, it goes on from there.
    wave.show(&self::sound(0), Some(Duration::from_millis(110)));
    assert!((wave.bars(Some(Duration::ZERO), None)[0].height - half).abs() < 1e-9);

    assert_eq!(wave.play(&sound), Duration::from_millis(2660));
    let heard = |ms| wave.bars(None, Some(Duration::from_millis(ms))).map(|bar| bar.heard);
    assert_eq!(heard(0), [0.0; BARS]);
    let middle = heard(1200);
    assert_eq!((middle[11], middle[12], middle[13]), (1.0, 0.5, 0.0));
    assert!(heard(2530).iter().all(|heard| (heard - 0.5).abs() < 1e-9));
    assert_eq!(heard(2660), [0.0; BARS]);
    // A short sound is shown longer than it is heard.
    assert_eq!(wave.play(&self::sound(1)), Duration::from_millis(760));
}

// Windows

#[cfg(windows)]
#[test]
fn windows_reads_files_and_refuses_others() {
    let folder = std::env::temp_dir().join(format!("oddsnap-sounds-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // 8 seconds of a tone at another rate.
    let tone = |i: i32| ((f64::from(i / 2) * std::f64::consts::TAU * 440.0 / 48_000.0).sin() * 8000.0) as i16;
    let long = Sound { rate: 48_000, channels: 2, samples: (0..48_000 * 8 * 2).map(tone).collect() };
    let (good, empty, bad) = (folder.join("löng.wav"), folder.join("empty.wav"), folder.join("bad.mp3"));
    std::fs::write(&good, long.to_wav()).unwrap();
    std::fs::write(&empty, Sound { samples: vec![], ..long }.to_wav()).unwrap();
    std::fs::write(&bad, "not audio").unwrap();
    let read = |path: &Path| own::read(&crate::windows::Windows, path);
    let (good, empty, bad, missing) = (read(&good), read(&empty), read(&bad), read(&folder.join("missing.wav")));
    std::fs::remove_dir_all(&folder).unwrap();

    let good = good.unwrap();
    assert_eq!((good.rate, good.channels, good.length()), (RATE, 2, own::LONGEST));
    assert!((7900..8100).contains(&loudest(&good.samples)), "{}", loudest(&good.samples));
    assert!(empty.is_err() && bad.is_err() && missing.is_err());
}
