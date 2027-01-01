//! Recordings in the app: choosing the area, what is recorded, and what happens with the file.

use super::*;
use crate::drawn::recording::{End, Running};
use oddsnap_desktop::recorded;
use oddsnap_desktop::SystemFonts;
use oddsnap_core::file_name::{self, Facts};
use oddsnap_core::prompt::Prompt;
use oddsnap_recording::captions::LettersOf;
use oddsnap_recording::clock::SystemClock;
use oddsnap_recording::overlay::InputOverlay;
use oddsnap_recording::session::{improve, Done, Session, Step, What};
use oddsnap_recording::settings::{new_path, RecordingSettings};
use oddsnap_recording::source::{FrameSource, OpenFrames, Sources};
use oddsnap_uploads::Destination;
use oddsnap_recording::{Event, Format as Recorded, Report, Size};

/// A short recording is often done before there was time to say so.
pub(super) const ENCODING: usize = 3;

/// An area has to be larger than this.
const SMALLEST: i32 = 10;

pub(super) enum News {
    /// It goes on without a sound or the camera.
    Lost(String),
    Step(Step),
    Finished(Box<oddsnap_recording::Result<Finished>>),
}

pub(super) struct Finished {
    done: Done,
    /// It is there, but not as small or with the captions that were wanted.
    unchanged: Option<oddsnap_recording::Error>,
    /// The user edits it first, and this is still to do when nothing was changed.
    waits: Option<Better>,
}

/// Captions and the largest size, from the settings when the recording began.
struct Better {
    settings: RecordingSettings,
    ffmpeg: Option<PathBuf>,
    data: PathBuf,
    program: PathBuf,
    log: Arc<Log>,
    hurry: Arc<std::sync::atomic::AtomicBool>,
}

impl Better {
    /// Why that did not work. Then the recording is as it was.
    fn make(&self, path: &Path) -> Option<oddsnap_recording::Error> {
        let tell = &mut |step| send(News::Step(step));
        let mut speech = extras::listener(&self.settings, &self.data, &self.program, &self.log);
        let speech = speech.as_mut().map(|(listener, folder)| (listener.as_mut() as &mut dyn oddsnap_recording::speech::Listener, folder.as_path()));
        let mut fonts = SystemFonts::default();
        improve(self.ffmpeg.as_deref()?, path, &self.settings, speech, &mut LettersOf(&mut fonts), tell, &mut |_| (), &self.hurry).err()
    }
}

/// What the area is chosen for, from the settings when that began.
pub(super) struct Wanted {
    formats: Vec<Recorded>,
    settings: RecordingSettings,
    ffmpeg: Option<PathBuf>,
    behind: Handle,
}

/// From any thread.
fn send(news: News) {
    run_here(move |app| self::news(app, news));
}

fn report(app: &App) -> Report {
    let log = app.log.clone();
    Arc::new(move |event| match event {
        Event::Lost(what) => send(News::Lost(what.into())),
        Event::Log(place, what) => log.warning(&format!("{place}: {what}")),
    })
}

