//! Puts a picture into Word, PowerPoint or Excel, and opens a file with another program.

use crate::drag::Ole;
use oddsnap_pages::Value;
use oddsnap_pictures::office::{on_slide, open_with_ending, Target};
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::Duration;
use windows::core::{Error, IUnknown, Interface, Result, BSTR, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{DISP_E_EXCEPTION, ERROR_CANCELLED, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{GetActiveObject, DISPID_PROPERTYPUT};
use windows::Win32::System::Variant::VARIANT;
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn is_installed(target: Target) -> bool {
    id_of(target).is_ok()
}

pub fn installed() -> Vec<Target> {
    Target::ALL.into_iter().filter(|target| is_installed(*target)).collect()
}

fn id_of(target: Target) -> Result<GUID> {
    // SAFETY: the text lives as long as the call.
    unsafe { CLSIDFromProgID(&HSTRING::from(target.program())) }
}

/// Into the document that is open, or a new one. Starting the program takes seconds, so not on the thread of the
/// windows. The picture is kept in the document, so the file can be deleted after this.
pub fn send(path: &Path, target: Target) -> std::result::Result<(), String> {
    if !path.is_file() {
        return Err("The image file is no longer on disk.".into());
    }
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let Ok(id) = id_of(target) else { return Err(format!("{} is not installed.", target.name())) };
    // SAFETY: COM is closed after everything that belongs to it.
    unsafe {
        let opened = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let sent = match program(&id) {
            Ok(program) => put_in(&program, target, &path),
            Err(_) => Err(format!("Couldn't start {}.", target.name())),
        };
        if opened {
            CoUninitialize();
        }
        sent
    }
}

/// The one that runs, or a new one.
unsafe fn program(id: &GUID) -> Result<Object> {
    let mut running: Option<IUnknown> = None;
    if GetActiveObject(id, None, &mut running).is_ok() {
        if let Some(program) = running.and_then(|running| running.cast().ok()) {
            return Ok(Object(program));
        }
    }
    CoCreateInstance(id, None, CLSCTX_LOCAL_SERVER | CLSCTX_INPROC_SERVER).map(Object)
}

fn put_in(program: &Object, target: Target, path: &Path) -> std::result::Result<(), String> {
    let put = || -> Result<()> {
        program.set("Visible", true.into())?;
        let file = VARIANT::from(path.to_string_lossy().as_ref());
        // Not as a link to the file, but in the document.
        let (link, keep) = (VARIANT::from(false), VARIANT::from(true));
        match target {
            Target::Word => {
                program.open_or_new("Documents")?;
                program.object("Selection")?.object("InlineShapes")?.call("AddPicture", vec![file, link, keep])?;
            }
            Target::PowerPoint => {
                let all = program.object("Presentations")?;
                let shown = if all.number("Count")? > 0.0 { program.object("ActivePresentation")? } else { all.make("Add", vec![])? };
                let slides = shown.object("Slides")?;
                let slide = if slides.number("Count")? > 0.0 {
                    program.object("ActiveWindow")?.object("View")?.object("Slide")?
                } else {
                    const BLANK: i32 = 12;
                    slides.make("Add", vec![1.into(), BLANK.into()])?
                };
                let page = shown.object("PageSetup")?;
                let (width, height) = (page.number("SlideWidth")? as f32, page.number("SlideHeight")? as f32);
                let picture = oddsnap_pictures::open::file(path).map_err(|why| Error::new(HRESULT(-1), why))?;
                let (x, y, w, h) = on_slide(picture.width, picture.height, width, height);
                let place = [x, y, w, h].map(|n| VARIANT::from(f64::from(n)));
                slide.object("Shapes")?.call("AddPicture", [file, link, keep].into_iter().chain(place).collect())?;
            }
            Target::Excel => {
                program.open_or_new("Workbooks")?;
                program.object("ActiveSheet")?.object("Pictures")?.call("Insert", vec![file])?;
            }
        }
        Ok(())
    };
    put().map_err(|error| said(&error))
}

/// Some programs give only a number.
fn said(error: &Error) -> String {
    let text = error.message();
    if text.is_empty() { format!("Exception from HRESULT: 0x{:08X}", error.code().0) } else { text }
}

/// Something in another program, whose methods are found by their names. So it works with every version of Office.
struct Object(IDispatch);

impl Object {
    fn open_or_new(&self, all: &str) -> Result<()> {
        let all = self.object(all)?;
        if all.number("Count")? <= 0.0 {
            all.call("Add", vec![])?;
        }
        Ok(())
    }

    fn object(&self, name: &str) -> Result<Self> {
        self.make(name, vec![])
    }

    fn make(&self, name: &str, with: Vec<VARIANT>) -> Result<Self> {
        IDispatch::try_from(&self.call(name, with)?).map(Self)
    }

    fn number(&self, name: &str) -> Result<f64> {
        f64::try_from(&self.call(name, vec![])?)
    }

    /// A method, or reading a property: which of both a name is, only the program knows.
    fn call(&self, name: &str, with: Vec<VARIANT>) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, with)
    }

    fn set(&self, name: &str, value: VARIANT) -> Result<()> {
        self.invoke(name, DISPATCH_PROPERTYPUT, vec![value]).map(drop)
    }

    fn invoke(&self, name: &str, how: DISPATCH_FLAGS, mut with: Vec<VARIANT>) -> Result<VARIANT> {
        // The last one comes first.
        with.reverse();
        let wide = HSTRING::from(name);
        let mut put = DISPID_PROPERTYPUT;
        let named = how == DISPATCH_PROPERTYPUT;
        let about = DISPPARAMS {
            rgvarg: with.as_mut_ptr(),
            cArgs: with.len() as u32,
            rgdispidNamedArgs: if named { &mut put } else { null_mut() },
            cNamedArgs: named.into(),
        };
        patiently(|| {
            // SAFETY: everything the call points at lives until it is done, and the texts about an error are freed.
            unsafe {
                let mut id = 0;
                self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(wide.as_ptr()), 1, 0, &mut id)?;
                let (mut result, mut why) = (VARIANT::default(), EXCEPINFO::default());
                let done = self.0.Invoke(id, &GUID::zeroed(), 0, how, &about, Some(&mut result), Some(&mut why), None);
                let [_, text, _]: [BSTR; 3] = [why.bstrSource, why.bstrDescription, why.bstrHelpFile].map(ManuallyDrop::into_inner);
                match done {
                    Err(error) if error.code() == DISP_E_EXCEPTION => {
                        let code = if why.scode < 0 { HRESULT(why.scode) } else { DISP_E_EXCEPTION };
                        Err(if text.is_empty() { Error::from_hresult(code) } else { Error::new(code, text.to_string()) })
                    }
                    Err(error) => Err(error),
                    Ok(()) => Ok(result),
                }
            }
        })
    }
}

