//! Starts `try` on a desktop that nobody sees, and uses its window from this other program like a screen reader does.
//! It can be heard: the keys it sends can make Windows beep, also on that desktop. So ask whoever is at the PC first.
//!
//! `check <folder>` goes through everything, with pictures in the folder.
//! `check <folder> pages [what try takes]` takes a picture of every page, and of what opens on them, and writes down what the
//! keyboard can go to. It sends no keys, so nobody hears it. Two folders, from before and after a change, should be the same.
//! `check <folder> picture <name> [what try takes]` only takes one picture.

#[cfg(windows)]
mod program {
    use oddsnap_core::image::Image;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};
    use windows::core::{Interface, BSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::*;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, EnumDesktopWindows, SetThreadDesktop, HDESK};
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F9, VK_RETURN, VK_TAB};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    type Found = windows::core::Result<IUIAutomationElement>;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// `try`, on the hidden desktop.
    struct Program {
        process: HANDLE,
        window: HWND,
        desktop: HDESK,
        automation: IUIAutomation,
        settings: PathBuf,
    }

    impl Drop for Program {
        fn drop(&mut self) {
            // SAFETY: only ends what this program started.
            unsafe {
                PostMessageW(self.window, WM_CLOSE, 0, 0);
                if WaitForSingleObject(self.process, 5000) != WAIT_OBJECT_0 {
                    TerminateProcess(self.process, 1);
                }
                CloseHandle(self.process);
            }
        }
    }

    unsafe extern "system" fn is_ours(window: HWND, found: LPARAM) -> i32 {
        let mut class = [0u16; 32];
        // SAFETY: `found` is the variable of `start`, which waits for this.
        unsafe {
            let length = GetClassNameW(window, class.as_mut_ptr(), 32) as usize;
            if String::from_utf16_lossy(&class[..length]) == "OddSnapSettings" && IsWindowVisible(window) != 0 {
                *(found as *mut HWND) = window;
            }
        }
        1
    }

    unsafe extern "system" fn add_window(window: HWND, all: LPARAM) -> i32 {
        // SAFETY: `all` is the list of `picture`, which waits for this.
        unsafe { (*(all as *mut Vec<HWND>)).push(window) };
        1
    }

    /// SAFETY: the window is open.
    unsafe fn print(window: HWND, width: i32, height: i32) -> Image {
        // SAFETY: the picture has this size, and everything is given back.
        unsafe {
            let screen = GetDC(null_mut());
            let canvas = CreateCompatibleDC(screen);
            let mut look: BITMAPINFO = std::mem::zeroed();
            look.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..std::mem::zeroed()
            };
            let mut points = null_mut();
            let picture = CreateDIBSection(screen, &look, DIB_RGB_COLORS, &mut points, null_mut(), 0);
            let old = SelectObject(canvas, picture);
            PrintWindow(window, canvas, PW_RENDERFULLCONTENT);
            let pixels = std::slice::from_raw_parts(points.cast::<u32>(), (width * height) as usize).to_vec();
            SelectObject(canvas, old);
            DeleteObject(picture);
            DeleteDC(canvas);
            ReleaseDC(null_mut(), screen);
            Image { width, height, pixels }
        }
    }

    impl Program {
        fn start(desktop: (HDESK, &str), settings: &Path, more: &str) -> Self {
            let program = std::env::current_exe().unwrap().with_file_name("try.exe");
            let mut command = wide(&format!("\"{}\" \"{}\" --here --seconds 100 {more}", program.display(), settings.display()));
            let mut name = wide(desktop.1);
            let mut window: HWND = null_mut();
            // SAFETY: the texts live until the call is done, and the structures have their sizes.
            let process = unsafe {
                let mut start: STARTUPINFOW = std::mem::zeroed();
                start.cb = size_of::<STARTUPINFOW>() as u32;
                start.lpDesktop = name.as_mut_ptr();
                let mut made: PROCESS_INFORMATION = std::mem::zeroed();
                let done = CreateProcessW(null(), command.as_mut_ptr(), null(), null(), 0, 0, null(), null(), &start, &mut made);
                assert!(done != 0, "try.exe is not there: build all examples");
                CloseHandle(made.hThread);
                made.hProcess
            };
            let time = Instant::now();
            while window.is_null() && time.elapsed() < Duration::from_secs(40) {
                std::thread::sleep(Duration::from_millis(20));
                // SAFETY: `window` lives until the call is done.
                unsafe { EnumDesktopWindows(desktop.0, Some(is_ours), (&raw mut window) as LPARAM) };
            }
            assert!(!window.is_null(), "the window did not open");
            std::thread::sleep(Duration::from_millis(900));
            // SAFETY: an ordinary call.
            let automation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.unwrap();
            Self { process, window, desktop: desktop.0, automation, settings: settings.to_owned() }
        }

        /// The window, and the menus and lists that are open on top of it: those are windows of their own.
        fn picture(&self, path: &Path) {
            let mut windows: Vec<HWND> = Vec::new();
            // SAFETY: the pictures have the size of their window, and everything is given back.
            unsafe {
                EnumDesktopWindows(self.desktop, Some(add_window), (&raw mut windows) as LPARAM);
                windows.retain(|window| *window != self.window && self.is_popup(*window));
                windows.push(self.window);
                let mut whole = RECT::default();
                GetWindowRect(self.window, &mut whole);
                let mut all = Image { width: whole.right - whole.left, height: whole.bottom - whole.top, pixels: Vec::new() };
                all.pixels = vec![0xFF00_0000; (all.width * all.height) as usize];
                for window in windows.into_iter().rev() {
                    let mut area = RECT::default();
                    GetWindowRect(window, &mut area);
                    let part = print(window, area.right - area.left, area.bottom - area.top);
                    for (n, point) in part.pixels.iter().enumerate() {
                        let x = n as i32 % part.width + area.left - whole.left;
                        let y = n as i32 / part.width + area.top - whole.top;
                        if (0..all.width).contains(&x) && (0..all.height).contains(&y) && (window == self.window || point & 0xFF_FFFF != 0) {
                            all.pixels[(y * all.width + x) as usize] = point | 0xFF00_0000;
                        }
                    }
                }
                std::fs::write(path, all.png().unwrap()).unwrap();
            }
        }

        fn is_popup(&self, window: HWND) -> bool {
            let mut process = 0;
            let mut area = RECT::default();
            // SAFETY: ordinary calls about a window of `try`.
            unsafe {
                GetWindowThreadProcessId(window, &mut process);
                GetWindowRect(window, &mut area);
                process == GetProcessId(self.process) && IsWindowVisible(window) != 0 && area.right > area.left
            }
        }

        fn root(&self) -> IUIAutomationElement {
            // SAFETY: the window is open.
            unsafe { self.automation.ElementFromHandle(windows::Win32::Foundation::HWND(self.window)) }.unwrap()
        }

        fn find(&self, name: &str) -> Found {
            // SAFETY: ordinary calls.
            unsafe {
                let named = self.automation.CreatePropertyCondition(UIA_NamePropertyId, &BSTR::from(name).into())?;
                let useful = self.automation.CreatePropertyCondition(UIA_IsKeyboardFocusablePropertyId, &true.into())?;
                let both = self.automation.CreateAndCondition(&named, &useful)?;
                self.root().FindFirst(TreeScope_Descendants, &both)
            }
        }

        fn pattern<T: Interface>(&self, name: &str, pattern: UIA_PATTERN_ID) -> T {
            // SAFETY: an ordinary call.
            let found = unsafe { self.find(name).and_then(|element| element.GetCurrentPatternAs(pattern)) };
            found.unwrap_or_else(|error| panic!("{name}: {error}"))
        }


        fn toggle(&self, name: &str) -> bool {
            let switch: IUIAutomationTogglePattern = self.pattern(name, UIA_TogglePatternId);
            // SAFETY: ordinary calls.
            unsafe { switch.Toggle() }.unwrap();
            wait();
            unsafe { switch.CurrentToggleState() }.unwrap() == ToggleState_On
        }

        fn page(&self, name: &str) {
            // SAFETY: ordinary calls.
            unsafe { self.pattern::<IUIAutomationSelectionItemPattern>(name, UIA_SelectionItemPatternId).Select() }.unwrap();
            wait();
        }

        fn choose(&self, list: &str, choice: &str) {
            // SAFETY: ordinary calls.
            unsafe {
                self.pattern::<IUIAutomationExpandCollapsePattern>(list, UIA_ExpandCollapsePatternId).Expand().unwrap();
                wait();
                self.pattern::<IUIAutomationSelectionItemPattern>(choice, UIA_SelectionItemPatternId).Select().unwrap();
                wait();
                let list: IUIAutomationExpandCollapsePattern = self.pattern(list, UIA_ExpandCollapsePatternId);
                let _ = list.Collapse();
            }
            wait();
        }

        fn write(&self, field: &str, text: &str) {
            // SAFETY: ordinary calls.
            unsafe {
                self.find(field).unwrap().SetFocus().unwrap();
                self.pattern::<IUIAutomationValuePattern>(field, UIA_ValuePatternId).SetValue(&BSTR::from(text)).unwrap();
            }
            wait();
        }

        fn has(&self, name: &str) -> bool {
            self.find(name).is_ok_and(|e| unsafe { e.CurrentIsOffscreen() }.is_ok())
        }

        /// The name of what has the keyboard. The system has no focus on a desktop that nobody sees, but the window does.
        fn focused(&self) -> String {
            // SAFETY: ordinary calls.
            unsafe {
                let has = self.automation.CreatePropertyCondition(UIA_HasKeyboardFocusPropertyId, &true.into()).unwrap();
                let all = self.root().FindAll(TreeScope_Descendants, &has).unwrap();
                let last = all.Length().unwrap() - 1;
                let Ok(element) = all.GetElement(last) else { return "nothing".to_owned() };
                let name = element.CurrentName().unwrap_or_default().to_string();
                if name.is_empty() { format!("a {} without a name", element.CurrentClassName().unwrap_or_default()) } else { name }
            }
        }

        /// Sends a message to what has the keyboard.
        fn send(&self, message: u32, key: usize) {
            // SAFETY: the structure has its size.
            unsafe {
                let mut threads: GUITHREADINFO = std::mem::zeroed();
                threads.cbSize = size_of::<GUITHREADINFO>() as u32;
                GetGUIThreadInfo(GetWindowThreadProcessId(self.window, null_mut()), &mut threads);
                PostMessageW(if threads.hwndFocus.is_null() { self.window } else { threads.hwndFocus }, message, key, 1);
            }
        }

        fn key(&self, key: u16) {
            self.send(WM_KEYDOWN, key.into());
            self.send(WM_KEYUP, key.into());
            wait();
        }

        fn type_text(&self, text: &str) {
            text.encode_utf16().for_each(|c| self.send(WM_CHAR, c.into()));
            wait();
        }

        fn invoke(&self, name: &str) {
            // SAFETY: an ordinary call.
            unsafe { self.pattern::<IUIAutomationInvokePattern>(name, UIA_InvokePatternId).Invoke() }.unwrap();
            wait();
        }

        fn count_help(&self, part: &str) -> usize {
            self.list().iter().filter(|line| line.contains(part)).count()
        }

        /// Everything in the window with this in its name.
        fn count(&self, part: &str) -> usize {
            // SAFETY: ordinary calls.
            unsafe {
                let all = self.root().FindAll(TreeScope_Descendants, &self.automation.ControlViewCondition().unwrap()).unwrap();
                let name = |n| all.GetElement(n).and_then(|e| e.CurrentName()).unwrap_or_default().to_string();
                (0..all.Length().unwrap()).filter(|n| name(*n).contains(part)).count()
            }
        }

        fn saved(&self, key: &str) -> Value {
            let text = std::fs::read_to_string(&self.settings).unwrap_or_default();
            let all: Value = serde_json::from_str(&text).unwrap_or_default();
            key.split('.').fold(all, |value, key| value[key].clone())
        }

        /// The names, kinds and values of all that the keyboard can go to.
        fn list(&self) -> Vec<String> {
            // SAFETY: ordinary calls.
            unsafe {
                let useful = self.automation.CreatePropertyCondition(UIA_IsKeyboardFocusablePropertyId, &true.into()).unwrap();
                let all = self.root().FindAll(TreeScope_Descendants, &useful).unwrap();
                let text = |e: &IUIAutomationElement| {
                    let value = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|v| v.CurrentValue());
                    let value = value.unwrap_or_default();
                    let on = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId);
                    let state = on.and_then(|p| p.CurrentToggleState()).map_or("", |s| if s == ToggleState_On { "on" } else { "off" });
                    let help = e.CurrentHelpText().unwrap_or_default();
                    format!(
                        "{} | {} | {value} | {state} | {help}",
                        e.CurrentLocalizedControlType().unwrap_or_default(),
                        e.CurrentName().unwrap_or_default()
                    )
                };
                (0..all.Length().unwrap()).map(|n| text(&all.GetElement(n).unwrap())).collect()
            }
        }
    }

    fn wait() {
        std::thread::sleep(Duration::from_millis(350));
    }

    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let folder = PathBuf::from(args.first().expect("a folder for the pictures"));
        std::fs::create_dir_all(&folder).unwrap();
        let name = format!("OddSnapSettingsCheck{}", std::process::id());
        // SAFETY: this thread has no windows yet. The desktop goes away with the program.
        let desktop = unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let desktop = CreateDesktopW(wide(&name).as_ptr(), null(), null(), 0, GENERIC_ALL, null());
            assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0, "no hidden desktop, so nothing was checked");
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            desktop
        };
        let desktop = (desktop, name.as_str());
        let settings = folder.join("settings.json");
        if args.get(1).is_some_and(|a| a == "picture") {
            let program = Program::start(desktop, &settings, &args[3..].join(" "));
            program.picture(&folder.join(format!("{}.png", args[2])));
            for line in program.list() {
                println!("{line}");
            }
            return ExitCode::SUCCESS;
        }
        let _ = std::fs::remove_file(&settings);
        if args.get(1).is_some_and(|a| a == "pages") {
            let start = || Program::start(desktop, &settings, &args[2..].join(" "));
            every_page(&start(), &folder);
            what_opens(&start(), &folder);
            return ExitCode::SUCCESS;
        }
        let wrong = everything(&Program::start(desktop, &settings, "--dark"), &folder);
        println!("{wrong} wrong");
        ExitCode::from(u8::from(wrong > 0))
    }

    fn keep(window: &Program, folder: &Path, name: &str) {
        wait();
        window.picture(&folder.join(format!("{name}.png")));
        std::fs::write(folder.join(format!("{name}.txt")), window.list().join("\n")).unwrap();
    }

    fn every_page(window: &Program, folder: &Path) {
        let keep = |name: &str| keep(window, folder, name);
        let titles: Vec<_> = oddsnap_pages::pages().iter().map(|page| page.title).collect();
        for title in &titles {
            window.page(title);
            keep(title);
        }
        for title in titles.iter().rev().skip(1).step_by(3) {
            window.page(title);
            keep(&format!("{title} again"));
        }
    }

    fn what_opens(window: &Program, folder: &Path) {
        let keep = |name: &str| keep(window, folder, name);
        window.page("Uploads");
        for service in ["SFTP", "Imgur", "None"] {
            window.choose("Upload service", service);
            keep(&format!("Uploads {service}"));
        }
        window.toggle("Capture straight into an AI tool with a shortcut");
        keep("Uploads open");
        window.page("Tools");
        window.invoke("More options: Arrow");
        keep("Tools menu");
    }

    fn everything(window: &Program, folder: &Path) -> usize {
        let mut wrong = 0;
        let mut check = |what: &str, good: bool| {
            println!("{} {what}", if good { "good " } else { "WRONG" });
            wrong += usize::from(!good);
        };
        check("a switch turns on", window.toggle("Disable animations"));
        check("and is saved", window.saved("DisableAnimations") == true);
        window.choose("Tray icon left click action", "History");
        check("a choice is saved", window.saved("TrayLeftClickAction") == 1);
        // SAFETY: an ordinary call.
        unsafe { window.pattern::<IUIAutomationRangeValuePattern>("Sound volume", UIA_RangeValuePatternId).SetValue(35.0) }.unwrap();
        wait();
        check("a slider is saved", window.saved("SoundVolume") == 35);

        window.page("Capture");
        check("the background has no look yet", !window.has("Choose look"));
        window.toggle("Add a background to screenshots");
        check("a row comes with what it depends on", window.has("Choose look"));
        window.toggle("Hide private info");
        window.write("Words to hide", "Jane Doe");
        window.page("Uploads");
        check("text is saved when the page goes away", window.saved("PrivateInfoKeywords").as_str().is_some_and(|t| t.starts_with("dpapi:")));
        window.choose("Upload service", "SFTP");
        check("the fields of a service come with it", window.has("SFTP port"));
        window.write("SFTP port", "2222");
        window.page("Tools");
        check("a number is saved", window.saved("ImageUploadSettings.SftpPort") == 2222);
        window.picture(&folder.join("tools.png"));
        println!("{} things for the keyboard on Tools", window.list().len());

        // SAFETY: an ordinary call.
        unsafe { window.find("Search settings").unwrap().SetFocus() }.unwrap();
        window.type_text("webcam");
        let start = Instant::now();
        while window.count("Recording \u{203a}") == 0 && start.elapsed() < Duration::from_secs(5) {
            wait();
        }
        check("search shows what it found", window.count("Recording \u{203a}") > 0);
        window.picture(&folder.join("search.png"));
        window.key(VK_RETURN);
        println!("      now on: {}", window.focused());
        check("and goes there", window.focused() == "Show camera in recordings");
        window.picture(&folder.join("found.png"));

        let mut seen = Vec::new();
        loop {
            seen.push(window.focused());
            window.key(VK_TAB);
            if seen.len() == 24 {
                window.picture(&folder.join("tab.png"));
                break;
            }
        }
        println!("      Tab: {}", seen.join(" > "));

        window.page("Tools");
        window.invoke("Keyboard shortcuts: Freeform select");
        check("a shortcut waits for keys", window.count_help("Press keys") > 0);
        window.key(VK_ESCAPE);
        check("Escape stops that", window.count_help("Press keys") == 0);
        window.invoke("Keyboard shortcuts: Freeform select");
        window.key(VK_F9);
        println!("      F9: {} {}", window.saved("ToolHotkeys.free"), window.focused());
        window.picture(&folder.join("question.png"));
        window.key(VK_RETURN);
        check("F9 is saved after the question", window.saved("ToolHotkeys.free") == json!([0, 120]));

        window.invoke("More options: Arrow");
        window.picture(&folder.join("more.png"));
        window.invoke("Move up");
        println!("      moved, now on: {}", window.focused());
        window.toggle("Enable tool: Arrow");
        check("no wrong value was saved", window.saved("TrayLeftClickAction") == json!(1));
        wrong
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    program::main()
}

#[cfg(not(windows))]
fn main() {}
