//! Dragging a capture out of its preview into another app.

use crate::office;
use oddsnap_core::file_name;
use oddsnap_core::image::Image;
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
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
        if escape.as_bool() {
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

/// Up to this many pixels the file is there before anyone notices the wait.
const MOST_TO_WAIT_FOR: usize = 4_000_000;

enum State {
    Writing { task: JoinHandle<std::result::Result<PathBuf, String>>, is_small: bool },
    There(PathBuf),
    Failed(String),
}

/// A file for a picture that was not saved, so it can be dragged. Written as soon as the preview is there, and deleted
/// when this is dropped.
pub struct TemporaryFile {
    state: RefCell<Option<State>>,
    was_dropped: std::cell::Cell<bool>,
}

impl TemporaryFile {
    pub fn prepare(picture: &Image) -> Self {
        let picture = picture.clone();
        let is_small = picture.pixels.len() <= MOST_TO_WAIT_FOR;
        let random: String = (0..4).map(|_| file_name::random()).collect();
        let path = std::env::temp_dir().join(format!("oddsnap_toast_drag_{random}.png"));
        let task = std::thread::spawn(move || {
            let bytes = picture.png().ok_or("this picture cannot be saved in that format")?;
            std::fs::write(&path, bytes).map_err(|error| {
                let _ = std::fs::remove_file(&path);
                error.to_string()
            })?;
            Ok(path)
        });
        Self { state: RefCell::new(Some(State::Writing { task, is_small })), was_dropped: Default::default() }
    }

    /// An error when a large one is not ready yet. The user can try again a moment later.
    pub fn path(&self) -> std::result::Result<PathBuf, String> {
        let mut state = self.state.borrow_mut();
        if matches!(&*state, Some(State::Writing { task, is_small: false }) if !task.is_finished()) {
            return Err("Preparing the preview file. Try dragging again in a moment.".into());
        }
        let now = match state.take() {
            Some(State::Writing { task, .. }) => match task.join() {
                Ok(Ok(path)) => State::There(path),
                Ok(Err(why)) => State::Failed(why),
                Err(_) => State::Failed("No preview file is available to drag.".into()),
            },
            Some(other) => other,
            None => State::Failed("No preview file is available to drag.".into()),
        };
        let path = match &now {
            State::There(path) => Ok(path.clone()),
            State::Failed(why) => Err(why.clone()),
            State::Writing { .. } => unreachable!("it was waited for"),
        };
        *state = Some(now);
        path
    }

    /// The app that got it may read it later, so it stays for a while after the preview is gone.
    pub fn was_dropped(&self) {
        self.was_dropped.set(true);
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        match self.state.take() {
            Some(State::There(path)) if self.was_dropped.get() => office::delete_later(path),
            Some(State::There(path)) => {
                let _ = std::fs::remove_file(path);
            }
            Some(State::Writing { task, .. }) => {
                // Closing a preview does not wait for its file.
                std::thread::spawn(move || {
                    if let Ok(Ok(path)) = task.join() {
                        let _ = std::fs::remove_file(path);
                    }
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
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
        let file = TemporaryFile::prepare(&picture);
        let path = file.path().unwrap();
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

    #[test]
    fn the_file_goes_with_the_preview() {
        let file = TemporaryFile::prepare(&picture(50, 40));
        let path = file.path().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), picture(50, 40).png().unwrap());
        assert_eq!(file.path().unwrap(), path);
        drop(file);
        assert!(!path.exists());

        // An app that got it still has time to read it.
        let file = TemporaryFile::prepare(&picture(5, 4));
        let path = file.path().unwrap();
        file.was_dropped();
        drop(file);
        assert!(path.exists());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_large_picture_does_not_hold_up_the_window() {
        let file = TemporaryFile::prepare(&picture(4000, 2500));
        let until = Instant::now() + Duration::from_secs(60);
        let path = loop {
            match file.path() {
                Ok(path) => break path,
                Err(why) => assert_eq!(why, "Preparing the preview file. Try dragging again in a moment."),
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        };
        drop(file);
        assert!(!path.exists());
    }
}