/// The shortcut starts a recording, and ends the one that runs. `format` is the one from the settings if there is none.
pub(super) fn start(app: &App, format: Option<Recorded>) {
    if recording::is_open() {
        return recording::stop();
    }
    let mut settings = RecordingSettings::from(&app.values.borrow().to_json());
    settings.format = format.unwrap_or(settings.format);
    let ffmpeg = app.ffmpeg.find();
    if settings.format != Recorded::Gif && ffmpeg.is_none() {
        if app.extras.is_installing_ffmpeg() {
            return app.tell("Installing FFmpeg", "Try again when it is ready.");
        }
        let body = "It is free and only has to be installed once. GIF works without it.";
        return extras::tell_no_ffmpeg(app, "Video recording needs FFmpeg", body);
    }
    if let Some(ffmpeg) = ffmpeg.clone().filter(|_| !app.made_up) {
        // While the area is chosen. Nobody waits for it.
        std::thread::spawn(move || oddsnap_recording::encode::prepare(&ffmpeg));
    }
    let Some(monitor) = monitor_under_pointer() else { return };
    let failed = || app.tell_error("Recording error", "OddSnap could not start recording. Try again, or check Settings -> Recording.", &app.why_not.take());
    overlay::was_escape_pressed();
    // Some systems ask the user which screen to record. That comes before our windows cover the question.
    if !app.made_up {
        // Nothing else starts while the question is there.
        app.busy.set(true);
        let prepared = recorded::prepare(settings.pointer);
        app.busy.set(false);
        if let Err(why) = prepared {
            app.log.error(&why);
            return app.tell_error("Recording error", &why, "");
        }
    }
    let Some((picture, area)) = app.grab_to_choose(&monitor, true) else {
        recorded::cancel();
        return failed();
    };
    // Without FFmpeg there is nothing to switch to.
    let formats = if ffmpeg.is_some() { Recorded::ALL.to_vec() } else { vec![Recorded::Gif] };
    let takes_windows = app.settings.borrow().detect_windows;
    let text = if takes_windows { "Click a window or drag to select recording area" } else { "Drag to select recording area" };
    let prompt = Prompt {
        text: app.text(text),
        monitor: Rect::new(monitor.area.x - area.x, monitor.area.y - area.y, monitor.area.w, monitor.area.h),
        formats: formats.iter().map(|f| (f.label().to_owned(), format!("{}  {} FPS", f.label(), settings.fps(*f)))).collect(),
        chosen: formats.iter().position(|format| *format == settings.format).unwrap_or(0),
        icon: "record",
        takes_windows,
        smallest: SMALLEST,
        right_button_cancels: true,
    };
    let adjust = settings.adjust_area.then(|| [app.text("Record"), app.text("Cancel")]);
    let behind = this_pc::window_in_front();
    *app.wanted.borrow_mut() = Some(Wanted { formats, settings, ffmpeg, behind });
    app.area.set(area);
    app.sounds.prepare_record_start();
    let start = Start { tool: "rect", names: Vec::new(), right_to_left: false, adjust, prompt: Some(prompt), settings: edit::settings_of_app(), words: edit::words() };
    let is_open = app.overlay.open(&monitor, area, picture, &app.settings.borrow(), start);
    if !is_open {
        app.wanted.take();
        recorded::cancel();
        failed();
    }
}

/// `area` is on the screen.
pub(super) fn chosen(app: &Rc<App>, area: Rect, format: usize, put: Option<Rect>) {
    let Some(wanted) = app.wanted.take() else { return };
    let (behind, countdown, texts, made_for) = (wanted.behind, wanted.settings.countdown.max(0) as u32, app.texts.borrow().clone(), app.clone());
    recording::start(recording::Start {
        area,
        put,
        countdown,
        ui_scale: app.settings.borrow().ui_scale,
        behind,
        text: Box::new(move |text| texts.translate(text).into_owned()),
        make: Box::new(move || record(&made_for, wanted, area, format)),
        ended,
    });
    app.show_state();
}