/// Office refuses calls while it starts or shows a dialog. It did nothing then, so asking again is safe.
fn patiently<T>(mut act: impl FnMut() -> Result<T>) -> Result<T> {
    for _ in 0..40 {
        match act() {
            Err(error) if [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER].contains(&error.code()) => {
                std::thread::sleep(Duration::from_millis(250));
            }
            done => return done,
        }
    }
    act()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    /// With the program the user chose before. Its name, for "Opened {0}."
    With(String),
    /// The user chose one now: "Choose an app from Windows."
    Asked,
    Cancelled,
}

/// Opens a file with the program chosen for its kind, or asks for one. Then it waits for the user, and other messages
/// are still handled, so nothing may be borrowed. `apps` is the setting "OpenWithApps".
/// A temporary file has to stay for a while: give it to `delete_later`.
pub fn open_with(path: &Path, apps: &Value) -> std::result::Result<Opened, String> {
    if !path.is_file() {
        return Err("The file to open is no longer on disk.".into());
    }
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let _ole = Ole::open();
    if let Some(app) = chosen_app(apps, &path) {
        // A path has no quotes in it.
        run(None, &app, Some(&format!("\"{}\"", path.display())))?;
        return Ok(Opened::With(name_of(&app, &path)));
    }
    match ask(&path) {
        Ok(()) => Ok(Opened::Asked),
        Err(code) if code == ERROR_CANCELLED.to_hresult() => Ok(Opened::Cancelled),
        Err(_) => run(Some("openas"), &path, None).map(|()| Opened::Asked),
    }
}

/// None when nothing was chosen for this kind of file, or the program is gone.
pub fn chosen_app(apps: &Value, path: &Path) -> Option<PathBuf> {
    let ending = open_with_ending(path.extension()?.to_str()?)?;
    let app = apps.as_object()?.iter().find(|(key, _)| open_with_ending(key) == Some(ending))?.1.as_str()?;
    Some(expanded(app.trim().trim_matches('"'))).filter(|app| app.is_file())
}

/// With what Windows knows for names like %ProgramFiles%.
fn expanded(path: &str) -> PathBuf {
    let from = crate::wide(path);
    let mut to = vec![0u16; 32_768];
    // SAFETY: Windows gets the real length. The answer counts the zero at the end.
    let length = unsafe { ExpandEnvironmentStringsW(from.as_ptr(), to.as_mut_ptr(), to.len() as u32) } as usize;
    if length == 0 || length > to.len() {
        return path.into();
    }
    String::from_utf16_lossy(&to[..length - 1]).into()
}

fn name_of(app: &Path, path: &Path) -> String {
    let name = app.file_stem().unwrap_or_default().to_string_lossy();
    if name.trim().is_empty() {
        return path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
    }
    name.into_owned()
}

