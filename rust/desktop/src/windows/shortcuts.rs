//! Shortcuts that work everywhere. Those with the Windows key that Windows keeps for itself, such as Win+Shift+S, are
//! heard before Windows hears them, but only while there is such a shortcut or someone chooses one. The thread for it does nothing else, so
//! typing never waits for the app.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// No keyboard has these. Windows gives the app a shortcut with one of them in place of its own, and that works like
/// every other: the capture may come to the front, and letting go of the Windows key does not open Start.
const STAND_INS: std::ops::RangeInclusive<u32> = 0x97..=0x9F;
/// Means nothing to anyone, but after it the Windows key does not open Start.
const NOTHING: u32 = 0xE8;
const STOP: u32 = WM_APP;

type Keys = (u32, u32);

/// Shortcuts and what stands in for their keys.
static TAKEN: Mutex<Vec<(Keys, u32)>> = Mutex::new(Vec::new());
/// Keys that were taken and are still down.
static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static LISTENS: AtomicBool = AtomicBool::new(false);
/// The window that gets `HEARD`.
static HEARS: AtomicIsize = AtomicIsize::new(0);
/// The thread, while there is one.
static THREAD: Mutex<Option<u32>> = Mutex::new(None);

/// Someone chooses a shortcut and pressed one with the Windows key. It brings the modifiers and the key.
pub const HEARD: u32 = WM_APP + 18;

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Every shortcut with the Windows key comes as `Event::Keys` from now on, until this gets false.
pub fn listen(starts: bool) {
    HEARS.store(super::events::window() as isize, Ordering::Relaxed);
    LISTENS.store(starts, Ordering::Relaxed);
    update();
}

/// Those of this program, with the keys that were asked for.
static OWN: Mutex<Vec<(i32, Keys)>> = Mutex::new(Vec::new());

pub fn can_take_for_now() -> bool {
    true
}

pub fn release(most: i32) {
    release_all(|id| id <= most);
}

pub fn release_one(id: i32) {
    release_all(|other| other == id);
}

fn release_all(which: impl Fn(i32) -> bool) {
    let mut own = lock(&OWN);
    for (id, keys) in own.extract_if(.., |(id, _)| which(*id)) {
        lock(&TAKEN).retain(|(taken, _)| *taken != keys);
        // SAFETY: the window belongs to this thread. That there is none is fine.
        unsafe { UnregisterHotKey(super::events::window(), id) };
    }
}

/// Windows shows no list of them, so it wants no name.
pub fn take(id: i32, _word: &'static str, modifiers: u32, key: u32, _name: &str) -> bool {
    let (window, keys) = (super::events::window(), (modifiers, key));
    // SAFETY: the window belongs to this thread.
    let is_free = unsafe { RegisterHotKey(window, id, modifiers | MOD_NOREPEAT, key) } != 0;
    // What this program has for something else already is not to be taken from it.
    let is_mine = lock(&OWN).iter().any(|(_, own)| *own == keys);
    let has_it = is_free || !is_mine && take_from_windows(window, id, modifiers, key);
    if has_it {
        lock(&OWN).push((id, keys));
    }
    has_it
}

/// For a shortcut that Windows does not give away. False when that does not work either.
fn take_from_windows(window: HWND, id: i32, modifiers: u32, key: u32) -> bool {
    if modifiers & MOD_WIN == 0 {
        return false;
    }
    // SAFETY: the window belongs to this thread.
    let stand_in = STAND_INS.into_iter().find(|stand_in| unsafe { RegisterHotKey(window, id, modifiers | MOD_NOREPEAT, *stand_in) } != 0);
    if let Some(stand_in) = stand_in {
        lock(&TAKEN).push(((modifiers, key), stand_in));
    }
    stand_in.is_some()
}

fn is_needed() -> bool {
    LISTENS.load(Ordering::Relaxed) || !lock(&TAKEN).is_empty()
}

/// Starts or ends hearing them before Windows. False when that is needed and Windows does not allow it.
pub fn update() -> bool {
    let mut thread = lock(&THREAD);
    match (is_needed(), *thread) {
        (true, None) => {
            let (ready, started) = mpsc::channel();
            std::thread::spawn(move || run(&ready));
            *thread = started.recv().ok().flatten();
            thread.is_some()
        }
        (false, Some(id)) => {
            // SAFETY: only a number.
            unsafe { PostThreadMessageW(id, STOP, 0, 0) };
            true
        }
        _ => true,
    }
}

