use super::focus;
use super::kit::{main_thread, url, why};
use super::surface::{self, Lowered};
use crate::events::Handle;
use crate::files::Types;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSFeatureUnsupportedError, NSFileManager, NSObject, NSString, NSURL};
use objc2_uniform_type_identifiers::UTType;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// What macOS calls the files with these endings.
fn kinds(endings: &[&str]) -> Retained<NSArray<UTType>> {
    let known: Vec<_> = endings.iter().filter_map(|ending| UTType::typeWithFilenameExtension(&NSString::from_str(ending))).collect();
    NSArray::from_retained_slice(&known)
}

struct Chooses {
    panel: Retained<NSSavePanel>,
    kinds: Vec<Retained<NSArray<UTType>>>,
}

define_class!(
    // SAFETY: an NSObject asks nothing of those that build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapFileKinds"]
    #[ivars = Chooses]
    struct FileKinds;

    unsafe impl NSObjectProtocol for FileKinds {}

    impl FileKinds {
        #[unsafe(method(chose:))]
        fn chose(&self, list: &NSPopUpButton) {
            let Chooses { panel, kinds } = self.ivars();
            if let Some(kinds) = usize::try_from(list.indexOfSelectedItem()).ok().and_then(|at| kinds.get(at)) {
                // It changes the ending of the name by itself.
                panel.setAllowedContentTypes(kinds);
            }
        }
    }
);

/// The list below the name to choose the kind of file from, as on Windows.
fn list_of_kinds(main: MainThreadMarker, panel: &NSSavePanel, types: Types, chosen: usize) -> (Retained<NSView>, Retained<FileKinds>) {
    let listener = FileKinds::alloc(main).set_ivars(Chooses { panel: panel.into(), kinds: types.iter().map(|(_, endings)| kinds(endings)).collect() });
    // SAFETY: how every NSObject is made.
    let listener: Retained<FileKinds> = unsafe { msg_send![super(listener), init] };
    let place = |x: f64, y: f64, w: f64, h: f64| CGRect::new(CGPoint::new(x, y), CGSize::new(w, h));
    let list = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(main), place(0.0, 8.0, 200.0, 26.0), false);
    for (name, _) in types {
        list.addItemWithTitle(&NSString::from_str(name));
    }
    list.selectItemAtIndex(chosen as isize);
    // SAFETY: the listener has this method, and lives until the question is answered.
    unsafe {
        list.setTarget(Some(&listener));
        list.setAction(Some(sel!(chose:)));
    }
    let around = NSView::initWithFrame(NSView::alloc(main), place(0.0, 0.0, 200.0, 42.0));
    around.addSubview(&list);
    (around, listener)
}

/// Waits for the answer, with the question above the windows of OddSnap.
pub fn ask(owner: Handle, question: impl FnOnce() -> NSModalResponse) -> bool {
    let lowered = Lowered::below_questions();
    let known = surface::come_to_front();
    let answer = question();
    drop(lowered);
    surface::lose_mouse(owner);
    // A preview never takes the keyboard, so it does not get it here either.
    if surface::can_take_keyboard(owner) {
        surface::activate(owner);
    } else {
        focus::give_back(known);
    }
    super::events::after_question();
    answer == NSModalResponseOK
}

fn path_of(url: Option<Retained<NSURL>>) -> Option<PathBuf> {
    url?.to_file_path()
}

pub fn ask_where_to_save(owner: Handle, now: Option<&Path>, is_new: bool) -> Option<PathBuf> {
    const TYPES: Types = &[("PNG", &["png"]), ("JPEG", &["jpg", "jpeg"]), ("WebP", &["webp"]), ("BMP", &["bmp"]), ("PDF", &["pdf"])];
    let name = now.and_then(Path::file_name).map_or("screenshot.png".into(), |name| name.to_string_lossy());
    let folder = now.filter(|_| is_new).and_then(Path::parent);
    ask_for_file(owner, &name, folder, &TYPES[..if is_new { 4 } else { 5 }], "png")
}