fn record(app: &App, wanted: Wanted, area: Rect, format: usize) -> oddsnap_recording::Result<Running> {
    let Wanted { formats, settings, ffmpeg, .. } = wanted;
    let format = formats.get(format).copied().unwrap_or(settings.format);
    let began = Instant::now();
    let usual = app.settings.borrow().clone();
    let (time, random) = (files::now(), file_name::random());
    let name = file_name::format(&usual.file_name, &Facts { time, random: &random, width: 0, height: 0, process: &app.process.borrow() });
    let path = new_path(&usual.folder, usual.monthly_folders, time, &name, format);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let (clock, report) = (SystemClock::shared(), report(app));
    let marks = (settings.clicks || settings.keys.is_some()).then(|| Arc::new(InputOverlay::new(settings.clicks, settings.keys, clock.clone())));
    // Without its hooks the recording is still fine.
    let watcher = marks.clone().filter(|_| !app.made_up).and_then(|marks| {
        input::watch(marks).inspect_err(|why| report(Event::Log("recording.input", &why.to_string()))).ok()
    });
    let frames = drawn(app, area, settings.pointer, marks);
    let mut sources = Sources::silent(frames);
    if format != Recorded::Gif && !app.made_up {
        sources.desktop = settings.desktop_audio.then(|| recorded::desktop_sound(settings.desktop_audio_id.clone()));
        sources.microphone = settings.microphone.then(|| recorded::microphone(settings.microphone_id.clone()));
        sources.camera = settings.camera.map(|options| (recorded::camera(settings.camera_id.clone()), options));
    }
    sources.converts = !app.made_up && recorded::can_convert(area, app.settings.borrow().compatible);
    let what = What { path, format, size: Size::new(area.w, area.h) };
    *app.improving.borrow_mut() = Some((settings.clone(), ffmpeg.clone()));
    // Before the start sound, which would be in the recording too.
    let held = sources.desktop.is_some().then(|| app.sounds.hold());
    app.sounds.play(Heard::RecordStart);
    let session = Session::start(ffmpeg, what, &settings, sources, clock, report)?;
    app.log.took("perf.recording.start", began.elapsed(), 0, &format!("{}x{} format={} fps={}", area.w, area.h, format.label(), settings.fps(format)));
    app.held.replace(held);
    let awake = (!app.made_up).then(|| Box::new(this_pc::keep_awake("Recording the screen")) as Box<dyn Send>);
    Ok(Box::new((session, watcher, awake)))
}

/// With the pointer, if the user wants it in pictures.
pub(super) fn screen(app: &App, area: Rect) -> OpenFrames {
    let pointer = app.settings.borrow().show_pointer;
    drawn(app, area, pointer, None)
}

/// The pointer, clicks and keys on top of the screen.
fn drawn(app: &App, area: Rect, pointer: bool, marks: Option<Arc<InputOverlay>>) -> OpenFrames {
    let (frames, has_pointer) = match app.made_up {
        true => (made_up(area), true),
        false => recorded::screen(area, pointer, app.settings.borrow().compatible, report(app)),
    };
    recorded::with_marks(frames, area, pointer && !has_pointer, marks)
}

/// For a test: nobody can read a screen that is not shown.
fn made_up(area: Rect) -> OpenFrames {
    struct Moving(i32, u32);
    impl FrameSource for Moving {
        fn take(&mut self, pixels: &mut [u32]) -> oddsnap_recording::Result<()> {
            self.1 += 3;
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let (x, y) = (i as u32 % self.0 as u32, i as u32 / self.0 as u32);
                *pixel = 0xFF00_0000 | ((x + self.1) & 255) << 16 | (y & 255) << 8 | 90;
            }
            Ok(())
        }
    }
    Box::new(move || Ok(Box::new(Moving(area.w, 0))))
}

fn ended(end: End) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    app.show_state();
    recorded::cancel();
    let wanted = app.improving.take();
    let held = app.held.take();
    match end {
        End::Cancelled => {}
        End::Failed(why) => {
            app.tell_error("Recording error", "OddSnap could not start recording. Try again, or check Settings -> Recording.", &why.to_string());
        }
        End::Discarded(session) => app.work(move || session.discard()),
        End::Stopped(session) => {
            events::timer(ENCODING, 300);
            // Leaving has no time for more.
            let better = wanted.filter(|_| !app.leaving.get()).map(|(settings, ffmpeg)| Better {
                settings,
                ffmpeg,
                data: app.program.places.data.clone(),
                program: app.program.copy.program.with_file_name(""),
                log: app.log.clone(),
                hurry: app.hurry.clone(),
            });
            let is_edited = app.values.borrow().is_on("OpenEditorAfterRecording");
            let (sounds, log, began) = (app.sounds.clone(), app.log.clone(), Instant::now());
            app.work(move || {
                let result = session.finish();
                drop(held);
                sounds.play(Heard::RecordStop);
                let result = result.map(|done| match better {
                    Some(better) if is_edited => Finished { done, unchanged: None, waits: Some(better) },
                    better => Finished { unchanged: better.and_then(|better| better.make(&done.path)), done, waits: None },
                });
                let name = result.as_ref().ok().and_then(|finished| finished.done.path.file_name()).map(|name| name.to_string_lossy().into_owned());
                log.took("perf.recording.stop", began.elapsed(), 0, &name.unwrap_or_else(|| "failed".into()));
                send(News::Finished(Box::new(result)));
            });
        }
    }
}