fn run(ready: &mpsc::Sender<Option<u32>>) {
    // SAFETY: the hook belongs to this thread, which reads its messages and takes it away at the end.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let mut message: MSG = std::mem::zeroed();
        // From here on it can get messages.
        PeekMessageW(&mut message, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), GetModuleHandleW(null_mut()), 0);
        let _ = ready.send((!hook.is_null()).then(|| GetCurrentThreadId()));
        if hook.is_null() {
            return;
        }
        let mut until = None;
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            match message.message {
                STOP => {
                    // Until the keys are let go, or Windows would act on their repeats.
                    until = Some(Instant::now() + Duration::from_secs(5));
                    SetTimer(null_mut(), 0, 50, None);
                }
                WM_TIMER => {
                    let mut thread = lock(&THREAD);
                    let is_over = until.is_some_and(|until| lock(&HELD).is_empty() || Instant::now() > until);
                    if is_needed() || is_over {
                        KillTimer(null_mut(), message.wParam);
                    }
                    if is_needed() {
                        until = None;
                    } else if is_over {
                        *thread = None;
                        break;
                    }
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
        UnhookWindowsHookEx(hook);
    }
}

unsafe fn press(key: u32) {
    keybd_event(key as u8, 0, 0, 0);
    keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        let key = (*(data as *const KBDLLHOOKSTRUCT)).vkCode;
        // Those that this presses itself.
        if key == NOTHING || STAND_INS.contains(&key) {
            return CallNextHookEx(null_mut(), code, message, data);
        }
        let is_down = matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if takes(&mut lock(&HELD), key, is_down, |key| GetAsyncKeyState(i32::from(key)) < 0, pressed) {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}

/// True when it is for OddSnap.
fn pressed(modifiers: u32, key: u32) -> bool {
    if LISTENS.load(Ordering::Relaxed) {
        // SAFETY: only numbers.
        unsafe {
            PostMessageW(HEARS.load(Ordering::Relaxed) as HWND, HEARD, modifiers as WPARAM, key as LPARAM);
            press(NOTHING);
        }
        return true;
    }
    let stand_in = lock(&TAKEN).iter().find(|(keys, _)| *keys == (modifiers, key)).map(|(_, stand_in)| *stand_in);
    if let Some(stand_in) = stand_in {
        // SAFETY: only numbers.
        unsafe { press(stand_in) };
    }
    stand_in.is_some()
}

/// A key that was taken stays with OddSnap until it is let go, with its repeats.
fn takes(held: &mut Vec<u32>, key: u32, is_down: bool, down: impl Fn(u16) -> bool, pressed: impl Fn(u32, u32) -> bool) -> bool {
    if !is_down {
        let before = held.len();
        held.retain(|other| *other != key);
        return held.len() != before;
    }
    if held.contains(&key) {
        return true;
    }
    let is_modifier = matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
    if is_modifier || !(down(VK_LWIN) || down(VK_RWIN)) {
        return false;
    }
    let with = |key: u16, modifier: u32| if down(key) { modifier } else { 0 };
    let modifiers = MOD_WIN | with(VK_CONTROL, MOD_CONTROL) | with(VK_MENU, MOD_ALT) | with(VK_SHIFT, MOD_SHIFT);
    if pressed(modifiers, key) {
        held.push(key);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_kept_from_windows_until_its_key_is_let_go() {
        let mut held = Vec::new();
        let s = u32::from(b'S');
        let both = |key: u16| key == VK_LWIN || key == VK_SHIFT;
        let mine = |modifiers: u32, key: u32| (modifiers, key) == (MOD_WIN | MOD_SHIFT, s);
        assert!(!takes(&mut held, s, true, |key| key == VK_SHIFT, mine), "without the Windows key");
        assert!(!takes(&mut held, s, true, |key| key == VK_RWIN, mine), "another shortcut");
        assert!(!takes(&mut held, u32::from(VK_LWIN), true, both, |_, _| true), "only the Windows key");
        assert!(takes(&mut held, s, true, both, mine));
        // Its repeats, also after the others were let go.
        assert!(takes(&mut held, s, true, |_| false, |_, _| panic!("pressed twice")));
        assert!(!takes(&mut held, u32::from(b'X'), false, both, mine));
        assert!(takes(&mut held, s, false, both, mine));
        assert!(!takes(&mut held, s, false, both, mine));
    }
}
