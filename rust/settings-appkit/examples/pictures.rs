//! Opens every page, the captures and every small window with made-up facts, and saves a picture of each.
//!
//! `pictures <folder> [--dark] [--language ar]`
//!
//! The windows can be seen while it runs. macOS takes the pictures when the program may record the screen, because only
//! those have the glass and the thumbnails in them. Otherwise the windows draw themselves.

#[cfg(target_os = "macos")]
mod program {
    use objc2::MainThreadMarker;
    use objc2_app_kit::*;
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary};
    use oddsnap_core::image::Image;
    use oddsnap_gallery::{Data, Indexer, Source, Tab};
    use oddsnap_history::{Entry, Kind, Moment, Note, NoteKind};
    use oddsnap_languages::Texts;
    use oddsnap_pages::{App, ButtonState, Choice, Fact, Here, More, Saving, Secrets, System, Usual, Values};
    use oddsnap_panels::{how_it_works, Event, News, Panel, Reading, Setup, Smaller, View};
    use oddsnap_settings_appkit as window;
    use serde_json::json;
    use std::cell::RefCell;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// Not encryption. The real app uses the keychain.
    struct Turned;

    impl Secrets for Turned {
        fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
            Some(plain.iter().map(|b| !b).collect())
        }
        fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
            self.protect(kept)
        }
    }

    struct Pretend {
        texts: Rc<Texts>,
        path: PathBuf,
    }

    impl App for Pretend {
        fn texts(&self) -> Rc<Texts> {
            self.texts.clone()
        }
        fn here(&self) -> Here {
            Here { system: System::Mac, facts: vec![Fact::HasMicrophone, Fact::HasAudioOutput] }
        }
        fn secrets(&self) -> &dyn Secrets {
            &Turned
        }
        fn save(&self, values: &mut Values) -> Saving {
            if values.save(&self.path).is_ok() { Saving::Done } else { Saving::Failed }
        }
        fn wave(&self) -> Option<(Vec<(f64, f64)>, bool)> {
            Some(((0..24).map(|n| (4.0 + f64::from(n * 7 % 17), if n < 8 { 1.0 } else { 0.0 })).collect(), false))
        }
        fn more(&self, more: More) -> Vec<Choice> {
            let names: &[&str] = match more {
                More::Microphones => &["Headset", "MacBook microphone"],
                More::AudioOutputs => &["Speakers"],
                More::Cameras => &[],
                More::ReadingLanguages => &["English", "Dutch"],
            };
            names.iter().map(|name| Choice { label: (*name).to_owned(), value: json!(name), is_name: true }).collect()
        }
        fn live(&self, _: &str) -> Option<String> {
            None
        }
        fn button(&self, _: &str) -> ButtonState {
            ButtonState::default()
        }
        fn act(&self, action: &str) {
            println!("act {action}");
        }
        fn open_web(&self, address: &str) {
            println!("web {address}");
        }
        fn tell(&self, title: &str, text: &str) {
            println!("tell {title}: {text}");
        }
    }

    struct Files(PathBuf);

    impl Source for Files {
        fn place(&self, entry: &Entry) -> Option<PathBuf> {
            Some(self.0.join(format!("small {}", entry.file_name)))
        }
        fn ffmpeg(&self, _: &[OsString], _: Duration) -> bool {
            false
        }
    }

    /// A day has so many of these.
    const DAY: i64 = 864_000_000_000;
    const START: i64 = 638_700_000_000_000_000;

    struct Captures(PathBuf);

    impl Captures {
        fn files(&self, kind: Kind, ending: &str, count: i32) -> Data {
            let entry = |n: i32| {
                let file_name = format!("Capture {n}.{ending}");
                Arc::new(Entry {
                    path: self.0.join(&file_name).to_string_lossy().into_owned(),
                    file_name,
                    captured_at: Moment(START - i64::from(n) * DAY / 5),
                    width: 1280,
                    height: 720,
                    size: 240_000 + i64::from(n) * 1000,
                    kind,
                    upload_url: (n % 4 == 1).then(|| "https://example.com/a.png".to_owned()),
                    upload_provider: (n % 4 == 1).then(|| "Imgur".to_owned()),
                    upload_error: (n % 9 == 4).then(|| "No connection".to_owned()),
                })
            };
            Data::Files { entries: (0..count).map(entry).collect(), elsewhere: false }
        }
    }

    impl window::Shelf for Captures {
        fn load(&self, tab: Tab, answer: window::Answer<Option<Data>>) {
            let notes = |all: &[(&str, &str)]| {
                let note = |(n, (text, format)): (usize, &(&str, &str))| Note::new(text, format, Moment(START - n as i64 * DAY / 3));
                Data::Notes(all.iter().enumerate().map(note).collect())
            };
            let long = "A long text that was read from the screen. ".repeat(20);
            answer(Some(match tab {
                Tab::Images => self.files(Kind::Image, "png", 2000),
                Tab::Videos => self.files(Kind::Video, "mp4", 7),
                Tab::Stickers => self.files(Kind::Sticker, "png", 9),
                Tab::Text => notes(&[("Hello", ""), (&long, ""), ("\u{645}\u{631}\u{62d}\u{628}\u{627}", "")]),
                Tab::Colors => notes(&[("FF8800", ""), ("0B2FB8", ""), ("FFFFFF", "")]),
                Tab::Codes => notes(&[("https://example.com", "QR_CODE"), ("4006381333931", "EAN_13")]),
            }));
        }
        fn look_at_files(&self, _: bool) {}
        fn look_again_after(&self, _: usize) -> Duration {
            Duration::from_secs(60)
        }
        fn indexer(&self) -> Option<Arc<Indexer>> {
            None
        }
        fn pictures(&self) -> Arc<dyn Source> {
            Arc::new(Files(self.0.clone()))
        }
        fn is_uploading(&self, _: &Entry) -> bool {
            false
        }
        fn act(&self, action: oddsnap_gallery::Action, entry: &Arc<Entry>) {
            println!("{action:?} {}", entry.file_name);
        }
        fn copy_note(&self, _: NoteKind, text: &str) {
            println!("copy {text}");
        }
        fn open_link(&self, link: &str) {
            println!("web {link}");
        }
        fn drag(&self, entry: &Arc<Entry>) {
            println!("gone {}", entry.file_name);
        }
        fn delete(&self, what: window::Delete) {
            println!("{what:?}");
        }
    }

    struct Still(View);

    impl Panel for Still {
        fn view(&self) -> View {
            self.0.clone()
        }
        fn event(&self, id: &str, event: Event) {
            println!("{id} {event:?}");
        }
        fn picture(&self, width: i32, _: f64) -> Option<Image> {
            Some(colors(width, width * 9 / 16, 3))
        }
    }

    fn colors(width: i32, height: i32, n: i32) -> Image {
        let pixel = |i: i32| 0xFF00_0000 | ((n * 40 % 256) << 16 | (i % width * 255 / width) << 8 | (i / width * 255 / height)) as u32;
        Image { width, height, pixels: (0..width * height).map(pixel).collect() }
    }

    fn wait(app: &NSApplication, seconds: f64) {
        let start = Instant::now();
        while start.elapsed().as_secs_f64() < seconds {
            let until = NSDate::dateWithTimeIntervalSinceNow(0.02);
            // SAFETY: the mode is one of the system.
            let event = unsafe { app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), NSDefaultRunLoopMode, true) };
            if let Some(event) = event {
                app.sendEvent(&event);
            }
        }
    }

    fn save(number: Option<u64>, whole: Option<objc2::rc::Retained<NSView>>, to: &Path) {
        let number = number.expect("the window is open");
        // -x makes no sound, -o leaves the shadow out.
        let taken = Command::new("screencapture").args(["-x", "-o", &format!("-l{number}")]).arg(to).status();
        if taken.is_ok_and(|status| status.success()) && to.exists() {
            return println!("{} from the screen", to.display());
        }
        let view = whole.expect("the window has something in it");
        let bounds = view.bounds();
        let picture = view.bitmapImageRepForCachingDisplayInRect(bounds).expect("there is room for a picture");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &picture);
        // SAFETY: it needs no properties.
        let bytes = unsafe { picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
        std::fs::write(to, bytes.expect("it can be a PNG").to_vec()).expect("the folder can be written to");
        println!("{} drawn by itself", to.display());
    }

    fn panels(texts: &Texts, values: &Values) -> Vec<(&'static str, View)> {
        let mut all = vec![
            ("reading", Reading::new("The text\nof a screenshot".into(), values, "en").view(texts, 0.0)),
            ("smaller", Smaller::new(24_000_000, true, '.').view(texts)),
            ("how", how_it_works(texts, 0.0)),
        ];
        let note = |text: &str, label: &str, is_heading: bool| oddsnap_panels::Note { text: text.into(), label: label.into(), is_heading };
        all.push(("news", News(vec![note("New", "", true), note("Something that is new in this version, and a bit longer.", "Settings:", false)]).view(texts)));
        let mut setup = Setup::default();
        for name in ["setup-1", "setup-2", "setup-3", "setup-4"] {
            all.push((name, setup.view(values, texts, 0.0, true)));
            setup.event("next", Event::Pressed, 0.0);
        }
        all
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let folder = PathBuf::from(args.first().expect("a folder for the pictures"));
        let language = args.iter().position(|a| a == "--language").and_then(|i| args.get(i + 1)).map_or("en", String::as_str);
        let dark = args.iter().any(|a| a == "--dark");
        let captures = folder.join("captures");
        std::fs::create_dir_all(&captures).expect("the folder can be written to");
        for n in 0..40 {
            let bytes = colors(320, 180, n).png().expect("it can be a PNG");
            for name in [format!("Capture {n}.png"), format!("small Capture {n}.png"), format!("small Capture {n}.mp4")] {
                std::fs::write(captures.join(name), &bytes).expect("the folder can be written to");
            }
        }

        let here = MainThreadMarker::new().expect("this is the main thread");
        let app = NSApplication::sharedApplication(here);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app.finishLaunching();
        let texts = Rc::new(Texts::new(language, "en"));
        let path = folder.join("settings.json");
        let values = Rc::new(RefCell::new(Values::open(&path, Usual { folder: captures.clone(), portable: false })));
        window::set_history(Rc::new(Captures(captures)));
        for page in oddsnap_pages::pages() {
            let app_of = Rc::new(Pretend { texts: texts.clone(), path: path.clone() });
            let start = window::Start { app: app_of, values: values.clone(), page: Some(page.title), version: "v0.0.1".into(), dark: Some(dark) };
            window::open(start).expect("the window opens");
            wait(&app, 0.8);
            let save_as = |name: &str| save(window::handle(), window::pictures::whole(), &folder.join(format!("{name}.png")));
            if page.title != "History" {
                save_as(page.title);
                continue;
            }
            for tab in Tab::ALL {
                window::pictures::show_captures(tab);
                wait(&app, 0.8);
                save_as(&format!("History {tab:?}"));
            }
            window::pictures::show_history_settings();
            wait(&app, 0.5);
            save_as("History settings");
        }
        window::close();
        wait(&app, 0.3);
        assert!(window::handle().is_none(), "it is closed");

        let views = panels(&texts, &values.borrow());
        for (id, view) in views {
            let small = window::Small {
                id,
                panel: Rc::new(Still(view)),
                is_right_to_left: texts.language.right_to_left,
                press_keys: texts.translate("Press keys...").into_owned(),
                scale: 1.0,
                dark: Some(dark),
            };
            window::open_small(small).expect("the window opens");
            wait(&app, 0.5);
            save(window::handle_of_small(id), window::pictures::whole_small(id), &folder.join(format!("{id}.png")));
            window::close_small(id);
            wait(&app, 0.2);
            assert!(window::handle_of_small(id).is_none(), "{id} is closed");
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    program::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
