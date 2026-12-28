//! Recordings in the app: choosing the area, what is recorded, and what happens with the file.

use super::*;
use crate::pointer;
use crate::recording::{self, End, Running};
use crate::text::WindowsFonts;
use crate::white;
use oddsnap_core::file_name::{self, Facts};
use oddsnap_core::prompt::Prompt;
use oddsnap_recording::captions::LettersOf;
use oddsnap_recording::clock::SystemClock;
use oddsnap_recording::overlay::InputOverlay;
use oddsnap_recording::session::{improve, Done, Session, Step, What};
use oddsnap_recording::settings::{new_path, RecordingSettings};
use oddsnap_recording::source::{Drawn, FrameSource, OpenFrames, SoundSource, Sources};
use oddsnap_recording::windows::camera::WindowsCamera;
use oddsnap_recording::windows::input::Watcher;
use oddsnap_recording::windows::screen as recorded_screen;
use oddsnap_recording::windows::sound::Listener;
use oddsnap_uploads::Destination;
use oddsnap_recording::{Event, Format as Recorded, Report, Size};
use std::sync::atomic::AtomicBool;

/// Something about a recording from another thread. It brings a `News`.
pub(super) const NEWS: u32 = WM_APP + 5;
/// A short recording is often done before there was time to say so.
pub(super) const ENCODING: usize = 3;

/// An area has to be larger than this.
const SMALLEST: i32 = 10;

pub(super) enum News {
    /// It goes on without a sound or the camera.
    Lost(String),
    Step(Step),
    Finished(oddsnap_recording::Result<Finished>),
}

pub(super) struct Finished {
    done: Done,
    /// It is there, but not as small or with the captions that were wanted.
    unchanged: Option<String>,
}

/// What the area is chosen for, from the settings when that began.
pub(super) struct Wanted {
    formats: Vec<Recorded>,
    settings: RecordingSettings,
    ffmpeg: Option<PathBuf>,
    behind: HWND,
}

fn send_to(window: isize, news: News) {
    let news = Box::into_raw(Box::new(news));
    // SAFETY: as in `in_background`.
    unsafe {
        if PostMessageW(window as HWND, NEWS, 0, news as LPARAM) == 0 {
            drop(Box::from_raw(news));
        }
    }
}

fn report(app: &App) -> Report {
    let (window, log) = (TRAY_WINDOW.get() as isize, app.log.clone());
    Arc::new(move |event| match event {
        Event::Lost(what) => send_to(window, News::Lost(what.into())),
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
        let body = "It is free and only has to be installed once. GIF works without it.";
        return extras::tell_no_ffmpeg(app, "Video recording needs FFmpeg", body);
    }
    let Some(monitor) = Monitor::under_pointer() else { return };
    let Some((picture, area)) = app.grab(&monitor, true) else {
        return app.tell_error("Recording error", "OddSnap could not start recording. Try again, or check Settings -> Recording.", "");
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
    };
    let adjust = settings.adjust_area.then(|| [app.text("Record"), app.text("Cancel")]);
    // SAFETY: only asks which window that is.
    let behind = unsafe { GetForegroundWindow() };
    *app.wanted.borrow_mut() = Some(Wanted { formats, settings, ffmpeg, behind });
    app.area.set(area);
    app.sounds.prepare_record_start();
    let start = Start { tool: "rect", tip: &|_| String::new(), adjust, prompt: Some(prompt), settings: edit::settings_of_app(), words: edit::words() };
    app.overlay.open(&monitor, area, picture, &app.settings.borrow(), start);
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
        Watcher::start(marks).inspect_err(|why| report(Event::Log("recording.input", &why.to_string()))).ok()
    });
    let frames = drawn(plain_screen(app, area), area, settings.pointer && !app.made_up, marks);
    let mut sources = Sources::silent(frames);
    if format != Recorded::Gif && !app.made_up {
        let listen = |listener: Listener| Box::new(listener) as Box<dyn SoundSource>;
        sources.desktop = settings.desktop_audio.then(|| listen(Listener::desktop(settings.desktop_audio_id.clone())));
        sources.microphone = settings.microphone.then(|| listen(Listener::microphone(settings.microphone_id.clone())));
        let id = settings.camera_id.clone();
        sources.camera = settings.camera.map(|options| -> (oddsnap_recording::source::OpenCamera, _) {
            (Box::new(move || Ok(Box::new(WindowsCamera::open(id.as_deref())?))), options)
        });
    }
    let what = What { path, format, size: Size::new(area.w, area.h) };
    *app.improving.borrow_mut() = Some((settings.clone(), ffmpeg.clone()));
    // Before the start sound, which would be in the recording too.
    let held = sources.desktop.is_some().then(|| app.sounds.hold());
    app.sounds.play(Heard::RecordStart);
    let session = Session::start(ffmpeg, what, &settings, sources, clock, report)?;
    app.held.replace(held);
    Ok(Box::new((session, watcher)))
}

