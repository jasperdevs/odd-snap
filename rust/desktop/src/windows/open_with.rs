//! The share window of Windows (Nearby Sharing, Mail, Phone Link, other apps) for a file, and its question for a program.

use super::drag::Ole;
use oddsnap_core::geometry::Rect;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::core::{factory, Error, Interface, Result, HRESULT, HSTRING};
use windows::ApplicationModel::Activation::FileActivatedEventArgs;
use windows::ApplicationModel::DataTransfer::{DataPackage, DataRequest, DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub use super::print::print;

thread_local! {
    /// Who gives the file, for each window that shares. It has to stay as long as the window.
    static SHARING: RefCell<HashMap<isize, DataTransferManager>> = RefCell::default();
}

pub fn can_share() -> bool {
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| DataTransferManager::IsSupported().unwrap_or(false))
}

/// Opens in the middle of `area`, in pixels of the screen, and comes back at once. Only on a thread with windows.
/// `translate` gives a text in the language of the user.
pub fn share(path: &Path, area: Rect, translate: &dyn Fn(&str) -> String) -> std::result::Result<(), String> {
    // The share window belongs to whichever window asked for it. The preview goes away on its own,
    // so an invisible one asks, which stays until sharing is done.
    let helper = helper(area, &translate("Share")).ok_or_else(|| std::io::Error::last_os_error().to_string())?;
    let missing = translate("The saved file is no longer on disk.");
    ask(helper, path, missing).map_err(|error| {
        // SAFETY: the window belongs to this thread.
        unsafe { DestroyWindow(helper) };
        error.message()
    })
}

fn helper(area: Rect, title: &str) -> Option<HWND> {
    // SAFETY: the texts live until the window is made.
    unsafe {
        let (class, module) = (super::wide("OddSnapRustShare"), GetModuleHandleW(null()));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
        let (x, y) = (area.x + area.w / 2, area.y + area.h / 2);
        let window = CreateWindowExW(style, class.as_ptr(), super::wide(title).as_ptr(), WS_POPUP, x, y, 1, 1, null_mut(), null_mut(), module, null());
        if window.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(window, 0, 0, LWA_ALPHA);
        Some(window)
    }
}

fn ask(helper: HWND, path: &Path, missing: String) -> Result<()> {
    let path = HSTRING::from(std::path::absolute(path)?.as_path());
    // The events can come on another thread, which may only send the window a message.
    let id = helper as isize;
    // SAFETY: the window belongs to this thread.
    unsafe {
        let shares: IDataTransferManagerInterop = factory::<DataTransferManager, _>()?;
        let window = windows::Win32::Foundation::HWND(helper);
        let manager: DataTransferManager = shares.GetForWindow(window)?;
        manager.DataRequested(&TypedEventHandler::new(move |_, event: windows::core::Ref<DataRequestedEventArgs>| {
            answer(event.ok()?.Request()?, &path, missing.clone(), id)
        }))?;
        SHARING.with_borrow_mut(|all| all.insert(id, manager));
        ShowWindow(helper, SW_SHOW);
        SetForegroundWindow(helper);
        shares.ShowShareUIForWindow(window)
    }
}

fn close(id: isize) {
    // SAFETY: only a number for Windows. A window that is gone already gets nothing.
    unsafe { PostMessageW(id as HWND, WM_CLOSE, 0, 0) };
}

fn answer(request: DataRequest, path: &HSTRING, missing: String, id: isize) -> Result<()> {
    let wait = request.GetDeferral()?;
    let failed = {
        let request = request.clone();
        move || {
            let _ = request.FailWithDisplayText(&HSTRING::from(&missing));
            close(id);
        }
    };
    let filled = move |file: Result<StorageFile>| {
        let filled = file.and_then(|file| {
            let data = request.Data()?;
            fill(&data, &file)?;
            data.ShareCompleted(&TypedEventHandler::new(move |_, _| {
                close(id);
                Ok(())
            }))?;
            data.ShareCanceled(&TypedEventHandler::new(move |_, _| {
                close(id);
                Ok(())
            }))?;
            Ok(())
        });
        if filled.is_err() {
            failed();
        }
        let _ = wait.Complete();
    };
    match StorageFile::GetFileFromPathAsync(path) {
        Ok(file) => file.when(filled),
        Err(error) => {
            filled(Err(error));
            Ok(())
        }
    }
}

