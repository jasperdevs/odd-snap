//! Dragging a capture out of its preview into another app.

use oddsnap_core::image::Image;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{IUnknown, IUnknown_Vtbl, Interface, Result, BOOL, GUID, HRESULT, HSTRING};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, E_NOINTERFACE, E_OUTOFMEMORY, E_POINTER, HGLOBAL, S_OK};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{BHID_DataObject, IDataObjectAsyncCapability, IShellItem, SHCreateItemFromParsingName};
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
    // For good: Explorer can still copy, or ask about a file with the same name, when this is done.
    thread_local!(static OLE: Ole = Ole::open());
    OLE.with(|_| {});
    let data = data(path, picture).map_err(|error| error.message())?;
    let mut effect = DROPEFFECT_NONE;
    // SAFETY: both objects live until the call is done.
    let result = unsafe { DoDragDrop(&data, &Source::make(), DROPEFFECT_COPY, &mut effect) };
    result.ok().map_err(|error| error.message())?;
    Ok(result == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE)
}

/// The file as Explorer gives it, and the picture for apps that take no files.
fn data(path: &Path, picture: Option<&Image>) -> Result<IDataObject> {
    let path = HSTRING::from(std::path::absolute(path)?.as_path());
    // SAFETY: the text lives as long as the call.
    let data: IDataObject = unsafe {
        let file: IShellItem = SHCreateItemFromParsingName(&path, None)?;
        file.BindToHandler(None, &BHID_DataObject)?
    };
    // Otherwise OddSnap stands still until Explorer has copied it, also while that asks something.
    // SAFETY: only a switch of the object.
    if let Ok(later) = data.cast::<IDataObjectAsyncCapability>() {
        let _ = unsafe { later.SetAsyncMode(true) };
    }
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
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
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

        // Nobody has to wait until the other app is done with it.
        assert!(unsafe { both.cast::<IDataObjectAsyncCapability>().unwrap().GetAsyncMode() }.unwrap().as_bool());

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