fn plain_screen(app: &App, area: Rect) -> OpenFrames {
    match app.made_up {
        true => made_up(area),
        false => recorded_screen::open(area, app.settings.borrow().compatible, white::level, report(app)),
    }
}

/// With the pointer, if the user wants it in pictures.
pub(super) fn screen(app: &App, area: Rect) -> OpenFrames {
    drawn(plain_screen(app, area), area, app.settings.borrow().show_pointer && !app.made_up, None)
}

/// The pointer, clicks and keys on top of the screen.
fn drawn(frames: OpenFrames, area: Rect, pointer: bool, marks: Option<Arc<InputOverlay>>) -> OpenFrames {
    if !pointer && marks.is_none() {
        return frames;
    }
    Box::new(move || {
        let mut fonts = WindowsFonts::default();
        let draw = move |pixels: &mut [u32], area: Rect| {
            if pointer {
                pointer::draw(pixels, area);
            }
            if let Some(moment) = marks.as_ref().and_then(|marks| marks.observe(area, Some(menu::pointer()))) {
                moment.paint(pixels, &mut fonts);
            }
        };
        Ok(Box::new(Drawn { frames: frames()?, area, draw }))
    })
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
    let wanted = app.improving.take();
    let held = app.held.take();
    match end {
        End::Cancelled => {}
        End::Failed(why) => {
            app.tell_error("Recording error", "OddSnap could not start recording. Try again, or check Settings -> Recording.", &why.to_string());
        }
        End::Discarded(session) => app.work(move |_| session.discard()),
        End::Stopped(session) => {
            // SAFETY: the window belongs to this thread.
            unsafe { SetTimer(TRAY_WINDOW.get(), ENCODING, 300, None) };
            let leaving = app.leaving.get();
            let (sounds, log) = (app.sounds.clone(), app.log.clone());
            let (data, program) = (app.program.places.data.clone(), app.program.copy.program.with_file_name(""));
            app.work(move |window| {
                let result = session.finish();
                drop(held);
                sounds.play(Heard::RecordStop);
                let result = result.map(|done| {
                    // Leaving has no time for more.
                    let unchanged = wanted.filter(|_| !leaving).and_then(|(settings, ffmpeg)| {
                        let tell = &mut |step| send_to(window, News::Step(step));
                        let mut speech = extras::listener(&settings, &data, &program, &log);
                        let speech = speech.as_mut().map(|(listener, folder)| (listener.as_mut() as &mut dyn oddsnap_recording::speech::Listener, folder.as_path()));
                        let improved = improve(&ffmpeg?, &done.path, &settings, speech, &mut LettersOf(&mut WindowsFonts::default()), tell, &mut |_| (), &AtomicBool::new(false))
                            .err();
                        improved.map(|why| why.to_string())
                    });
                    Finished { done, unchanged }
                });
                send_to(window, News::Finished(result));
            });
        }
    }
}