fn stop_waiting() {
    events::stop_timer(ENCODING);
}

pub(super) fn is_encoding(app: &App) {
    stop_waiting();
    app.tell("Recording", "Encoding, please wait...");
}

fn news(app: &App, news: News) {
    match news {
        News::Lost(what) => app.show(Message { kind: Kind::Error, title: app.text("Recording"), body: app.text(&what), ..Default::default() }),
        News::Step(step) => {
            stop_waiting();
            let body = if step == Step::Captions { "Writing captions..." } else { "Making it smaller..." };
            app.tell("Finishing your recording", body);
        }
        News::Finished(result) => {
            stop_waiting();
            was_finished(app, *result);
        }
    }
}

fn was_finished(app: &App, result: oddsnap_recording::Result<Finished>) {
    match result {
        Err(why) => {
            app.tell_error("Recording error", "OddSnap could not finish the recording. Try again, or check Settings -> Recording.", &why.to_string());
        }
        Ok(Finished { done, unchanged, waits: None }) => finished(app, done, unchanged),
        Ok(Finished { mut done, waits: Some(better), .. }) => {
            if app.leaving.get() {
                return finished(app, done, None);
            }
            if std::mem::take(&mut done.ended_early) {
                app.tell_error("Recording error", ENDED_EARLY, "");
            }
            edit::edit_new_recording(app, done.path.clone(), move |app, edited| {
                let Some((path, is_changed)) = edited else { return };
                done.path = path;
                if is_changed || app.leaving.get() {
                    return finished(app, done, None);
                }
                app.work(move || send(News::Finished(Box::new(Ok(Finished { unchanged: better.make(&done.path), done, waits: None })))));
            });
        }
    }
}

/// Puts it in history.
pub(super) fn track(app: &App, path: &Path) {
    let (name, log) = (path.to_string_lossy().into_owned(), app.log.clone());
    app.history.jobs().run(move |history| {
        if let Err(why) = history.track_recording(&name) {
            super::keep::not_tracked(&log, "history.track-recording", &name, &why.to_string());
        }
    });
}

const ENDED_EARLY: &str = "The recording stopped early, for example because the disk is full. What was recorded until then is saved.";

fn finished(app: &App, done: Done, unchanged: Option<oddsnap_recording::Error>) {
    let path = done.path;
    if app.settings.borrow().history {
        track(app, &path);
    }
    if app.leaving.get() {
        return;
    }
    let is_gif = Recorded::of(&path) == Recorded::Gif;
    let copied = clipboard::copy_file(&path).inspect_err(|why| app.log.warning(&format!("recording.copy-file: {why}"))).is_ok();
    // It goes on with the recording that there is.
    let problem = match unchanged {
        _ if done.ended_early => {
            Some(("Recording error", app.text(ENDED_EARLY)))
        }
        Some(why @ oddsnap_recording::Error::TooLong) => Some(("The recording is larger than you wanted", app.text(&why.to_string()))),
        Some(why) => Some(("The recording was saved without changes", app.text(&why.to_string()))),
        None => None,
    };
    if let Some((title, why)) = &problem {
        app.log.error(&format!("recording.finish: {title}: {why}"));
    }
    let values = app.values.borrow();
    let uploads = values.is_on(if is_gif { "AutoUploadGifs" } else { "AutoUploadVideos" }) && upload::destination(&values) != Destination::None;
    drop(values);
    if uploads {
        if let Some((title, body)) = problem {
            app.show(Message { kind: Kind::Error, title: app.text(title), body, ..Default::default() });
        }
        return upload::send(app, path);
    }
    let copied = app.text(if copied { "File copied to clipboard" } else { "Saved; clipboard copy failed" });
    app.sounds.play(if problem.is_some() { Heard::Error } else { Heard::Capture });
    let kind = if problem.is_some() { Kind::Error } else { Kind::default() };
    let (title, body) = match problem {
        Some((title, why)) => (app.text(title), why),
        None if done.picture.is_some() => (app.text(if is_gif { "GIF recorded" } else { "Video recorded" }), copied),
        None => {
            let ending = path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
            let title = app.texts.borrow().format("{0} recorded", &[Arg::Text(&ending)]);
            (title, format!("{} \u{b7} {} \u{b7} {copied}", path.file_name().unwrap_or_default().to_string_lossy(), size(&path, app.texts.borrow().language.decimal)))
        }
    };
    match done.picture {
        Some(picture) => {
            let settings = app.settings.borrow().clone();
            if let Some(window) = preview::show_titled(Rc::new(picture), (&title, &body), &settings, false) {
                preview::saved(window, Some(path));
            }
        }
        None => app.show_quietly_with(Message { kind, title, body, ..Default::default() }, &path),
    }
}

