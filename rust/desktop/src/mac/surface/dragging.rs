//! Files that go to other programs, and files that come from them.

use super::super::events::{post, wait_until};
use super::super::kit::{app, for_appkit, point_from_appkit, space, url, urls, whole};
use super::view::View;
use super::{find, Own};
use crate::events::Handle;
use crate::surface::Input;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, ClassType};
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSURL};
use oddsnap_core::image::Image;
use std::path::{Path, PathBuf};

pub fn take_files(window: Handle) {
    if let Some(own) = find(window) {
        // SAFETY: a name that is always there.
        own.view.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
    }
}

/// Later: the program that gives them waits until this is over.
pub fn dropped(view: &View, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
    let files = files_in(&info.draggingPasteboard());
    if files.is_empty() {
        return false;
    }
    let window = view.handle();
    post(Box::new(move || {
        if let Some(own) = find(window) {
            own.tell(Input::Dropped(files));
        }
    }));
    true
}

pub fn files_in(board: &NSPasteboard) -> Vec<PathBuf> {
    // SAFETY: without options, and it only gives objects of this class.
    let found = unsafe { board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) };
    // SAFETY: as above.
    found.map_or(Vec::new(), |found| urls(&*unsafe { Retained::cast_unchecked::<NSArray<NSURL>>(found) }))
}

pub fn drag(window: Handle, file: &Path, picture: Option<&Image>) -> Result<bool, String> {
    let own = find(window).ok_or("The window is gone.")?;
    let file = url(file)?;
    let event = held_mouse(&own).ok_or("The mouse is not held.")?;
    let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*file));
    let at = own.view.convertPoint_fromView(event.locationInWindow(), None);
    let shown = picture.and_then(|picture| {
        let (w, h) = (space().length(picture.width), space().length(picture.height));
        Some((for_appkit(&*whole(picture)?, w, h), w, h))
    });
    match &shown {
        // SAFETY: an image is what it can show.
        Some((image, w, h)) => unsafe { item.setDraggingFrame_contents(CGRect::new(CGPoint::new(at.x - w / 2.0, at.y - h / 2.0), CGSize::new(*w, *h)), Some(image)) },
        // SAFETY: nothing to show is fine too, but the place may not be empty.
        None => unsafe { item.setDraggingFrame_contents(CGRect::new(at, CGSize::new(1.0, 1.0)), None) },
    }
    own.dragged.set(None);
    own.view.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&[item]), &event, ProtocolObject::from_ref(&*own.view));
    wait_until(&|| own.dragged.get().is_some() || find(window).is_none());
    own.lose_mouse();
    Ok(own.dragged.take() == Some(true))
}

/// macOS wants to know with which press this began. When something else happened since, it gets one that says the same.
fn held_mouse(own: &Own) -> Option<Retained<NSEvent>> {
    let now = app().currentEvent().filter(|event| matches!(event.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged));
    now.filter(|event| event.windowNumber() == own.window.windowNumber()).or_else(|| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDragged,
            own.window.mouseLocationOutsideOfEventStream(),
            NSEventModifierFlags(0),
            objc2_foundation::NSProcessInfo::processInfo().systemUptime(),
            own.window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
    })
}

/// The pointer while something is dragged, for whoever wants to know where it ended.
pub fn ended(own: &Own, at: CGPoint, operation: NSDragOperation) {
    own.mouse.last.set(Some(point_from_appkit(at)));
    own.dragged.set(Some(operation != NSDragOperation::None));
}