fn stop_waiting() {
    // SAFETY: the window belongs to this thread.
    unsafe { KillTimer(TRAY_WINDOW.get(), ENCODING) };
}

pub(super) fn is_encoding(app: &App) {
    stop_waiting();
    app.tell("Recording", "Encoding, please wait...");
}

pub(super) fn news(app: &App, news: News) {
    match news {
        News::Lost(what) => app.show(Message { kind: Kind::Error, title: app.text("Recording"), body: app.text(&what), ..Default::default() }),
        News::Step(step) => {
            stop_waiting();
            let body = if step == Step::Captions { "Writing captions..." } else { "Making it smaller..." };
            app.tell("Finishing your recording", body);
        }
        News::Finished(Err(why)) => {
            stop_waiting();
            app.tell_error("Recording error", "OddSnap could not finish the recording. Try again, or check Settings -> Recording.", &why.to_string());
        }
        News::Finished(Ok(Finished { done, unchanged })) => {
            stop_waiting();
            finished(app, done, unchanged);
        }
    }
}

/// Puts it in history.
pub(super) fn track(app: &App, path: &Path) {
    let (name, log) = (path.to_string_lossy().into_owned(), app.log.clone());
    app.history.jobs().run(move |history| {
        if let Err(why) = history.track_recording(&name) {
            log.error(&format!("history.track-recording: {why}"));
        }
    });
}

fn finished(app: &App, done: Done, unchanged: Option<String>) {
    let path = done.path;
    if app.settings.borrow().history {
        track(app, &path);
    }
    if app.leaving.get() {
        return;
    }
    let is_gif = Recorded::of(&path) == Recorded::Gif;
    let copied = clipboard::copy_file(TRAY_WINDOW.get(), &path);
    if done.ended_early {
        let body = "The recording stopped early, for example because the disk is full. What was recorded until then is saved.";
        return app.tell_error("Recording error", body, "");
    }
    if let Some(why) = unchanged {
        app.log.error(&format!("recording.finish: {why}"));
        return app.show(Message { kind: Kind::Error, title: app.text("The recording was saved without changes"), body: why, ..Default::default() });
    }
    let values = app.values.borrow();
    let uploads = values.is_on(if is_gif { "AutoUploadGifs" } else { "AutoUploadVideos" }) && upload::destination(&values) != Destination::None;
    drop(values);
    if uploads {
        return upload::send(app, path);
    }
    let title = app.text(if is_gif { "GIF recorded" } else { "Video recorded" });
    let body = app.text(if copied { "File copied to clipboard" } else { "Saved; clipboard copy failed" });
    app.sounds.play(Heard::Capture);
    match done.picture {
        Some(picture) => {
            let settings = app.settings.borrow().clone();
            if let Some(window) = preview::show_titled(Rc::new(picture), (&title, &body), &settings, false) {
                preview::saved(window, Some(path));
            }
        }
        None => app.show_quietly_with(Message { title, body, ..Default::default() }, &path),
    }
}

impl App {
    /// Something slow that has to be over before the program ends. It gets the window for its messages.
    pub(super) fn work(&self, act: impl FnOnce(isize) + Send + 'static) {
        let window = TRAY_WINDOW.get() as isize;
        let mut working = self.working.borrow_mut();
        working.retain(|thread| !thread.is_finished());
        working.push(std::thread::spawn(move || act(window)));
    }
}

/// Before the program ends: saves what is recorded now, and waits until everything is written.
pub(super) fn leave(app: &App) {
    app.leaving.set(true);
    recording::stop();
    for thread in app.working.take() {
        let _ = thread.join();
    }
    // What they had to say, so it gets into history.
    // SAFETY: an ordinary message loop.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while PeekMessageW(&mut message, TRAY_WINDOW.get(), NEWS, NEWS, PM_REMOVE) != 0 {
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_recording::overlay::{Keys, CONTROL};
    use std::time::{Duration, Instant};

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
        let frames = drawn(made_up(area), area, false, Some(marks));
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
