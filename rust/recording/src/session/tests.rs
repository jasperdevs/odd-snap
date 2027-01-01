use super::*;
use crate::camera::{Camera, CameraOptions, CameraSize, Corner};
use crate::captions::Caption;
use crate::clock::SystemClock;
use crate::export::RecordingInfo;
use crate::ffmpeg::tests::installed;
use crate::sound::SoundFormat;
use crate::source::{FrameSource, Heard, SoundSource};
use crate::trim::trim;
use crate::{Error, Folder};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

const SIZE: Size = Size::new(320, 200);

/// A bar that moves over a gray screen.
struct Bar(i32);

impl FrameSource for Bar {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        self.0 += 4;
        for (i, pixel) in pixels.iter_mut().enumerate() {
            let x = i as i32 % SIZE.w;
            *pixel = if (x - self.0).rem_euclid(SIZE.w) < 20 { 0xFFFF_8000 } else { 0xFF80_8080 };
        }
        Ok(())
    }
}

#[derive(Default)]
struct Silence {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SoundSource for Silence {
    fn start(&mut self, format: SoundFormat, mut hear: Box<dyn FnMut(Heard) + Send>) -> Result<()> {
        let stop = self.stop.clone();
        self.thread = Some(std::thread::spawn(move || {
            let piece = vec![0; format.bytes_per_second() as usize / 50];
            while !stop.load(Ordering::Relaxed) {
                hear(Heard::Piece(&piece));
                std::thread::sleep(Duration::from_millis(20));
            }
        }));
        Ok(())
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }
}

fn no_report() -> Report {
    Arc::new(|event| println!("{event:?}"))
}

fn made_up(sound: bool) -> Sources {
    let mut sources = Sources::silent(Box::new(|| Ok(Box::new(Bar(0)))));
    if sound {
        sources.desktop = Some(Box::new(Silence::default()));
        sources.microphone = Some(Box::new(Silence::default()));
    }
    sources
}

fn settings(more: serde_json::Value) -> RecordingSettings {
    RecordingSettings::from(&more)
}

fn record(ffmpeg: Option<PathBuf>, path: &Path, settings: &RecordingSettings, sources: Sources, seconds: f64) -> Done {
    let what = What { path: path.to_owned(), format: Format::of(path), size: SIZE };
    let session = Session::start(ffmpeg, what, settings, sources, SystemClock::shared(), no_report()).unwrap();
    std::thread::sleep(WARM_UP + Duration::from_secs_f64(seconds));
    assert!(session.is_recording());
    session.finish().unwrap()
}

/// Where the files stay when that is asked for, to look at them afterwards.
fn place() -> (PathBuf, Option<Folder>) {
    match std::env::var_os("ODDSNAP_RECORDINGS") {
        Some(folder) => (folder.into(), None),
        None => {
            let folder = Folder::new("oddsnap_test_").unwrap();
            (folder.0.clone(), Some(folder))
        }
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn every_format_has_the_right_size_length_and_rate() {
    let Some(ffmpeg) = installed() else { return };
    let (folder, _keep) = place();
    for format in Format::ALL {
        let path = folder.join(format!("made-up.{}", format.ending()));
        let settings = settings(json!({ "RecordingFps": 30 }));
        let done = record(Some(ffmpeg.clone()), &path, &settings, made_up(true), 2.0);
        assert!(!done.ended_early);
        assert_eq!(done.picture.map(|picture| (picture.width, picture.height)), Some((SIZE.w, SIZE.h)));
        let RecordingInfo { duration, size, fps, has_sound } = export::read(&ffmpeg, &path).unwrap();
        println!("{format:?}: {size:?} {duration:?} {fps} fps, sound: {has_sound}");
        assert_eq!((size, has_sound), (SIZE, format != Format::Gif));
        assert!((duration.as_secs_f64() - 2.0).abs() < 0.35, "{format:?} {duration:?}");
        // A GIF only knows hundredths of a second, so its pictures last 6 or 7 of them, and FFmpeg takes that for 16.67.
        let near = if format == Format::Gif { 2.0 } else { 1.0 };
        assert!((fps - f64::from(settings.fps(format))).abs() < near, "{format:?} {fps}");
    }
    let left = names(&folder);
    assert!(left.iter().all(|name| !name.contains('_')), "temporary files stayed: {left:?}");
}

/// Only says something on a computer with a card that encodes.
#[test]
fn a_card_that_fails_costs_nothing() {
    let Some(ffmpeg) = installed() else { return };
    crate::encode::prepare(&ffmpeg);
    let folder = Folder::new("oddsnap_test_").unwrap();
    for (ending, after) in [("mp4", 3.0), ("mkv", 0.0)] {
        let path = folder.0.join(format!("card.{ending}"));
        let what = What { path: path.clone(), format: Format::of(&path), size: SIZE };
        let session = Session::start(Some(ffmpeg.clone()), what, &settings(json!({ "RecordingFps": 30 })), made_up(true), SystemClock::shared(), no_report()).unwrap();
        std::thread::sleep(WARM_UP + Duration::from_secs_f64(after));
        let Kind::Video(video) = &session.kind else { unreachable!() };
        if !video.lose_card() {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
        assert!(session.is_recording());
        let length = session.elapsed().as_secs_f64();
        let done = session.finish().unwrap();
        assert!(!done.ended_early);
        let info = export::ask(&ffmpeg, &path).unwrap();
        assert!((info.duration.as_secs_f64() - length).abs() < 0.3 && info.has_sound, "{ending} {info:?}");
    }
    assert_eq!(names(&folder.0), ["card.mkv", "card.mp4"]);
}

#[test]
fn a_gif_works_without_ffmpeg() {
    let folder = Folder::new("oddsnap_test_").unwrap();
    let path = folder.0.join("alone.gif");
    let done = record(None, &path, &settings(json!({ "TrimRecordings": true, "TrimRecordingStartSeconds": 0.2, "TrimRecordingEndSeconds": 0 })), made_up(true), 1.0);
    assert!(done.picture.is_some());
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"GIF89a") && bytes.ends_with(&[0x3B]));
    let Some(ffmpeg) = installed() else { return };
    let info = export::read(&ffmpeg, &path).unwrap();
    assert_eq!(info.size, SIZE);
    assert!((info.duration.as_secs_f64() - 0.8).abs() < 0.25, "{info:?}");
    // The background has the color it was given.
    let frame = player::read_one(&ffmpeg, &path, Duration::ZERO, SIZE).unwrap();
    let gray = frame.pixels.iter().filter(|pixel| [0, 8, 16].iter().all(|shift| (**pixel >> shift & 255).abs_diff(0x80) < 6)).count();
    assert!(gray > SIZE.pixels() * 9 / 10, "{gray}");
}

#[test]
fn a_gif_that_is_stopped_at_once_still_has_a_picture() {
    let folder = Folder::new("oddsnap_test_").unwrap();
    let path = folder.0.join("short.gif");
    let what = What { path: path.clone(), format: Format::Gif, size: SIZE };
    let session = Session::start(None, what, &settings(json!({})), made_up(true), SystemClock::shared(), no_report()).unwrap();
    let done = session.finish().unwrap();
    assert!(done.picture.is_some() && std::fs::read(&path).unwrap().starts_with(b"GIF89a"));
}

struct Red;

impl Camera for Red {
    fn look(&self, see: &mut dyn FnMut(&[u32], Size)) {
        see(&[0xFFFF_0000; 16 * 9], Size::new(16, 9));
    }
}

#[test]
fn a_video_that_is_stopped_at_once_still_has_a_picture() {
    let Some(ffmpeg) = installed() else { return };
    let (folder, _keep) = place();
    for sound in [false, true] {
        for format in [Format::Mp4, Format::WebM, Format::Mkv] {
            let path = folder.join(format!("at once {sound}.{}", format.ending()));
            let what = What { path: path.clone(), format, size: SIZE };
            let session = Session::start(Some(ffmpeg.clone()), what, &settings(json!({})), made_up(sound), SystemClock::shared(), no_report()).unwrap();
            let done = session.finish().unwrap();
            assert!(done.picture.is_some() && path.exists(), "{format:?} {sound}");
            assert_eq!(export::read(&ffmpeg, &path).unwrap().size, SIZE, "{format:?} {sound}");
        }
    }
}

#[test]
fn a_pause_is_left_out_and_the_camera_is_in_its_corner() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    let path = folder.0.join("paused.mp4");
    let mut sources = made_up(true);
    let options = CameraOptions { corner: Corner::TopLeft, size: CameraSize::Large, mirror: true };
    sources.camera = Some((Box::new(|| Ok(Box::new(Red))), options));
    let what = What { path: path.clone(), format: Format::Mp4, size: SIZE };
    let settings = settings(json!({ "RecordingFps": 30 }));
    let session = Session::start(Some(ffmpeg.clone()), what, &settings, sources, SystemClock::shared(), no_report()).unwrap();
    std::thread::sleep(WARM_UP + Duration::from_millis(700));
    session.set_paused(true);
    let frozen = session.elapsed();
    let shown = session.status("Paused");
    assert!(shown.starts_with("Paused  "));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(session.elapsed(), frozen);
    assert_eq!(session.status("Paused"), shown);
    session.set_paused(false);
    std::thread::sleep(Duration::from_millis(700));
    session.finish().unwrap();
    let info = export::read(&ffmpeg, &path).unwrap();
    assert!((info.duration.as_secs_f64() - 1.4).abs() < 0.35, "{info:?}");
    let frame = player::read_one(&ffmpeg, &path, Duration::from_secs(1), SIZE).unwrap();
    let pixel = frame.pixels[(40 * SIZE.w + 40) as usize];
    assert!(pixel >> 16 & 255 > 200 && pixel >> 8 & 255 < 60, "{pixel:x}");
    assert_eq!(names(&folder.0), ["paused.mp4"]);
}

/// Takes so long for a picture that a recording always stops in the middle of one.
struct Slow(Bar);

impl FrameSource for Slow {
    fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
        std::thread::sleep(Duration::from_millis(250));
        self.0.take(pixels)
    }
}

