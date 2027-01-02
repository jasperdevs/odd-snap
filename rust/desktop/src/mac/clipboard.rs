use super::kit::url;
use super::surface::files_in;
use objc2::runtime::ProtocolObject;
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use oddsnap_core::image::Image;
use oddsnap_pictures::open;
use std::cell::Cell;
use std::path::Path;

thread_local! {
    /// What the system counted up to with the last copy from here.
    static OWN: Cell<Option<isize>> = const { Cell::new(None) };
}

/// Whether the last thing that was copied is from here.
pub fn is_own() -> bool {
    OWN.get() == Some(NSPasteboard::generalPasteboard().changeCount())
}

/// One thing that is copied, in every way that programs may want it.
fn put(fill: impl FnOnce(&NSPasteboardItem) -> bool) -> bool {
    let item = NSPasteboardItem::new();
    let board = NSPasteboard::generalPasteboard();
    fill(&item) && {
        board.clearContents();
        let copied = board.writeObjects(&NSArray::from_slice(&[ProtocolObject::from_ref(&*item)]));
        OWN.set(copied.then(|| board.changeCount()));
        copied
    }
}

fn add_file(item: &NSPasteboardItem, path: &Path) -> bool {
    let text = url(path).ok().and_then(|url| url.absoluteString());
    // SAFETY: a name that is always there.
    text.is_some_and(|text| item.setString_forType(&text, unsafe { NSPasteboardTypeFileURL }))
}

pub fn copy(image: &Image, path: Option<&Path>) -> bool {
    let Some(png) = image.png() else { return false };
    put(|item| {
        // SAFETY: a name that is always there.
        let done = item.setData_forType(&NSData::from_vec(png), unsafe { NSPasteboardTypePNG });
        done && path.is_none_or(|path| add_file(item, path))
    })
}

pub fn copy_text(text: &str) -> bool {
    // SAFETY: a name that is always there.
    put(|item| item.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }))
}

pub fn copy_file(path: &Path) -> bool {
    put(|item| add_file(item, path))
}

pub fn text() -> Option<String> {
    // SAFETY: a name that is always there.
    let text = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString });
    text.map(|text| text.to_string()).filter(|text| !text.is_empty())
}

fn picture_file(board: &NSPasteboard) -> Option<std::path::PathBuf> {
    files_in(board).into_iter().find(|file| open::is_picture(file))
}

pub fn has_picture() -> bool {
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: names that are always there.
    let kinds = NSArray::from_slice(&unsafe { [NSPasteboardTypePNG, NSPasteboardTypeTIFF] });
    board.availableTypeFromArray(&kinds).is_some() || picture_file(&board).is_some()
}

/// A copied file also has the picture of its icon, so the file comes first.
pub fn picture() -> Result<Option<Image>, String> {
    let board = NSPasteboard::generalPasteboard();
    if let Some(file) = picture_file(&board) {
        return open::file(&file).map(Some);
    }
    // SAFETY: names that are always there.
    let (png, tiff) = unsafe { (NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    if let Some(data) = board.dataForType(png) {
        return open::read(&data.to_vec()).map(Some);
    }
    let Some(data) = board.dataForType(tiff) else { return Ok(None) };
    // Most programs of a Mac copy this, and only macOS knows all kinds of it.
    let picture = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &data);
    // SAFETY: without any settings.
    let png = picture.and_then(|picture| unsafe { picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) });
    png.map_or(Err(open::NOT_READ.into()), |png| open::read(&png.to_vec()).map(Some))
}
