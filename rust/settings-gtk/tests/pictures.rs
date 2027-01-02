//! Opens every page, History and every small window with made-up content, and saves a picture of each. It needs a
//! screen, which can be one that nobody sees:
//!
//! `ODDSNAP_PICTURES=/tmp/pictures GSK_RENDERER=cairo xvfb-run -a cargo test -p oddsnap-settings-gtk --test pictures -- --ignored`
#![cfg(target_os = "linux")]

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use oddsnap_core::image::Image;
use oddsnap_gallery::{Action, Data, Indexer, Source, Tab};
use oddsnap_history::{Entry, Kind, Moment, Note, NoteKind};
use oddsnap_languages::Texts;
use oddsnap_pages::{pages, App, ButtonState, Choice, Fact, Here, More, Saving, Secrets, System, Usual, Values};
use oddsnap_panels::{how_it_works, Event, News, Note as Line, Panel, Reading, Setup, Smaller, View};
use oddsnap_settings_gtk as window;
use serde_json::json;
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// Not encryption. The real app uses the keyring.
struct Turned;

impl Secrets for Turned {
    fn protect(&self, plain: &[u8]) -> Option<Vec<u8>> {
        Some(plain.iter().map(|b| !b).collect())
    }
    fn unprotect(&self, kept: &[u8]) -> Option<Vec<u8>> {
        self.protect(kept)
    }
}

struct Pretend(Rc<Texts>);

impl App for Pretend {
    fn texts(&self) -> Rc<Texts> {
        self.0.clone()
    }
    fn here(&self) -> Here {
        Here { system: System::Linux, facts: vec![Fact::HasMicrophone, Fact::HasAudioOutput, Fact::NoFfmpeg] }
    }
    fn secrets(&self) -> &dyn Secrets {
        &Turned
    }
    fn save(&self, _: &mut Values) -> Saving {
        Saving::Done
    }
    fn wave(&self) -> Option<(Vec<(f64, f64)>, bool)> {
        Some(((0..24).map(|n| (f64::from(n % 9) * 2.0 + 2.0, f64::from(u8::from(n < 12)))).collect(), false))
    }
    fn more(&self, more: More) -> Vec<Choice> {
        let names: &[&str] = match more {
            More::Microphones => &["Headset", "Built-in & <microphone>"],
            More::AudioOutputs => &["Speakers"],
            More::Cameras => &[],
            More::ReadingLanguages => &["English", "Dutch"],
        };
        names.iter().map(|name| Choice { label: (*name).to_owned(), value: json!(name), is_name: true }).collect()
    }
    fn live(&self, name: &str) -> Option<String> {
        (name == "ffmpeg-install").then(|| "FFmpeg <7.1> & more".to_owned())
    }
    fn button(&self, action: &str) -> ButtonState {
        ButtonState { label: 0, enabled: action != "python", about: "BiRefNet".to_owned() }
    }
    fn act(&self, _: &str) {}
    fn open_web(&self, _: &str) {}
    fn tell(&self, _: &str, _: &str) {}
}

/// Many captures, of which only some can be seen.
struct Shelf {
    folder: PathBuf,
}

struct Files;

impl Source for Files {
    fn place(&self, _: &Entry) -> Option<PathBuf> {
        None
    }
    fn ffmpeg(&self, _: &[OsString], _: Duration) -> bool {
        false
    }
}

const NOTES: [(NoteKind, &str, &str); 5] = [
    (NoteKind::Text, "A short text <with> & signs", ""),
    (NoteKind::Text, "One line that goes on and on until nobody wants to read any more of it. ", ""),
    (NoteKind::Color, "3584E4", ""),
    (NoteKind::Code, "https://example.com/", "QR_CODE"),
    (NoteKind::Code, "5901234123457", "EAN_13"),
];

fn before(minutes: u64) -> Moment {
    Moment::local(SystemTime::now() - Duration::from_secs(minutes * 60))
}

impl window::Shelf for Shelf {
    fn load(&self, tab: Tab, answer: window::Answer<Option<Data>>) {
        let data = match tab.note_kind() {
            Some(kind) => {
                let of_kind = NOTES.iter().filter(|(other, ..)| *other == kind);
                let notes = of_kind.enumerate().map(|(n, (_, text, format))| {
                    let text = if n == 1 && kind == NoteKind::Text { text.repeat(20) } else { (*text).to_owned() };
                    Note::new(&text, format, before(n as u64 * 700))
                });
                Data::Notes(notes.collect())
            }
            None => {
                let entry = |n: u64| {
                    let path = self.folder.join(if n.is_multiple_of(2) { "wide.png" } else { "high.png" });
                    Arc::new(Entry {
                        file_name: format!("capture_{n}.png"),
                        path: path.to_string_lossy().into_owned(),
                        captured_at: before(n * 97),
                        width: 640,
                        height: 400,
                        size: 123_456,
                        kind: if tab == Tab::Stickers { Kind::Sticker } else { Kind::Image },
                        upload_url: n.is_multiple_of(3).then(|| "https://example.com/a".to_owned()),
                        upload_provider: n.is_multiple_of(3).then(|| if n.is_multiple_of(2) { "Catbox" } else { "Somewhere" }.to_owned()),
                        upload_error: None,
                    })
                };
                Data::Files { entries: (0..4000).map(entry).collect(), elsewhere: false }
            }
        };
        std::thread::spawn(move || answer(Some(data)));
    }
    fn look_at_files(&self, _: bool) {}
    fn look_again_after(&self, _: usize) -> Duration {
        Duration::from_secs(60)
    }
    fn indexer(&self) -> Option<Arc<Indexer>> {
        None
    }
    fn pictures(&self) -> Arc<dyn Source> {
        Arc::new(Files)
    }
    fn is_uploading(&self, _: &Entry) -> bool {
        false
    }
    fn act(&self, _: Action, _: &Arc<Entry>) {}
    fn copy_note(&self, _: NoteKind, _: &str) {}
    fn open_link(&self, _: &str) {}
    fn drag(&self, _: &Arc<Entry>) {}
    fn delete(&self, _: window::Delete) {}
}

