//! Tests of all of it together, with made-up programs and servers.

use crate::testing::{broke, said, wait_for, Folder, MadeUp, MadeUpComputer, Offline, Server, Set};
use crate::{lock, Engine, Event, Kind, Log, Page, Ran, Step, ToTranslate};
use oddsnap_recording::speech::Model;
use oddsnap_uploads::Stop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

const FFMPEG: &str = "ffmpeg version 8.0-essentials_build-www.gyan.dev Copyright (c) 2000-2026";
const LIST: &str = " -V:3.14 *        C:\\Python314\\python.exe\r\n -V:3.13          C:\\Python313\\python.exe\r\n";

fn message(title: &str, text: &str) -> (String, String) {
    (title.to_owned(), text.to_owned())
}

/// What the programs of this computer say, without Python when `has_python` is false.
fn usual(line: &str, has_python: bool) -> Ran {
    match line {
        _ if line.starts_with("ffmpeg ") => said(FFMPEG),
        _ if line.ends_with("--list-paths") && has_python => said(LIST),
        _ if line.ends_with("-3.13 --version") => said("Python 3.13.5\r\n"),
        _ if line.starts_with("winget search") => said("Name Id Version\r\nFFmpeg Gyan.FFmpeg.Essentials 9.0.2\r\n"),
        _ if line.starts_with("winget list") => said("No package was found.\r\n"),
        _ => broke(1, ""),
    }
}

fn set(folder: Folder, answer: impl Fn(&str, &Stop) -> Ran + Send + Sync + 'static) -> Set {
    Set::new(folder, MadeUp::new(answer), MadeUpComputer::default(), Offline)
}

#[test]
fn versions_are_looked_up_and_checked() {
    let folder = Folder::new();
    folder.write("ffmpeg.exe", b"");
    let set = set(folder, |line, _| usual(line, true));
    assert_eq!(set.row("ffmpeg", "ffmpeg"), (Some("Checking...".into()), 4, false));
    set.extras.opened(Page::About);
    set.wait_for_row("ffmpeg", "ffmpeg", ("Version 8.0 · Update available", 2, true));
    set.wait_for_row("python", "python", ("Version 3.13.5 · Up to date", 0, true));
    assert_eq!(set.programs.was_asked("winget list --id Python.Python.3.13 --upgrade-available --exact"), 1);

    // Opened again it only looks if they are still there.
    set.extras.opened(Page::About);
    wait_for("the second look", || set.programs.was_asked("ffmpeg -hide_banner") == 2);
    set.wait_for_row("ffmpeg", "ffmpeg", ("Version 8.0 · Update available", 2, true));
    assert_eq!(set.programs.was_asked("winget"), 2);

    // This one was put there by hand.
    assert!(set.extras.act("ffmpeg"));
    assert!(lock(&set.events).contains(&Event::OpenWeb("https://ffmpeg.org/download.html")));
    assert_eq!(set.programs.was_asked("winget upgrade"), 0);
    assert!(set.extras.act("python"));
    wait_for("a check", || set.programs.was_asked("winget") == 4);
    assert!(!set.extras.act("uninstall") && set.extras.button("uninstall").is_none() && set.extras.live("update").is_none());
}

#[test]
fn a_check_that_fails_says_so() {
    let folder = Folder::new();
    folder.write("ffmpeg.exe", b"");
    let set = set(folder, |line, _| if line.starts_with("winget") { broke(5, "no network") } else { usual(line, false) });
    set.extras.opened(Page::About);
    set.wait_for_row("ffmpeg", "ffmpeg", ("Version 8.0 · Update check failed", 0, true));
    set.wait_for_row("python", "python", ("Not installed", 1, true));
}

