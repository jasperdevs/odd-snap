//! Tries the window without the app: made-up facts and devices, and a settings file of its own.
//!
//! `try <settings.json> [--page Capture] [--language de] [--light | --dark] [--seconds 5] [--visible] [--times 5]`
//!
//! `--times` opens and closes it so often, and says how long it took and how much memory it has.
//!
//! Without `--visible` it is on a desktop that nobody sees, unless `check` started it on one.

#[cfg(windows)]
mod program {
    use oddsnap_languages::Texts;
    use oddsnap_pages::{App, ButtonState, Choice, Fact, Here, More, Saving, Secrets, System, Usual, Values};
    use oddsnap_settings_window as window;
    use serde_json::json;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::rc::Rc;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::GENERIC_ALL;
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
    use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Not encryption. The real app uses that of Windows.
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
        path: PathBuf,
        texts: RefCell<Rc<Texts>>,
        installs: RefCell<usize>,
    }

    impl App for Pretend {
        fn texts(&self) -> Rc<Texts> {
            self.texts.borrow().clone()
        }
        fn here(&self) -> Here {
            Here { system: System::Windows, facts: vec![Fact::HasMicrophone, Fact::HasAudioOutput, Fact::NoFfmpeg] }
        }
        fn secrets(&self) -> &dyn Secrets {
            &Turned
        }
        fn save(&self, values: &mut Values) -> Saving {
            let language = values.text("InterfaceLanguage");
            if language != self.texts.borrow().language.code && language != "auto" {
                self.texts.replace(Rc::new(Texts::new(language, "en")));
            }
            match values.save(&self.path) {
                Ok(()) => Saving::Done,
                Err(error) => {
                    println!("save {error}");
                    Saving::Failed
                }
            }
        }
        fn more(&self, more: More) -> Vec<Choice> {
            let names: &[&str] = match more {
                More::Microphones => &["Headset", "Built-in microphone"],
                More::AudioOutputs => &["Speakers"],
                More::Cameras => &[],
                More::ReadingLanguages => &["English", "Dutch"],
            };
            names.iter().map(|name| Choice { label: (*name).to_owned(), value: json!(name), is_name: true }).collect()
        }
        fn live(&self, name: &str) -> Option<String> {
            (name == "ffmpeg").then(|| "7.1".to_owned())
        }
        fn button(&self, action: &str) -> ButtonState {
            let label = if action == "install-local-translation" { *self.installs.borrow() } else { 0 };
            ButtonState { label, enabled: action != "python", about: "BiRefNet".to_owned() }
        }
        fn act(&self, action: &str) {
            if action == "install-local-translation" {
                self.installs.replace_with(|label| (*label + 2) % 4);
            }
            println!("act {action}");
        }
        fn open_web(&self, address: &str) {
            println!("web {address}");
        }
        fn tell(&self, title: &str, text: &str) {
            println!("tell {title}: {text}");
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// What Task Manager shows, with everything that is shared, and all of its own, also what is not in use. In MB.
    fn memory() -> (usize, usize, usize) {
        // SAFETY: the size is that of the structure.
        unsafe {
            let mut memory: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(), size);
            (memory.PrivateWorkingSetSize >> 20, memory.WorkingSetSize >> 20, memory.PrivateUsage >> 20)
        }
    }

    /// For so many milliseconds, or until the window closes that is open now.
    fn read_messages(milliseconds: u128) {
        let (start, is_open) = (Instant::now(), window::handle().is_some());
        // SAFETY: an ordinary loop for messages.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while start.elapsed().as_millis() < milliseconds {
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if message.message == WM_QUIT {
                        return;
                    }
                    if !window::takes(&message) {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
                if is_open && window::handle().is_none() {
                    return;
                }
                MsgWaitForMultipleObjects(0, null(), 0, 10, QS_ALLINPUT);
            }
        }
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let has = |name: &str| args.iter().any(|a| a == name);
        let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        let path = PathBuf::from(args.first().expect("a settings file of its own"));
        if !has("--visible") && !has("--here") {
            // SAFETY: this thread has no windows yet. The desktop goes away with the program.
            unsafe {
                let name = wide(&format!("OddSnapSettings{}", std::process::id()));
                let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
                assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0, "no hidden desktop");
            }
        }
        let usual = Usual { folder: path.with_file_name("Captures"), portable: false };
        let values = Values::open(&path, usual);
        let language = after("--language").unwrap_or_else(|| "en".to_owned());
        let texts = RefCell::new(Rc::new(Texts::new(&language, "en")));
        let app = Rc::new(Pretend { path, texts, installs: RefCell::new(0) });
        let values = Rc::new(RefCell::new(values));
        let page = after("--page").map(|page| &*page.leak());
        let dark = has("--dark").then_some(true).or(has("--light").then_some(false));
        let start = || window::Start { app: app.clone(), values: values.clone(), page, version: "v0.0.1".to_owned(), dark };

        let seconds: u128 = after("--seconds").map_or(5, |n| n.parse().unwrap());
        let rounds = after("--times").map_or(1, |n| n.parse().unwrap());
        println!("memory before {:?} MB", memory());
        for _ in 0..rounds {
            let time = Instant::now();
            window::open(start()).expect("the window opens");
            println!("open {:.0} ms", time.elapsed().as_secs_f64() * 1000.0);
            read_messages(if rounds == 1 { seconds * 1000 } else { 2000 });
            println!("memory open {:?} MB", memory());
            window::close();
            read_messages(1000);
            println!("memory closed {:?} MB", memory());
        }
        window::try_leaving(&after("--leave").unwrap_or_default());
    }
}

#[cfg(windows)]
fn main() {
    program::main();
}

#[cfg(not(windows))]
fn main() {}