/// As people read it.
fn size(path: &Path, decimal: char) -> String {
    let bytes = path.metadata().map_or(0, |file| file.len());
    if bytes > 1024 * 1024 {
        return format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0).replace('.', &decimal.to_string());
    }
    format!("{} KB", bytes / 1024)
}

impl App {
    /// Something slow that has to be over before the program ends.
    pub(super) fn work(&self, act: impl FnOnce() + Send + 'static) {
        let mut working = self.working.borrow_mut();
        working.retain(|thread| !thread.is_finished());
        working.push(std::thread::spawn(act));
    }
}

/// Before the program ends: what is recorded now is saved, without anything that takes longer.
pub(super) fn end(app: &App) {
    app.leaving.set(true);
    // A recording that is still edited only goes into history. Its threads draw until its window is closed.
    super::edit::close_recordings(app);
    app.hurry.store(true, std::sync::atomic::Ordering::Relaxed);
    recording::stop();
}

/// After `end`, when the program stays after all.
pub(super) fn stay(app: &App) {
    app.leaving.set(false);
    app.hurry.store(false, std::sync::atomic::Ordering::Relaxed);
    app.windows.recordings.stay();
}

pub(super) fn is_writing(app: &App) -> bool {
    recording::is_open() || app.working.borrow().iter().any(|thread| !thread.is_finished())
}

/// `end`, and waits until everything is written.
pub(super) fn leave(app: &App) {
    end(app);
    super::edit::close_pins(app);
    if app.hurries.get() {
        return;
    }
    loop {
        for thread in app.working.take() {
            let _ = thread.join();
        }
        // What they had to say, so it gets into history. A capture that was changed is only saved after that.
        events::do_waiting();
        if app.working.borrow().is_empty() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_recording::overlay::{Keys, CONTROL};
    use std::time::Duration;

    /// Without a window, a sound or the real screen.
    #[test]
    fn a_gif_of_made_up_pictures_with_keys_on_them_is_written() {
        let area = Rect::new(-50, 20, 120, 80);
        let clock = SystemClock::shared();
        let marks = Arc::new(InputOverlay::new(false, Some(Keys::Shortcuts), clock.clone()));
        marks.press(CONTROL, u32::from(b'S'), None);
        let path = std::env::temp_dir().join(format!("oddsnap-rust-record-{}.gif", std::process::id()));
        let settings = RecordingSettings::from(&serde_json::from_str("{}").unwrap());
        let what = What { path: path.clone(), format: Recorded::Gif, size: Size::new(area.w, area.h) };
        let frames = recorded::with_marks(made_up(area), area, false, Some(marks));
        let session = Session::start(None, what, &settings, Sources::silent(frames), clock, Arc::new(|_| ())).unwrap();
        let start = Instant::now();
        while session.elapsed() < Duration::from_millis(400) && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let done = session.finish().unwrap();
        let file = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let picture = done.picture.unwrap();
        assert!(file.starts_with(b"GIF89a") && (picture.width, picture.height) == (120, 80));
        // The made-up picture has less blue than white letters, and more than their dark box.
        let blue = |wanted: fn(u32) -> bool| picture.pixels.iter().filter(|pixel| wanted(**pixel & 255)).count();
        assert!(blue(|blue| blue > 200) > 20 && blue(|blue| blue < 50) > 200);
    }
}