#[test]
fn the_camera_is_in_the_last_picture_too() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    let path = folder.0.join("last.mp4");
    let mut sources = Sources::silent(Box::new(|| Ok(Box::new(Slow(Bar(0))))));
    let options = CameraOptions { corner: Corner::TopLeft, size: CameraSize::Large, mirror: true };
    sources.camera = Some((Box::new(|| Ok(Box::new(Red))), options));
    let what = What { path: path.clone(), format: Format::Mp4, size: SIZE };
    let settings = settings(json!({ "RecordingFps": 30 }));
    let session = Session::start(Some(ffmpeg.clone()), what, &settings, sources, SystemClock::shared(), no_report()).unwrap();
    std::thread::sleep(WARM_UP + Duration::from_millis(1100));
    session.finish().unwrap();
    let info = export::read(&ffmpeg, &path).unwrap();
    let frame = player::read_one(&ffmpeg, &path, info.duration - Duration::from_millis(40), SIZE).unwrap();
    let pixel = frame.pixels[(40 * SIZE.w + 40) as usize];
    assert!(pixel >> 16 & 255 > 200 && pixel >> 8 & 255 < 60, "{pixel:x}");
}

#[test]
fn a_discarded_or_failed_recording_leaves_nothing() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    for format in Format::ALL {
        let start = |sources| {
            let what = What { path: folder.0.join(format!("gone.{}", format.ending())), format, size: SIZE };
            Session::start(Some(ffmpeg.clone()), what, &settings(json!({})), sources, SystemClock::shared(), no_report()).unwrap()
        };
        let session = start(made_up(true));
        std::thread::sleep(WARM_UP * 2);
        session.discard();
        let session = start(Sources::silent(Box::new(|| Err(Error::new("no screen")))));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(session.finish().err(), Some(Error::new("no screen")));
    }
    assert_eq!(names(&folder.0), [""; 0]);
}

