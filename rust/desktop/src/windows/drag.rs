//! Dragging a capture out of its preview into another app.

use oddsnap_core::image::Image;
use std::cell::Cell;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{IUnknown, IUnknown_Vtbl, Interface, Result, BOOL, GUID, HRESULT, HSTRING};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, E_NOINTERFACE, E_OUTOFMEMORY, E_POINTER, HGLOBAL, S_OK};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::WindowsAndMessaging::{LoadCursorW, SetCursor, IDC_HAND};

/// What dragging and some dialogs of Windows need on the thread of the windows.
pub struct Ole(bool);

impl Ole {
    pub fn open() -> Self {
        // SAFETY: closed again in drop, but only if this worked.
        Self(unsafe { OleInitialize(None) }.is_ok())
    }
}

impl Drop for Ole {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: goes with the call in `open`.
            unsafe { OleUninitialize() };
        }
    }
}

/// Call it while the left button is down. It waits until the button is let go, and other messages are still handled
/// meanwhile, so nothing may be borrowed. False when it was dropped nowhere.
pub fn start(path: &Path, picture: Option<&Image>) -> std::result::Result<bool, String> {
    let _ole = Ole::open();
    // The other app still has the one before.
    let Some(_awake) = Awake::keep() else { return Ok(false) };
    let data = data(path, picture).map_err(|error| error.message())?;
    let mut effect = DROPEFFECT_NONE;
    // SAFETY: both objects live until the call is done.
    let result = unsafe { DoDragDrop(&data, &Source::make(), DROPEFFECT_COPY, &mut effect) };
    result.ok().map_err(|error| error.message())?;
    Ok(result == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE)
}

/// An app that gets a file can take its time: Explorer asks what to do when there is one with that name, and only answers
/// after that. As long as this lives, OddSnap goes on meanwhile.
struct Awake(*mut c_void);

thread_local! {
    static IS_AWAKE: Cell<bool> = const { Cell::new(false) };
    /// What came in meanwhile is handled now. It can wait for other apps too, and then nothing else may come in between.
    static IS_HANDLING: Cell<bool> = const { Cell::new(false) };
}

/// `IMessageFilter`, by hand as below.
#[repr(C)]
struct WhileWaiting {
    base: IUnknown_Vtbl,
    comes_in: unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32, *const c_void) -> u32,
    is_busy: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32) -> u32,
    message: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32) -> u32,
}

#[link(name = "ole32")]
extern "system" {
    fn CoRegisterMessageFilter(new: *mut c_void, old: *mut *mut c_void) -> i32;
}

/// Shorter answers are no reason to do something else in between. In milliseconds.
const SOON: u32 = 200;

impl Awake {
    const ID: GUID = GUID::from_u128(0x00000016_0000_0000_c000_000000000046);
    const METHODS: WhileWaiting = WhileWaiting {
        base: IUnknown_Vtbl { QueryInterface: Self::query, AddRef: Self::count, Release: Self::count },
        comes_in: Self::comes_in,
        is_busy: Self::is_busy,
        message: Self::message,
    };

    /// None while there is one already.
    fn keep() -> Option<Self> {
        static METHODS: WhileWaiting = Awake::METHODS;
        static FILTER: &WhileWaiting = &METHODS;
        if IS_AWAKE.replace(true) {
            return None;
        }
        let mut before = null_mut();
        // SAFETY: the object is there as long as the program. The one before comes back in drop.
        unsafe { CoRegisterMessageFilter((&raw const FILTER).cast_mut().cast(), &mut before) };
        Some(Self(before))
    }

    unsafe extern "system" fn query(this: *mut c_void, wanted: *const GUID, found: *mut *mut c_void) -> HRESULT {
        if wanted.is_null() || found.is_null() {
            return E_POINTER;
        }
        let is_it = *wanted == IUnknown::IID || *wanted == Self::ID;
        *found = if is_it { this } else { null_mut() };
        if is_it { S_OK } else { E_NOINTERFACE }
    }

    /// It is never freed.
    unsafe extern "system" fn count(_: *mut c_void) -> u32 {
        1
    }

    /// Calls of others are answered, as without this.
    unsafe extern "system" fn comes_in(_: *mut c_void, _: u32, _: *mut c_void, _: u32, _: *const c_void) -> u32 {
        0
    }

