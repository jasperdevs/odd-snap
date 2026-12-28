//! Tells an overlay about clicks and keys.

use crate::overlay::{InputOverlay, Keys, ALT, CONTROL, SHIFT, WINDOWS};
use oddsnap_core::geometry::Point;
use std::cell::RefCell;
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// Windows gives its calls no place for data of our own.
    static OVERLAY: RefCell<Option<Arc<InputOverlay>>> = const { RefCell::new(None) };
}

/// Watches until it is dropped. Windows waits for this on every click and key, so it has a thread that does nothing else.
pub struct Watcher {
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Watcher {
    pub fn start(overlay: Arc<InputOverlay>) -> crate::Result<Self> {
        let (ready, is_ready) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new().name("RecordingInput".into()).spawn(move || watch(overlay, &ready))?;
        let id = is_ready.recv().unwrap_or_else(|_| Err(crate::Error::new("Could not watch input.")))?;
        Ok(Self { thread: Some(thread), id })
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: only asks that thread to end.
        let asked = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take().filter(|_| asked.is_ok()) {
            let _ = thread.join();
        }
    }
}

fn watch(overlay: Arc<InputOverlay>, ready: &mpsc::SyncSender<crate::Result<u32>>) {
    let _pixels = super::RealPixels::new();
    let (clicks, keys) = (overlay.clicks, overlay.keys.is_some());
    OVERLAY.set(Some(overlay));
    // SAFETY: the hooks are removed before this thread ends, and their functions are always there.
    unsafe {
        let module = GetModuleHandleW(None).ok().map(|module| HINSTANCE(module.0));
        let mouse = clicks.then(|| SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0));
        let keyboard = keys.then(|| SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0));
        let mut message = MSG::default();
        // Makes the queue, so asking this thread to end can't come too early.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let hooks: Vec<_> = [mouse, keyboard].into_iter().flatten().collect();
        let failed = hooks.iter().find_map(|hook| hook.as_ref().err()).cloned();
        let failed = failed.map(crate::Error::from);
        let works = failed.is_none();
        let _ = ready.send(failed.map_or(Ok(GetCurrentThreadId()), Err));
        if works {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        }
        for hook in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
    OVERLAY.set(None);
}

fn tell(what: impl FnOnce(&InputOverlay)) {
    OVERLAY.with_borrow(|overlay| overlay.as_deref().map(what));
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        match message.0 as u32 {
            down @ (WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) => {
                let POINT { x, y } = (*(data.0 as *const MSLLHOOKSTRUCT)).pt;
                let mut process = 0;
                GetWindowThreadProcessId(WindowFromPoint(POINT { x, y }), Some(&mut process));
                // The buttons of the recording itself are not part of what is being shown.
                if process != GetCurrentProcessId() {
                    tell(|overlay| overlay.click(Point { x, y }, down == WM_LBUTTONDOWN));
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => tell(InputOverlay::release),
            _ => {}
        }
    }
    CallNextHookEx(None, code, message, data)
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let key = &*(data.0 as *const KBDLLHOOKSTRUCT);
        let down = |key: i32| GetAsyncKeyState(key) < 0;
        let modifiers = [(CONTROL, down(0x11)), (ALT, down(0x12)), (SHIFT, down(0x10)), (WINDOWS, down(0x5B) || down(0x5C))];
        let modifiers = modifiers.into_iter().filter(|(_, down)| *down).map(|(bit, _)| bit).sum();
        tell(|overlay| {
            // What is typed is not even looked up when it is not shown.
            let typed = if overlay.keys == Some(Keys::All) { typed(key.vkCode, key.scanCode, modifiers) } else { None };
            overlay.press(modifiers, key.vkCode, typed.as_deref());
        });
    }
    CallNextHookEx(None, code, message, data)
}

/// The text a key types on the current keyboard.
fn typed(key: u32, scan: u32, modifiers: u32) -> Option<String> {
    /// Accents that wait for a letter go on waiting for it.
    const CHANGE_NOTHING: u32 = 1 << 2;
    let mut state = [0; 256];
    for (bit, key) in [(SHIFT, 0x10), (CONTROL, 0x11), (ALT, 0x12)] {
        state[key] = if modifiers & bit != 0 { 0x80 } else { 0 };
    }
    let mut text = [0; 8];
    // SAFETY: plain calls with places of the right size.
    let length = unsafe {
        state[0x14] = (GetKeyState(0x14) & 1) as u8;
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        ToUnicodeEx(key, scan, &state, &mut text, CHANGE_NOTHING, Some(GetKeyboardLayout(thread)))
    };
    let text = String::from_utf16_lossy(text.get(..usize::try_from(length).ok()?)?);
    text.chars().next().filter(|first| !first.is_control())?;
    Some(text)
}