#[test]
fn python_of_the_store_is_updated_by_the_store() {
    let programs = MadeUp::new(|line, _| match line {
        _ if line.ends_with("--list-paths") => said(" -V:3.13 * C:\\Program Files\\WindowsApps\\Python.3.13\\python.exe"),
        _ => usual(line, true),
    });
    let set = Set::new(Folder::new(), programs, MadeUpComputer { has_store_update: true, ..Default::default() }, Offline);
    set.extras.opened(Page::About);
    set.wait_for_row("python", "python", ("Version 3.13.5 · Update available", 2, true));
    assert_eq!(set.extras.page("python"), Some("https://apps.microsoft.com/detail/9pnrbtzxmb4z"));
    set.extras.act("python");
    wait_for("the message", || set.messages() == [message("Python is ready", "It is up to date.")]);
    assert_eq!(set.programs.was_asked("winget upgrade"), 0);
}

#[test]
fn ffmpeg_is_installed_with_its_progress() {
    let folder = Folder::new();
    let (go_on, wait) = channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let (ffmpeg, temporary) = (folder.path("ffmpeg.exe"), folder.path("temp/WinGet/Gyan.FFmpeg.Essentials.9.0.2/DO1.tmp"));
    std::fs::create_dir_all(temporary.parent().unwrap()).unwrap();
    let set = set(folder, move |line, _| {
        if line.starts_with("winget install --id Gyan.FFmpeg.Essentials") {
            std::fs::write(&temporary, vec![0; 2_000_000]).unwrap();
            lock(&wait).recv().unwrap();
            std::fs::write(&ffmpeg, b"").unwrap();
            // It is there, so this does not matter.
            return broke(1, "");
        }
        usual(line, true)
    });
    set.extras.opened(Page::Recording);
    wait_for("a look", || set.extras.has_ffmpeg() == Some(false));
    assert_eq!(set.row("ffmpeg-install", "install-ffmpeg"), (None, 0, true));
    set.extras.act("install-ffmpeg");
    // The second half of a double-click. Later it would cancel.
    set.extras.act("install-ffmpeg");
    set.extras.install_ffmpeg();
    set.wait_for_row("ffmpeg-install", "install-ffmpeg", ("Downloading... 50%", 1, true));
    go_on.send(()).unwrap();
    wait_for("FFmpeg", || set.extras.has_ffmpeg() == Some(true));
    let expected = [message("Installing FFmpeg", "This can take a minute. You can keep working."), message("FFmpeg is ready", "You can record MP4, WebM and MKV now.")];
    wait_for("both messages", || set.messages() == expected);
    assert_eq!(set.programs.was_asked("winget install"), 1);
}

#[test]
fn an_install_of_ffmpeg_can_fail_or_be_canceled() {
    let hangs = Arc::new(AtomicBool::new(false));
    let is_hanging = hangs.clone();
    let set = set(Folder::new(), move |_, stop| {
        wait_for("a stop", || !is_hanging.load(Ordering::Relaxed) || stop.is_over());
        broke(7, "no")
    });
    set.extras.act("install-ffmpeg");
    wait_for("the end", || set.messages().len() == 2);
    assert_eq!(set.messages()[1], message("FFmpeg was not installed", "Windows could not install it. You can download it yourself instead."));
    assert!(!set.extras.is_installing_ffmpeg());

    hangs.store(true, Ordering::Relaxed);
    set.extras.act("install-ffmpeg");
    std::thread::sleep(Duration::from_millis(750));
    set.extras.act("install-ffmpeg");
    wait_for("the end", || !set.extras.is_installing_ffmpeg());
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(set.messages().len(), 3);
}

/// Linux and macOS download FFmpeg themselves.
#[test]
#[cfg_attr(target_arch = "x86", ignore = "Linux and macOS have no 32-bit version")]
fn ffmpeg_elsewhere_is_downloaded_and_only_kept_when_it_is_the_right_one() {
    for kind in [Kind::Linux, Kind::Mac] {
        let server = Server::new(|path| {
            assert!(path.starts_with("/files.pythonhosted.org/packages/") && path.contains("/imageio_ffmpeg-0.8.2-py3-none-"));
            (200, 1000, vec![1; 1000])
        });
        let programs = MadeUp::new(|_, _| panic!("no program is needed for this"));
        let set = Set::new(Folder::new(), programs, MadeUpComputer { kind, ..Default::default() }, server);
        set.extras.act("install-ffmpeg");
        wait_for("the end", || set.messages().len() == 2);
        assert_eq!(set.messages()[1], message("FFmpeg was not installed", "Windows could not install it. You can download it yourself instead."));
        let said = "download exit=-1 The download was damaged. Try again. ";
        assert!(lock(&set.events).contains(&Event::Log(Log { is_error: false, about: "ffmpeg.install", text: said.into() })));
        assert_eq!(std::fs::read_dir(set.folder.path("data")).unwrap().count(), 0);
    }
}

