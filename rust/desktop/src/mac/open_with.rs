use super::files;
use super::kit::{main_thread, url, whole};
use super::surface::{self, Lowered};
use crate::events::Handle;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSInteger, NSPoint, NSRange, NSRangePointer, NSRect, NSRectEdge, NSString, NSURL};
use objc2_uniform_type_identifiers::UTType;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::sheets::{arrange, inside_margins, Sheet};
use std::cell::RefCell;
use std::path::Path;

pub fn can_share() -> bool {
    true
}

thread_local! {
    /// It has to stay while its menu is open, and says nothing when that is over.
    static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
}

pub fn share(path: &Path, beside: Rect, _words: &dyn Fn(&str) -> String) -> Result<(), String> {
    let middle = Point { x: beside.x + beside.w / 2, y: beside.y + beside.h / 2 };
    let (view, _) = surface::below(middle).ok_or("There is no window to open the share menu from.")?;
    let file = url(path)?;
    // SAFETY: a file is something that can be shared.
    let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), NSArray::from_retained_slice(&[file]).cast_unchecked::<AnyObject>()) };
    let place = super::kit::to_appkit(beside);
    let window = view.window().ok_or("There is no window to open the share menu from.")?;
    let inside = view.convertRect_fromView(window.convertRectFromScreen(place), None);
    let _lowered = Lowered::below_menus();
    picker.showRelativeToRect_ofView_preferredEdge(inside, &view, NSRectEdge::MinY);
    PICKER.set(Some(picker));
    Ok(())
}

pub fn choose(path: &Path) -> Result<bool, String> {
    let file = url(path)?;
    let panel = NSOpenPanel::openPanel(main_thread());
    panel.setDirectoryURL(NSURL::from_directory_path("/Applications").as_deref());
    panel.setAllowsMultipleSelection(false);
    if let Some(programs) = UTType::typeWithIdentifier(&NSString::from_str("com.apple.application")) {
        panel.setAllowedContentTypes(&NSArray::from_retained_slice(&[programs]));
    }
    if !files::ask(crate::events::NO_WINDOW, || panel.runModal()) {
        return Ok(false);
    }
    let Some(program) = panel.URL() else { return Ok(false) };
    let how = NSWorkspaceOpenConfiguration::configuration();
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(&NSArray::from_retained_slice(&[file]), &program, &how, None);
    Ok(true)
}

struct Paper {
    picture: CFRetained<CGImage>,
    size: (i32, i32),
    info: Retained<NSPrintInfo>,
    sheets: RefCell<Vec<Sheet>>,
}

define_class!(
    // SAFETY: it says which pages it has and draws them, which is how Apple wants printing to be done.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapPaper"]
    #[ivars = Paper]
    struct PaperView;

    unsafe impl NSObjectProtocol for PaperView {}

    impl PaperView {
        #[unsafe(method(isFlipped))]
        fn is_from_top(&self) -> bool {
            true
        }

        /// Asked again when the user chooses other paper.
        #[unsafe(method(knowsPageRange:))]
        unsafe fn page_range(&self, range: NSRangePointer) -> bool {
            let count = super::kit::guarded(1, || self.lay_out());
            if let Some(range) = range.as_mut() {
                *range = NSRange::new(1, count);
            }
            true
        }

        #[unsafe(method(rectForPage:))]
        fn page(&self, page: NSInteger) -> NSRect {
            let size = self.paper();
            CGRect::new(CGPoint::new(0.0, size.height * (page - 1) as f64), size)
        }

        #[unsafe(method(locationOfPrintRect:))]
        fn place_on_paper(&self, _: NSRect) -> NSPoint {
            CGPoint::ZERO
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, wanted: NSRect) {
            super::kit::guarded((), || self.draw_sheets(wanted));
        }
    }
);

/// Points in a hundredth of an inch.
const POINT: f64 = 0.72;

impl PaperView {
    /// macOS works with a copy of what it was given, and that has the paper that the user chooses.
    fn paper(&self) -> CGSize {
        NSPrintOperation::currentOperation(main_thread()).map_or_else(|| self.ivars().info.paperSize(), |work| work.printInfo().paperSize())
    }

    fn lay_out(&self) -> usize {
        let Paper { size, sheets, .. } = self.ivars();
        let paper = self.paper();
        let made = arrange(size.0, size.1, inside_margins((paper.width / POINT) as f32, (paper.height / POINT) as f32));
        let count = made.len().max(1);
        self.setFrameSize(CGSize::new(paper.width, paper.height * count as f64));
        sheets.replace(made);
        count
    }

    fn draw_sheets(&self, wanted: NSRect) {
        let Paper { picture, size, sheets, .. } = self.ivars();
        let height = self.paper().height;
        for (i, sheet) in sheets.borrow().iter().enumerate() {
            let top = height * i as f64;
            if top + height <= wanted.origin.y || top >= wanted.origin.y + wanted.size.height {
                continue;
            }
            let (from, rows) = (sheet.from.round(), sheet.rows.round().max(1.0));
            let part = CGRect::new(CGPoint::new(0.0, from.into()), CGSize::new(size.0.into(), rows.into()));
            let Some(part) = CGImage::with_image_in_rect(Some(picture), part) else { continue };
            let [x, y, w, h] = [sheet.place.x, sheet.place.y, sheet.place.w, sheet.place.h].map(|value| f64::from(value) * POINT);
            let image = super::kit::for_appkit(&part, size.0.into(), rows.into());
            let place = CGRect::new(CGPoint::new(x, top + y), CGSize::new(w, h));
            // SAFETY: without any hints.
            unsafe { image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(place, CGRect::ZERO, NSCompositingOperation::SourceOver, 1.0, true, None) };
        }
    }
}

/// What goes wrong after this macOS shows by itself, in the window of the printer.
pub fn print(owner: Handle, picture: Image, failed: Box<dyn FnOnce(String) + Send>) -> Result<bool, String> {
    drop(failed);
    let main = main_thread();
    let shared = NSPrintInfo::sharedPrintInfo();
    let info: Retained<NSPrintInfo> = objc2_foundation::NSCopying::copy(&*shared);
    info.setOrientation(if picture.width > picture.height { NSPaperOrientation::Landscape } else { NSPaperOrientation::Portrait });
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    let size = (picture.width, picture.height);
    let picture = whole(&picture).ok_or("macOS cannot print this picture.")?;
    let view = PaperView::alloc(main).set_ivars(Paper { picture, size, info: info.clone(), sheets: RefCell::default() });
    // SAFETY: how every view is made.
    let view: Retained<PaperView> = unsafe { msg_send![super(view), initWithFrame: CGRect::ZERO] };
    view.lay_out();
    let work = NSPrintOperation::printOperationWithView_printInfo(&view, &info);
    let panel = work.printPanel();
    panel.setOptions(panel.options() | NSPrintPanelOptions::ShowsPaperSize | NSPrintPanelOptions::ShowsOrientation);
    let mut is_printed = false;
    files::ask(owner, || {
        is_printed = work.runOperation();
        NSModalResponseOK
    });
    Ok(is_printed)
}

pub fn with(path: &Path, program: &Path) -> Result<(), String> {
    let file = url(path)?;
    let program = url(program)?;
    let how = NSWorkspaceOpenConfiguration::configuration();
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(&NSArray::from_retained_slice(&[file]), &program, &how, None);
    Ok(())
}

pub fn whole_path(path: &str) -> std::path::PathBuf {
    path.into()
}