    /// Not again when the other app says that it is busy, as without this.
    unsafe extern "system" fn is_busy(_: *mut c_void, _: *mut c_void, _: u32, _: u32) -> u32 {
        u32::MAX
    }

    unsafe extern "system" fn message(_: *mut c_void, _: *mut c_void, waited: u32, _: u32) -> u32 {
        const STOP: u32 = 0;
        const LEAVE: u32 = 1;
        const USUAL: u32 = 2;
        if waited < SOON || IS_HANDLING.replace(true) {
            return USUAL;
        }
        let goes_on = super::events::handle_waiting();
        IS_HANDLING.set(false);
        // Nobody waits for the answer any more when OddSnap ends.
        if goes_on { LEAVE } else { STOP }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        let mut own = null_mut();
        // SAFETY: the one before was given with a count of its own, which ends here.
        unsafe {
            CoRegisterMessageFilter(self.0, &mut own);
            if !self.0.is_null() {
                drop(IUnknown::from_raw(self.0));
            }
        }
        IS_AWAKE.set(false);
    }
}

/// The file as Explorer gives it, and the picture for apps that take no files.
fn data(path: &Path, picture: Option<&Image>) -> Result<IDataObject> {
    let path = HSTRING::from(std::path::absolute(path)?.as_path());
    // SAFETY: the text lives as long as the call.
    let data: IDataObject = unsafe {
        let file: IShellItem = SHCreateItemFromParsingName(&path, None)?;
        file.BindToHandler(None, &BHID_DataObject)?
    };
    if let Some(picture) = picture {
        put(&data, CF_DIB, &picture.dib())?;
    }
    Ok(data)
}

fn format(kind: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: kind.0, ptd: null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}

fn put(data: &IDataObject, kind: CLIPBOARD_FORMAT, bytes: &[u8]) -> Result<()> {
    // SAFETY: the memory is as large as what is written. It belongs to `data` once that took it.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let to = GlobalLock(memory);
        if to.is_null() {
            GlobalFree(memory);
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast(), bytes.len());
        GlobalUnlock(memory);
        let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: HGLOBAL(memory) }, ..Default::default() };
        data.SetData(&format(kind), &medium, true).inspect_err(|_| {
            GlobalFree(memory);
        })
    }
}

/// Says when dragging ends, and shows a hand meanwhile. Made by hand because `#[implement]` needs a crate of its own.
#[repr(C)]
struct Source {
    methods: *const IDropSource_Vtbl,
    users: AtomicU32,
}

impl Source {
    const METHODS: IDropSource_Vtbl = IDropSource_Vtbl {
        base__: IUnknown_Vtbl { QueryInterface: Self::query, AddRef: Self::add, Release: Self::release },
        QueryContinueDrag: Self::goes_on,
        GiveFeedback: Self::feedback,
    };

    fn make() -> IDropSource {
        static METHODS: IDropSource_Vtbl = Source::METHODS;
        // SAFETY: the object starts with its methods, has one user, and frees itself after the last one.
        unsafe { IDropSource::from_raw(Box::into_raw(Box::new(Self { methods: &METHODS, users: AtomicU32::new(1) })).cast()) }
    }

    unsafe extern "system" fn query(this: *mut c_void, wanted: *const GUID, found: *mut *mut c_void) -> HRESULT {
        if wanted.is_null() || found.is_null() {
            return E_POINTER;
        }
        if *wanted != IUnknown::IID && *wanted != IDropSource::IID {
            *found = null_mut();
            return E_NOINTERFACE;
        }
        Self::add(this);
        *found = this;
        S_OK
    }