#[test]
fn elsewhere_versions_are_shown_and_the_system_updates_them() {
    let folder = Folder::new();
    folder.write("data/ffmpeg", b"");
    let programs = MadeUp::new(|line, _| match line {
        _ if line.starts_with("ffmpeg ") => said("ffmpeg version n8.0.1 Copyright"),
        _ if line.starts_with("python3 -c") => said("3.14\n"),
        _ if line.starts_with("python3.12 -c") => said("3.12\n"),
        "python3.12 --version" => said("Python 3.12.7\n"),
        _ => broke(1, ""),
    });
    let has = ["/usr/bin/python3", "/usr/local/bin/python3.12", "/usr/bin/apt-get"].map(PathBuf::from).to_vec();
    let set = Set::new(folder, programs, MadeUpComputer { kind: Kind::Linux, has: has.into(), ..Default::default() }, Offline);
    set.extras.opened(Page::About);
    set.wait_for_row("ffmpeg", "ffmpeg", ("Version 8.0.1", 0, true));
    set.wait_for_row("python", "python", ("Version 3.12.7 · Up to date", 0, true));
    assert_eq!(set.programs.was_asked("winget") + set.programs.was_asked("py -"), 0);
}

#[test]
fn elsewhere_python_comes_from_the_package_manager() {
    for (kind, manager, asked, name) in [
        (Kind::Mac, "/opt/homebrew/bin/brew", "brew install python@3.13", "macOS"),
        (Kind::Linux, "/usr/bin/dnf", "pkexec /usr/bin/dnf install -y python3", "The system"),
    ] {
        for works in [true, false] {
            let computer = Arc::new(MadeUpComputer { kind, has: vec![manager.into()].into(), ..Default::default() });
            let (after, manager) = (computer.clone(), PathBuf::from(manager));
            let programs = MadeUp::new(move |line, _| match line {
                _ if line == asked => {
                    if works {
                        lock(&after.has).push(manager.with_file_name("python3.13"));
                    }
                    // It is there, so this does not matter.
                    broke(1, "no")
                }
                _ if line.starts_with("python3.13 -c") => said("3.13\n"),
                _ => broke(1, "strange"),
            });
            let log = Arc::new(std::sync::Mutex::new(Vec::new()));
            let told = log.clone();
            let here = crate::Here {
                programs: programs.clone(),
                computer,
                translate: Arc::new(oddsnap_uploads::english),
                temporary: PathBuf::new(),
                tell: Arc::new(move |event| lock(&told).push(event)),
            };
            let mut progress = Vec::new();
            let done = crate::python::Installer::default().ensure(&here, &mut |text| progress.push(text.to_owned()), &Stop::default());
            assert_eq!((progress, programs.was_asked(asked)), (vec!["This can take a minute. You can keep working.".to_owned()], 1));
            if works {
                assert_eq!(done.unwrap().unwrap().version, "3.13");
                assert!(lock(&log).is_empty());
            } else {
                let text = format!("{name} could not install Python. Get Python 3.13 from python.org and try again.");
                assert_eq!(done, Err(crate::Error::Other(text)));
                assert_eq!(lock(&log).len(), 1);
            }
        }
    }
}