fn ask(path: &Path) -> std::result::Result<(), HRESULT> {
    let file = crate::wide(&path.to_string_lossy());
    let about = OPENASINFO { pcszFile: file.as_ptr(), pcszClass: null_mut(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC };
    // SAFETY: the text lives until the dialog is closed.
    HRESULT(unsafe { SHOpenWithDialog(null_mut(), &about) }).ok().map_err(|error| error.code())
}

fn run(verb: Option<&str>, file: &Path, with: Option<&str>) -> std::result::Result<(), String> {
    let [verb, with] = [verb, with].map(|text| text.map(crate::wide));
    let file = crate::wide(&file.to_string_lossy());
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

/// For a file that another program may still open. It stays when OddSnap ends before that.
pub fn delete_later(path: PathBuf) {
    std::thread::spawn(move || delete_after(&path, Duration::from_secs(10 * 60), Duration::from_secs(60)));
}

/// Tries three times, because the other program can have it open. True when it is gone.
fn delete_after(path: &Path, wait: Duration, again: Duration) -> bool {
    std::thread::sleep(wait);
    (0..3).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(again);
        }
        !path.exists() || std::fs::remove_file(path).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::windows::fs::OpenOptionsExt;

    /// A list that every Windows has, without a window, that is called in the same way as Office.
    fn list() -> Object {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            let id = CLSIDFromProgID(&HSTRING::from("Scripting.Dictionary")).unwrap();
            CoCreateInstance(&id, None, CLSCTX_INPROC_SERVER).map(Object).unwrap()
        }
    }

    #[test]
    fn methods_and_properties_are_found_by_name() {
        let list = list();
        list.set("CompareMode", 1.into()).unwrap();
        assert_eq!(list.number("CompareMode").unwrap(), 1.0);
        // The key first, then what belongs to it.
        list.call("Add", vec!["left".into(), 36.5f64.into()]).unwrap();
        list.call("Add", vec!["self".into(), VARIANT::from(list.0.clone())]).unwrap();
        assert_eq!(list.number("Count").unwrap(), 2.0);
        assert_eq!(f64::try_from(&list.call("Item", vec!["LEFT".into()]).unwrap()).unwrap(), 36.5);
        assert_eq!(list.make("Item", vec!["self".into()]).unwrap().number("Count").unwrap(), 2.0);
        assert!(list.object("Count").is_err());
        assert!(list.call("NotThere", vec![]).is_err());
        // The same key again: the program itself says what is wrong, here with only a number.
        let error = list.call("Add", vec!["left".into(), 1.into()]).unwrap_err();
        assert_eq!(said(&error), "Exception from HRESULT: 0x800A01C9");
        list.call("RemoveAll", vec![]).unwrap();
    }

    #[test]
    fn a_busy_program_is_asked_again() {
        let mut calls = 0;
        let done = patiently(|| {
            calls += 1;
            if calls < 3 { Err(RPC_E_CALL_REJECTED.into()) } else { Ok(calls) }
        });
        assert_eq!(done.unwrap(), 3);
    }

    #[test]
    fn a_file_that_is_gone_starts_nothing() {
        let gone = Path::new("C:\\not there\\a.png");
        assert_eq!(send(gone, Target::Word).unwrap_err(), "The image file is no longer on disk.");
        assert_eq!(open_with(gone, &json!({})).unwrap_err(), "The file to open is no longer on disk.");
    }

    #[test]
    fn the_chosen_app_is_found() {
        let folder = std::env::temp_dir().join(format!("oddsnap-rust-office-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let app = folder.join("My Editor.exe");
        std::fs::write(&app, "").unwrap();
        let quoted = format!("\"%TEMP%\\{}\\My Editor.exe\"", folder.file_name().unwrap().to_string_lossy());
        let apps = json!({ ".png": app, "mp4": quoted, ".gif": folder.join("gone.exe"), ".bmp": 5 });
        let found = |name: &str| chosen_app(&apps, Path::new(name));
        assert_eq!(found("a.PNG"), Some(app.clone()));
        assert!(found("a.mp4").is_some_and(|app| app.is_file()));
        for none in ["a.gif", "a.bmp", "a.jpg", "a.txt", "a"] {
            assert_eq!(found(none), None, "{none}");
        }
        assert_eq!(chosen_app(&Value::Null, Path::new("a.png")), None);
        assert_eq!(name_of(&app, Path::new("a.png")), "My Editor");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_temporary_file_goes_when_nobody_has_it_open() {
        let path = std::env::temp_dir().join(format!("oddsnap-rust-later-{}.png", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let open = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let (none, short) = (Duration::ZERO, Duration::from_millis(1));
        assert!(!delete_after(&path, none, short));
        drop(open);
        assert!(delete_after(&path, none, short) && !path.exists());
        assert!(delete_after(&path, none, short));
    }
}