    unsafe extern "system" fn add(this: *mut c_void) -> u32 {
        (*this.cast::<Self>()).users.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        let left = (*this.cast::<Self>()).users.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            drop(Box::from_raw(this.cast::<Self>()));
        }
        left
    }

    unsafe extern "system" fn goes_on(_: *mut c_void, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        // The preview does not have the keyboard, and then Windows does not say that Escape is pressed.
        if escape.as_bool() || crate::input::is_key_down(0x1B) {
            DRAGDROP_S_CANCEL
        } else if (keys & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON)).0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    unsafe extern "system" fn feedback(_: *mut c_void, _: DROPEFFECT) -> HRESULT {
        // S_OK means that Windows leaves the pointer as it is.
        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
        S_OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};
    use windows_sys::Win32::System::Memory::GlobalSize;

    fn picture(width: i32, height: i32) -> Image {
        Image { pixels: (0..width * height).map(|i| 0xFF00_0000 | ((i as u32).wrapping_mul(7919) & 0xFF_FFFF)).collect(), width, height }
    }

    fn bytes(data: &IDataObject, kind: CLIPBOARD_FORMAT) -> Option<Vec<u8>> {
        unsafe {
            let mut medium = data.GetData(&format(kind)).ok()?;
            let memory = medium.u.hGlobal.0;
            let bytes = std::slice::from_raw_parts(GlobalLock(memory).cast::<u8>(), GlobalSize(memory)).to_vec();
            GlobalUnlock(memory);
            ReleaseStgMedium(&mut medium);
            Some(bytes)
        }
    }

    #[test]
    fn others_get_a_file_and_a_picture() {
        // Without the window that OLE makes for itself on a thread with windows.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.unwrap();
        let picture = picture(30, 20);
        let path = std::env::temp_dir().join(format!("oddsnap-drag-{}.png", std::process::id()));
        std::fs::write(&path, picture.png().unwrap()).unwrap();
        let both = data(&path, Some(&picture)).unwrap();

        // A header of 20 bytes, then names of two bytes per letter, and an empty one at the end.
        let list = bytes(&both, CF_HDROP).unwrap();
        let start = u32::from_le_bytes(list[..4].try_into().unwrap()) as usize;
        let letters: Vec<u16> = list[start..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let names: Vec<String> = letters.split(|c| *c == 0).map(String::from_utf16_lossy).take_while(|n| !n.is_empty()).collect();
        assert_eq!((names, list[16]), (vec![path.to_string_lossy().into_owned()], 1));

        let dib = picture.dib();
        assert_eq!(bytes(&both, CF_DIB).unwrap()[..dib.len()], dib);
        assert!(bytes(&data(&path, None).unwrap(), CF_DIB).is_none());
        std::fs::remove_file(&path).unwrap();
        assert!(data(Path::new("C:\\not there\\a.png"), None).is_err());
    }

    #[test]
    fn only_one_is_dragged_while_another_app_takes_its_time() {
        // As `start` does with `Ole`. Newer versions of Windows crash without it.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.unwrap();
        let first = Awake::keep();
        assert!(first.is_some() && Awake::keep().is_none());
        drop(first);
        assert!(Awake::keep().is_some());
        let mut found = null_mut();
        unsafe {
            assert_eq!((Awake::query(null_mut(), &Awake::ID, &mut found), Awake::query(null_mut(), &IDataObject::IID, &mut found)), (S_OK, E_NOINTERFACE));
            // The usual way for short waits.
            assert_eq!(Awake::message(null_mut(), null_mut(), 0, 1), 2);
        }
    }

    #[test]
    fn what_comes_in_meanwhile_is_not_disturbed() {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
        const OWN: u32 = WM_APP + 99;
        thread_local!(static ANSWERS: Cell<(u32, u32)> = const { Cell::new((0, 0)) });
        let wait = || unsafe { Awake::message(null_mut(), null_mut(), 5000, 1) };
        super::super::events::look_first(|message| {
            if message.message == OWN {
                // It waits for another app itself, while one more message is there.
                let answer = unsafe { Awake::message(null_mut(), null_mut(), 5000, 1) };
                ANSWERS.set((ANSWERS.get().0 + 1, answer));
            }
            message.message == OWN
        });
        unsafe {
            PostThreadMessageW(GetCurrentThreadId(), OWN, 0, 0);
            PostThreadMessageW(GetCurrentThreadId(), OWN, 0, 0);
        }
        assert_eq!((wait(), ANSWERS.get()), (1, (2, 2)));
        assert_eq!(wait(), 1);
    }

    #[test]
    fn dragging_ends_with_the_button_or_escape() {
        let source = Source::make();
        let again: IDropSource = source.cast::<IUnknown>().unwrap().cast().unwrap();
        assert!(source.cast::<IDataObject>().is_err());
        drop(source);
        for (escape, keys, answer) in [
            (false, MK_LBUTTON, S_OK),
            (true, MK_LBUTTON, DRAGDROP_S_CANCEL),
            (false, MODIFIERKEYS_FLAGS(0), DRAGDROP_S_DROP),
        ] {
            assert_eq!(unsafe { again.QueryContinueDrag(escape, keys) }, answer);
        }
    }
}