/// Python packages and models that are only empty files.
fn make_translators(folder: &Folder) -> impl Fn(&str, &Stop) -> Ran + Send + Sync + 'static {
    let data: PathBuf = folder.path("data");
    let has_python = AtomicBool::new(false);
    move |line, _| {
        let write = |path: &str, bytes: usize| {
            let path = data.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![b' '; bytes]).unwrap();
        };
        match line {
            _ if line.starts_with("winget install --id Python.Python.3.13") => {
                has_python.store(true, Ordering::Relaxed);
                said("")
            }
            _ if line.contains("-m venv") => {
                let name = if line.contains("argos") { "argos" } else { "translate-local" };
                write(&format!("{name}/env/{}", if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" }), 1);
                said("")
            }
            _ if line.contains("TransformersConverter") => {
                write("translate-local/m2m100_ct2/model.bin", 1 << 20);
                write("translate-local/tokenizer/tokenizer_config.json", 2);
                std::fs::write(data.join("translate-local/runtime.version"), "m2m100-418m-ct2-v2").unwrap();
                said("ok")
            }
            _ if line.contains("-m pip install") => said(""),
            _ => usual(line, has_python.load(Ordering::Relaxed)),
        }
    }
}

fn to_translate(engine: Engine, from: &str, key: &str) -> ToTranslate {
    let [text, from, to, reads, google_key] = ["a & b?", from, "auto", "de-AT", key].map(str::to_owned);
    ToTranslate { text, from, to, reads, engine, google_key }
}

fn translate(set: &Set, what: ToTranslate) -> Receiver<Step> {
    let (report, steps) = channel();
    set.extras.translate(what, move |step| report.send(step).unwrap()).unwrap();
    steps
}