/// As a file, and as a picture for apps that only take those.
fn fill(data: &DataPackage, file: &StorageFile) -> Result<()> {
    data.Properties()?.SetTitle(&file.Name()?)?;
    let items = list_like(FileActivatedEventArgs::Files, vec![Some(file.cast::<IStorageItem>()?)]);
    data.SetStorageItemsReadOnly(&items)?;
    if file.ContentType()?.to_string().to_ascii_lowercase().starts_with("image/") {
        data.SetBitmap(&RandomAccessStreamReference::CreateFromFile(file)?)?;
    }
    Ok(())
}

/// The type of a WinRT list has no name in the `windows` crate itself, so it comes from a call that gives such a list.
fn list_like<T: From<Vec<Option<IStorageItem>>>>(_: fn(&FileActivatedEventArgs) -> Result<T>, items: Vec<Option<IStorageItem>>) -> T {
    items.into()
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCDESTROY {
        // Goes only after the list is free again.
        let gone = SHARING.with_borrow_mut(|all| all.remove(&(window as isize)));
        drop(gone);
    }
    DefWindowProcW(window, message, w, l)
}

pub fn choose(path: &Path) -> std::result::Result<bool, String> {
    if !path.is_file() {
        return Err("The file to open is no longer on disk.".into());
    }
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let _ole = Ole::open();
    match ask_for_program(&path) {
        Ok(()) => Ok(true),
        Err(code) if code == ERROR_CANCELLED.to_hresult() => Ok(false),
        Err(_) => run(Some("openas"), &path, None).map(|()| true),
    }
}

pub fn with(path: &Path, program: &Path) -> std::result::Result<(), String> {
    // A path has no quotes in it.
    run(None, program, Some(&format!("\"{}\"", path.display())))
}

pub fn whole_path(path: &str) -> PathBuf {
    let from = super::wide(path);
    let mut to = vec![0u16; 32_768];
    // SAFETY: Windows gets the real length. The answer counts the zero at the end.
    let length = unsafe { ExpandEnvironmentStringsW(from.as_ptr(), to.as_mut_ptr(), to.len() as u32) } as usize;
    if length == 0 || length > to.len() {
        return path.into();
    }
    String::from_utf16_lossy(&to[..length - 1]).into()
}

fn ask_for_program(path: &Path) -> std::result::Result<(), HRESULT> {
    let file = super::wide(&path.to_string_lossy());
    let about = OPENASINFO { pcszFile: file.as_ptr(), pcszClass: null_mut(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC };
    // SAFETY: the text lives until the dialog is closed.
    HRESULT(unsafe { SHOpenWithDialog(null_mut(), &about) }).ok().map_err(|error| error.code())
}

/// Starts `file`, or opens it. `with` is what it gets.
fn run(verb: Option<&str>, file: &Path, with: Option<&str>) -> std::result::Result<(), String> {
    let [verb, with] = [verb, with].map(|text| text.map(super::wide));
    let file = super::wide(&file.to_string_lossy());
    let start = |text: &Option<Vec<u16>>| text.as_ref().map_or(null_mut(), |text| text.as_ptr().cast_mut());
    // SAFETY: the texts live as long as the call, and the structure has its size.
    unsafe {
        let mut about: SHELLEXECUTEINFOW = std::mem::zeroed();
        about.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        // The app itself says what went wrong. This thread may end soon, so Windows has to be done by then.
        about.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
        about.lpVerb = start(&verb);
        about.lpFile = file.as_ptr();
        about.lpParameters = start(&with);
        about.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut about) == 0 {
            return Err(Error::from_thread().message());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::ApplicationModel::DataTransfer::StandardDataFormats;

    #[test]
    fn names_of_windows_in_a_path() {
        assert_eq!(whole_path("%TEMP%\\a.exe"), std::env::temp_dir().join("a.exe"));
        assert_eq!(whole_path("C:\\a b.exe"), Path::new("C:\\a b.exe"));
    }

    #[test]
    fn a_picture_is_shared_as_file_and_picture() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-share-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, is_picture) in [("a b.png", true), ("text.txt", false)] {
            let path = folder.join(name);
            std::fs::write(&path, "not read").unwrap();
            let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_path())).unwrap().join().unwrap();
            let data = DataPackage::new().unwrap();
            fill(&data, &file).unwrap();
            let view = data.GetView().unwrap();
            assert_eq!(view.Properties().unwrap().Title().unwrap(), name);
            assert!(view.Contains(&StandardDataFormats::StorageItems().unwrap()).unwrap());
            assert_eq!(view.Contains(&StandardDataFormats::Bitmap().unwrap()).unwrap(), is_picture);
            let items = view.GetStorageItemsAsync().unwrap().join().unwrap();
            assert_eq!(items.GetAt(0).unwrap().Path().unwrap(), HSTRING::from(path.as_path()));
        }
        std::fs::remove_dir_all(folder).unwrap();
        can_share();
    }
}
