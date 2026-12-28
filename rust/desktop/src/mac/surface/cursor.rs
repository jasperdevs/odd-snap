//! What the pointer looks like.

use super::super::kit::{for_appkit, part_of, srgb, Alpha};
use super::super::rules::drawn::turn_cursor;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{msg_send, sel, AnyThread, ClassType};
use objc2_app_kit::{NSCursor, NSCursorFrameResizeDirections, NSCursorFrameResizePosition};
use objc2_core_foundation::CGPoint;
use oddsnap_core::geometry::Rect;
use oddsnap_editor::Cursor;

pub fn of(cursor: Option<Cursor>) -> Retained<NSCursor> {
    let Some(cursor) = cursor else { return drawn(&[0], 1, 1) };
    match cursor {
        Cursor::Arrow => NSCursor::arrowCursor(),
        Cursor::Hand => NSCursor::pointingHandCursor(),
        Cursor::Cross => NSCursor::crosshairCursor(),
        Cursor::Text => NSCursor::IBeamCursor(),
        Cursor::Move => NSCursor::openHandCursor(),
        // Twice as many pixels as points, so it is sharp.
        Cursor::Turn => drawn(&turn_cursor(56), 56, 2),
        Cursor::Sideways => sized(NSCursorFrameResizePosition::Right, sel!(resizeLeftRightCursor)),
        Cursor::UpAndDown => sized(NSCursorFrameResizePosition::Top, sel!(resizeUpDownCursor)),
        Cursor::Falling => sized(NSCursorFrameResizePosition::BottomRight, sel!(_windowResizeNorthWestSouthEastCursor)),
        Cursor::Rising => sized(NSCursorFrameResizePosition::BottomLeft, sel!(_windowResizeNorthEastSouthWestCursor)),
    }
}

/// `before` is what it was called before macOS 15. Apple never told anyone about those from corner to corner.
fn sized(position: NSCursorFrameResizePosition, before: Sel) -> Retained<NSCursor> {
    let class = NSCursor::class();
    if class.metaclass().responds_to(sel!(frameResizeCursorFromPosition:inDirections:)) {
        return NSCursor::frameResizeCursorFromPosition_inDirections(position, NSCursorFrameResizeDirections::All);
    }
    if class.metaclass().responds_to(before) {
        // SAFETY: the class has it, and all of these give a cursor and take nothing.
        let cursor: Option<Retained<NSCursor>> = unsafe { msg_send![class, performSelector: before] };
        if let Some(cursor) = cursor {
            return cursor;
        }
    }
    NSCursor::arrowCursor()
}

fn drawn(pixels: &[u32], side: i32, density: i32) -> Retained<NSCursor> {
    let Some(picture) = part_of(pixels, side, Rect::new(0, 0, side, side), Alpha::Plain, srgb().as_deref()) else { return NSCursor::arrowCursor() };
    let points = f64::from(side) / f64::from(density);
    let image = for_appkit(&picture, points, points);
    NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &image, CGPoint::new(points / 2.0, points / 2.0))
}