/// Six characters wide for ten high, whatever they are.
struct Narrow;

impl Letters for Narrow {
    fn width(&mut self, text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.6
    }
}

#[test]
fn an_edited_recording_has_cuts_speed_captions_and_a_limit() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    let s = Duration::from_secs_f64;
    let go_on = AtomicBool::new(false);
    for ending in ["mp4", "webm", "gif"] {
        let path = folder.0.join(format!("film.{ending}"));
        let sound = if ending == "gif" { "" } else { " -f lavfi -i sine=frequency=440:duration=4 -shortest" };
        let make = crate::ffmpeg::Args::new(&format!("-f lavfi -i testsrc2=size=640x360:rate=20:duration=4{sound}")).one(&path);
        crate::ffmpeg::run_quietly(&ffmpeg, &make, None, &go_on, |_| ()).unwrap();
        let info = export::read(&ffmpeg, &path).unwrap();
        let length = |path: &Path| export::read(&ffmpeg, path).unwrap().duration.as_secs_f64();

        // Second 1 to 2 is gone, and 2 to 4 is twice as fast.
        let timeline = Timeline::whole(info.duration).split_at(s(1.0)).split_at(s(2.0)).with_removed(1, true).with_speed(2, 2.0);
        let caption = Caption { from: s(0.0), to: s(3.0), text: "What is said, {in} it".into() };
        let edited = export::edited_name(&path);
        let mut plan = Plan { timeline, captions: vec![caption], max_bytes: None };
        // The usual one of Homebrew. It says so, and everything else still works with it.
        if !crate::ffmpeg::draws_captions(&ffmpeg) {
            assert_eq!(export::save(&ffmpeg, &path, &edited, &plan, &mut Narrow, &mut |_| (), &go_on), Err(Error::OtherFfmpeg));
            plan.captions.clear();
        }
        let mut last = 0.0;
        export::save(&ffmpeg, &path, &edited, &plan, &mut Narrow, &mut |done| last = done, &go_on).unwrap();
        assert!((length(&edited) - 2.0).abs() < 0.15, "{ending} {}", length(&edited));
        assert_eq!((last, export::read(&ffmpeg, &edited).unwrap().has_sound), (1.0, ending != "gif"));

        // A limit that is not reached changes nothing at all.
        let bytes = std::fs::metadata(&path).unwrap().len();
        let small = export::small_name(&path);
        let mut plan = Plan { timeline: Timeline::whole(info.duration), captions: Vec::new(), max_bytes: Some(bytes) };
        export::save(&ffmpeg, &path, &small, &plan, &mut Narrow, &mut |_| (), &go_on).unwrap();
        assert!(std::fs::read(&small).unwrap() == std::fs::read(&path).unwrap());

        plan.max_bytes = Some(bytes / 3);
        export::save(&ffmpeg, &path, &small, &plan, &mut Narrow, &mut |_| (), &go_on).unwrap();
        assert!(std::fs::metadata(&small).unwrap().len() <= bytes / 3);
        assert!((length(&small) - 4.0).abs() < 0.3, "{ending} {}", length(&small));

        // Too little for anything fails, and the file from before stays.
        plan.max_bytes = Some(2_000);
        let before = std::fs::read(&small).unwrap();
        assert_eq!(export::save(&ffmpeg, &path, &small, &plan, &mut Narrow, &mut |_| (), &go_on), Err(Error::TooLong));
        assert!(std::fs::read(&small).unwrap() == before);

        for (start, wanted) in [(0.0, 1.5), (0.5, 1.5)] {
            trim(&ffmpeg, &path, &small, s(start), s(wanted), &go_on).unwrap();
            assert!((length(&small) - wanted).abs() < 0.25, "{ending} {start} {}", length(&small));
        }
        go_on.store(true, Ordering::Relaxed);
        assert_eq!(trim(&ffmpeg, &path, &small, s(0.5), s(1.0), &go_on), Err(Error::Cancelled));
        go_on.store(false, Ordering::Relaxed);
    }
    assert_eq!(names(&folder.0).len(), 9, "{:?}", names(&folder.0));
}