struct Still(View);

impl Panel for Still {
    fn view(&self) -> View {
        self.0.clone()
    }
    fn event(&self, _: &str, _: Event) {}
    fn picture(&self, width: i32, _: f64) -> Option<Image> {
        let height = width * 9 / 16;
        Some(Image { pixels: vec![0xFF35_84E4; (width * height) as usize], width, height })
    }
}

fn wait(milliseconds: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(milliseconds) {
        // Something that moves can keep it busy forever.
        while start.elapsed() < Duration::from_millis(milliseconds) && glib::MainContext::default().iteration(false) {}
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The window that is open, as a file.
fn save(to: &Path, name: &str) {
    wait(700);
    let window = gtk4::Window::list_toplevels().into_iter().find(|window| window.is_visible()).expect("a window is open");
    let (width, height) = (window.width(), window.height());
    assert!(width > 100 && height > 60, "{name}: {width} x {height}");
    let to_nodes = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(&window)).snapshot(&to_nodes, width.into(), height.into());
    let node = to_nodes.to_node().unwrap_or_else(|| panic!("{name}: nothing is drawn"));
    let renderer = window.native().and_then(|native| native.renderer()).expect("a window that is shown has a renderer");
    renderer.render_texture(&node, None).save_to_png(to.join(format!("{name}.png"))).expect("the picture is saved");
}

/// Two files for the cards.
fn draw_captures(folder: &Path) {
    for (name, width, height) in [("wide.png", 640, 300), ("high.png", 200, 500)] {
        let pixels = (0..width * height).map(|n| 0xFF00_0000 | ((n % width * 255 / width) << 16) as u32 | (n / width * 255 / height) as u32);
        let image = Image { pixels: pixels.collect(), width, height };
        std::fs::write(folder.join(name), image.png().expect("it has pixels")).expect("the folder can be written");
    }
}

#[test]
#[ignore = "needs a screen"]
fn everything_can_be_drawn() {
    let to = std::env::var_os("ODDSNAP_PICTURES").map_or_else(|| std::env::temp_dir().join("oddsnap-pictures"), PathBuf::from);
    std::fs::create_dir_all(&to).expect("the folder for the pictures can be made");
    let folder = std::env::temp_dir().join(format!("oddsnap-captures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder for the captures can be made");
    draw_captures(&folder);
    // What GTK complains about is a mistake here.
    glib::log_set_always_fatal(glib::LogLevels::LEVEL_CRITICAL | glib::LogLevels::LEVEL_ERROR);
    window::set_history(Rc::new(Shelf { folder: folder.clone() }));

    for (language, dark) in [("en", false), ("de", true), ("ar", false)] {
        let texts = Rc::new(Texts::new(language, "en"));
        let values = Rc::new(RefCell::new(Values::new(Usual { folder: folder.clone(), portable: false })));
        for page in pages() {
            let app = Rc::new(Pretend(texts.clone()));
            let start = window::Start { app, values: values.clone(), page: Some(page.title), version: "v0.0.1".into(), dark: Some(dark) };
            window::open(start).expect("the window opens");
            assert!(window::handle().is_some());
            save(&to, &format!("{language}-{}", page.title.to_lowercase()));
        }
        window::close();
        wait(200);
        assert!(window::handle().is_none());

        for (name, view) in small_windows(&texts, &values.borrow()) {
            let small = window::Small {
                id: "small",
                panel: Rc::new(Still(view)),
                is_right_to_left: texts.language.right_to_left,
                press_keys: "Press keys...".into(),
                scale: 1.0,
                dark: Some(dark),
            };
            window::open_small(small).expect("the small window opens");
            save(&to, &format!("{language}-{name}"));
            window::close_small("small");
            wait(100);
        }
    }
    std::fs::remove_dir_all(&folder).expect("the captures can be removed");
    assert!(gdk::Display::default().is_some());
}

fn small_windows(texts: &Texts, values: &Values) -> Vec<(String, View)> {
    let notes = [("{x} & y", "New", false), ("Fixes", "", true), ("<z>", "", false)];
    let notes = notes.map(|(text, label, is_heading)| Line { text: text.into(), label: label.into(), is_heading });
    let mut all = vec![
        ("reading".to_owned(), Reading::new("{a} <b>\n\"c\"".into(), values, "en").view(texts, 0.0)),
        ("news".to_owned(), News(notes.to_vec()).view(texts)),
        ("how".to_owned(), how_it_works(texts, 3.0)),
        ("smaller".to_owned(), Smaller::new(70_000_000, true, '.').view(texts)),
    ];
    let mut setup = Setup::default();
    for page in 0..4 {
        all.push((format!("setup-{page}"), setup.view(values, texts, 0.0, false)));
        setup.event("next", Event::Pressed, 0.0);
    }
    all
}