pub fn ask_to_save(owner: Handle, name: &str, types: Types, ending: &str) -> Option<PathBuf> {
    // With a folder in it, that is where the panel begins. The name alone goes in the field.
    let path = Path::new(name);
    let own = path.file_name().map_or(name.into(), |own| own.to_string_lossy());
    ask_for_file(owner, &own, path.parent().filter(|folder| !folder.as_os_str().is_empty()), types, ending)
}

fn ask_for_file(owner: Handle, name: &str, folder: Option<&Path>, types: Types, ending: &str) -> Option<PathBuf> {
    let main = main_thread();
    let panel = NSSavePanel::savePanel(main);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    panel.setCanCreateDirectories(true);
    if let Some(folder) = folder {
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()))));
    }
    let own = Path::new(name).extension().map(|own| own.to_string_lossy().to_lowercase());
    let with = |ending: &str| types.iter().position(|(_, endings)| endings.contains(&ending));
    let chosen = own.as_deref().and_then(with).or_else(|| with(ending)).unwrap_or(0);
    if let Some((_, endings)) = types.get(chosen).filter(|(_, endings)| !endings.is_empty()) {
        panel.setAllowedContentTypes(&kinds(endings));
    }
    let _listener = (types.len() > 1).then(|| {
        let (list, listener) = list_of_kinds(main, &panel, types, chosen);
        panel.setAccessoryView(Some(&list));
        listener
    });
    ask(owner, || panel.runModal()).then(|| path_of(panel.URL()))?
}

pub fn ask_to_open(owner: Handle, title: &str, types: Types) -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(main_thread());
    // The bar on top of it has no title any more, so it is said inside.
    panel.setMessage(Some(&NSString::from_str(title)));
    panel.setAllowsMultipleSelection(false);
    panel.setCanChooseDirectories(false);
    let endings: Vec<&str> = types.iter().flat_map(|(_, endings)| endings.iter().copied()).collect();
    // One kind without endings means every file.
    if types.iter().all(|(_, endings)| !endings.is_empty()) {
        panel.setAllowedContentTypes(&kinds(&endings));
    }
    ask(owner, || panel.runModal()).then(|| path_of(panel.URL()))?
}

pub fn open(what: &str) -> bool {
    let is_page = ["http://", "https://", "mailto:", "x-apple."].iter().any(|start| what.starts_with(start));
    let place = if is_page { NSURL::URLWithString(&NSString::from_str(what)) } else { url(Path::new(what)).ok() };
    place.is_some_and(|place| NSWorkspace::sharedWorkspace().openURL(&place))
}

pub fn show_in_folder(path: &Path) {
    if let Ok(file) = url(path) {
        NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[file]));
    }
}

pub fn recycle(path: &Path) -> std::io::Result<bool> {
    let file = url(path).map_err(std::io::Error::other)?;
    match NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&file, None) {
        Ok(()) => Ok(true),
        // Some disks have no trash.
        Err(error) if error.code() == NSFeatureUnsupportedError => Ok(false),
        Err(error) => Err(std::io::Error::other(why(&error))),
    }
}

pub fn process_in_front() -> String {
    let program = NSWorkspace::sharedWorkspace().frontmostApplication().and_then(|app| app.executableURL());
    path_of(program).and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned())).unwrap_or_default()
}

pub fn seconds_here(moment: SystemTime) -> (i64, i32) {
    let seconds = match moment.duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_secs() as i64,
        Err(before) => -(before.duration().as_secs() as i64),
    };
    // SAFETY: both are there while this runs, and macOS fills in all of it.
    let ahead = unsafe {
        let mut here = std::mem::zeroed::<libc::tm>();
        libc::localtime_r(&seconds, &mut here);
        here.tm_gmtoff
    };
    (seconds, ahead as i32)
}

pub fn delete_asked(path: &Path) -> Result<bool, i32> {
    let gone = recycle(path).and_then(|is_recycled| if is_recycled { Ok(()) } else { std::fs::remove_file(path) });
    gone.map(|()| true).map_err(|error| error.raw_os_error().unwrap_or(0))
}

pub fn is_in_use(_path: &Path) -> bool {
    false
}