/// Some FFmpegs never end at this.
#[test]
fn a_silence_in_a_recording_can_be_encoded_again() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    let s = Duration::from_secs_f64;
    let late = std::sync::Arc::new(AtomicBool::new(false));
    let clock = late.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        clock.store(true, Ordering::Relaxed);
    });
    for (name, sound) in [("silence", " -f lavfi -i sine=frequency=300:sample_rate=48000:duration=8,volume=0:enable='between(t,2,5)' -c:a aac"), ("no sound", "")] {
        let path = folder.0.join(format!("{name}.mp4"));
        let make = crate::ffmpeg::Args::new(&format!("-f lavfi -i color=c=gray:s=320x160:r=30:d=8{sound}")).one(&path);
        crate::ffmpeg::run_quietly(&ffmpeg, &make, None, &late, |_| ()).unwrap();
        let timeline = Timeline::whole(s(8.0)).split_at(s(7.0)).with_removed(1, true);
        let plan = Plan { timeline, captions: Vec::new(), max_bytes: None };
        let edited = export::edited_name(&path);
        export::save(&ffmpeg, &path, &edited, &plan, &mut Narrow, &mut |_| (), &late).unwrap();
        trim(&ffmpeg, &path, &path, s(0.5), s(7.0), &late).unwrap();
        for (path, wanted) in [(&edited, 7.0), (&path, 7.0)] {
            let info = export::read(&ffmpeg, path).unwrap();
            assert!((info.duration.as_secs_f64() - wanted).abs() < 0.2 && info.has_sound == (name == "silence"), "{name} {info:?}");
        }
    }
}

#[test]
fn the_time_goes_on_after_an_hour() {
    assert_eq!(status(Duration::from_millis(65_900), None), "01:05");
    assert_eq!(status(Duration::from_secs(3_725), Some("Paused")), "Paused  62:05");
}