#[test]
fn translators_are_installed_used_and_removed() {
    let folder = Folder::new();
    let answer = make_translators(&folder);
    let set = set(folder, answer);
    let missing = translate(&set, to_translate(Engine::Local, "auto", ""));
    let text = "Error: Open-source local translation is not installed. Install it in Settings -> OCR.";
    assert_eq!(missing.iter().collect::<Vec<_>>(), [Step::Checking, Step::Failed(text.into())]);
    for (engine, live, action, folder, ready, removed) in [
        (Engine::Local, "local-translation", "install-local-translation", "translate-local", ("Open-source local ready", "Installed the local translator."), ("Open-source local removed", "Removed the local translator.")),
        (Engine::Argos, "argos", "install-argos", "argos", ("Argos ready", "Installed Argos Translate."), ("Argos removed", "Removed Argos Translate.")),
    ] {
        let has_told = |title: &str, text: &str| set.messages().contains(&message(title, text));
        if engine == Engine::Local {
            assert_eq!(set.row(live, action), (Some("Checking install state...".into()), 0, false));
        }
        set.extras.opened(Page::Translation);
        set.wait_for_row(live, action, ("Not installed", 0, true));
        assert!(set.extras.act(action));
        set.wait_for_row(live, action, ("Installed", 2, true));
        wait_for("a message", || has_told(ready.0, ready.1));
        assert!(lock(&set.events).contains(&Event::UseTranslator(engine)));

        let done: Vec<Step> = translate(&set, to_translate(engine, "en-US", "")).iter().collect();
        assert_eq!(done, [Step::Checking, Step::Translating, Step::Done(r#"["a & b?","en","de"]"#.into())]);

        // It asks before this. Removing it can't be stopped.
        assert!(set.extras.act(action));
        set.wait_for_row(live, action, ("Not installed", 0, true));
        wait_for("a message", || has_told(removed.0, removed.1));
        assert!(!set.folder.path("data").join(folder).exists());
    }
    // Only the first one had to get Python.
    assert_eq!(set.programs.was_asked("winget install"), 1);
    assert_eq!(set.programs.was_asked("-m pip install --disable-pip-version-check ctranslate2==4.7.1 transformers==5.5.4"), 1);
    assert_eq!(set.programs.was_asked("-m pip install --disable-pip-version-check argostranslate==1.11.0"), 1);
    let python = crate::python::python_in(&PathBuf::from("translate-local").join("env")).to_string_lossy().into_owned();
    assert!(lock(&set.programs.asked).iter().any(|line| line.starts_with("open ") && line.ends_with(&*python)));

    let auto = translate(&set, to_translate(Engine::Argos, "auto", ""));
    let text = "Error: Argos Translate does not support auto-detect. Pick a source language or use Google Translate.";
    assert_eq!(auto.iter().last(), Some(Step::Failed(text.into())));
    assert!(set.extras.translate(ToTranslate { text: " \n".into(), ..to_translate(Engine::Local, "", "") }, |_| ()).is_err());
}

#[test]
fn broken_packages_of_a_translator_are_installed_again() {
    let folder = Folder::new();
    let answer = make_translators(&folder);
    let set = set(folder, answer);
    for (engine, live, action, package) in [
        (Engine::Local, "local-translation", "install-local-translation", "ctranslate2==4.7.1"),
        (Engine::Argos, "argos", "install-argos", "argostranslate==1.11.0"),
    ] {
        let installs = || set.programs.was_asked(&format!("-m pip install --disable-pip-version-check {package}"));
        set.extras.opened(Page::Translation);
        set.wait_for_row(live, action, ("Not installed", 0, true));
        assert!(set.extras.act(action));
        set.wait_for_row(live, action, ("Installed", 2, true));

        set.programs.lacks_packages.store(true, Ordering::Relaxed);
        assert!(matches!(translate(&set, to_translate(engine, "en-US", "")).iter().last(), Some(Step::Failed(_))));
        set.programs.lacks_packages.store(false, Ordering::Relaxed);
        set.extras.opened(Page::Translation);
        set.wait_for_row(live, action, ("Not installed", 0, true));
        assert_eq!(installs(), 1);
        assert!(set.extras.act(action));
        set.wait_for_row(live, action, ("Installed", 2, true));
        assert_eq!(installs(), 2);
        let done = translate(&set, to_translate(engine, "en-US", "")).iter().last();
        assert!(matches!(done, Some(Step::Done(_))), "{done:?}");
    }
}

#[test]
fn an_install_of_a_translator_can_fail_or_be_canceled() {
    let hangs = Arc::new(AtomicBool::new(true));
    let is_hanging = hangs.clone();
    let folder = Folder::new();
    let make = make_translators(&folder);
    let set = set(folder, move |line, stop| {
        if line.contains("-m pip install") {
            wait_for("a stop", || !is_hanging.load(Ordering::Relaxed) || stop.is_over());
            return broke(1, "no space");
        }
        make(line, stop)
    });
    let row = ("local-translation", "install-local-translation");
    set.extras.opened(Page::Translation);
    set.wait_for_row(row.0, row.1, ("Not installed", 0, true));
    set.extras.act(row.1);
    set.wait_for_row(row.0, row.1, ("Installing local translation dependencies...", 1, true));
    std::thread::sleep(Duration::from_millis(750));
    set.extras.act(row.1);
    set.wait_for_row(row.0, row.1, ("Not installed", 0, true));
    assert!(!set.folder.path("data/translate-local/env").exists() && set.messages().is_empty());

    hangs.store(false, Ordering::Relaxed);
    set.extras.act(row.1);
    set.wait_for_row(row.0, row.1, ("That didn't work. Please try again. Details were logged.", 0, true));
    let text = "Check Settings and retry Open-source local translation.\nno space";
    wait_for("a message", || set.messages() == [message("Open-source local install failed", text)]);
}

#[test]
fn what_an_older_version_installed_is_found() {
    let folder = Folder::new();
    folder.write("data/argos/runtime.marker", b"argostranslate==1.11.0");
    folder.write("data/translate-local/m2m100_ct2/model.bin", &[0; 1 << 20]);
    folder.write("data/translate-local/tokenizer/tokenizer_config.json", b"{}");
    folder.write("data/translate-local/runtime.version", b"m2m100-418m-ct2-v2\r\n");
    let set = set(folder, |_, _| panic!("no program is needed for this"));
    set.extras.opened(Page::Translation);
    set.wait_for_row("local-translation", "install-local-translation", ("Installed", 2, true));
    set.wait_for_row("argos", "install-argos", ("Installed", 2, true));
}

#[test]
fn google_translates_and_its_key_stays_secret() {
    const KEY: &str = "se cret/+1";
    let server = Server::new(|path| {
        assert_eq!(path, "/translation.googleapis.com/language/translate/v2?key=se%20cret%2F%2B1");
        static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let (status, body) = match NUMBER.fetch_add(1, Ordering::Relaxed) {
            0 => (200, r#"{"data":{"translations":[{"translatedText":"a und b?"}]}}"#),
            1 => (403, r#"{"error":{"message":"Bad key se cret/+1 in key=se%20cret%2F%2B1"}}"#),
            2 => (500, ""),
            _ => (200, "<html>"),
        };
        (status, body.len(), body.into())
    });
    let set = Set::new(Folder::new(), MadeUp::new(|_, _| Ran::default()), MadeUpComputer::default(), server.clone());
    let ask = |from| translate(&set, to_translate(Engine::Google, from, KEY)).iter().last().unwrap();
    assert_eq!(ask("auto"), Step::Done("a und b?".into()));
    assert_eq!(ask("fr"), Step::Failed("Error: Bad key [redacted] in key=[redacted]".into()));
    assert_eq!(ask("fr"), Step::Failed("Error: Google Translate request failed (500).".into()));
    assert!(matches!(ask("fr"), Step::Failed(_)));
    let asked = lock(&server.asked);
    assert!(asked[0].to_lowercase().contains("content-type: application/x-www-form-urlencoded\r\n"));
    assert!(asked[0].ends_with("\r\n\r\nq=a+%26+b%3F&target=de&format=text"), "{}", asked[0]);
    assert!(asked[1].ends_with("q=a+%26+b%3F&target=de&source=fr&format=text"));
    assert!(lock(&set.events).iter().all(|event| !format!("{event:?}").contains("cret")));

    let none = translate(&set, to_translate(Engine::Google, "", " ")).iter().last();
    assert_eq!(none, Some(Step::Failed("Error: Google Translate API key not set. Add it in Settings -> OCR.".into())));
}

#[test]
fn the_speech_model_is_downloaded_and_checked() {
    let server = Server::new(|path| {
        assert!(path.starts_with("/huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-"));
        // The second one never ends.
        if path.ends_with("small-q5_1.bin") { (200, 190_085_487, vec![1; 20_000_000]) } else { (200, 3_000_000, vec![1; 3_000_000]) }
    });
    let set = Set::new(Folder::new(), MadeUp::new(|_, _| Ran::default()), MadeUpComputer::default(), server);
    let live = || set.extras.live("speech-model");
    set.extras.want_speech_model(false, Model::Fast);
    assert!(!set.extras.is_loading_speech_model() && live().is_none());
    set.extras.want_speech_model(true, Model::Fast);
    let failed = "The speech model could not be downloaded. Turn this off and on to try again.";
    wait_for("the end", || live().as_deref() == Some(failed));
    let damaged = Event::Log(Log { is_error: true, about: "settings.caption-model", text: "The download was damaged. Try again.".into() });
    assert!(lock(&set.events).contains(&damaged));

    set.extras.want_speech_model(true, Model::Accurate);
    wait_for("some of it", || live().as_deref() == Some("Downloading the speech model, 10%"));
    assert!(set.extras.is_loading_speech_model());
    // The app ends.
    let start = std::time::Instant::now();
    set.extras.close(Duration::from_secs(10));
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    assert_eq!(std::fs::read_dir(set.folder.path("data/captions")).unwrap().count(), 0);
}

/// Asks the real programs of this computer for their versions, which changes nothing and needs no network.
#[test]
#[cfg(windows)]
fn this_computer() {
    let folder = Folder::new();
    let finder = oddsnap_recording::ffmpeg::Finder::new(Vec::new());
    let here = crate::Here {
        programs: Arc::new(crate::System),
        computer: Arc::new(crate::ThisComputer),
        translate: Arc::new(oddsnap_uploads::english),
        temporary: folder.path("temp"),
        tell: Arc::new(|event| panic!("{event:?}")),
    };
    let stop = Stop::default();
    let ffmpeg = crate::dependencies::ffmpeg(&here, &move || finder.find(), &stop).unwrap();
    let python = crate::dependencies::python(&here, &stop).unwrap();
    println!("{ffmpeg:?} {python:?}");
    assert!([ffmpeg, python].into_iter().flatten().all(|found| found.version.starts_with(|first: char| first.is_ascii_digit() || first == 'N')));
}
