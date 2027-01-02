//! The white flash of a capture. macOS gets all of it at once and shows it by itself, so it stays smooth while OddSnap is
//! busy with the picture. It ends see-through, however late the window is closed.

use super::super::kit::{main_thread, space, to_appkit, Timer};
use super::{above_everything, set_left_out, LEFT_OUT};
use super::super::kit::locked;
use objc2::rc::Retained;
use objc2::MainThreadOnly;
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{ns_string, NSArray, NSNumber};
use objc2_quartz_core::{kCAFillRuleEvenOdd, CAKeyframeAnimation, CALayer, CAMediaTiming, CAShapeLayer, CATransaction};
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::look::SURFACE_RADIUS;
use std::cell::RefCell;

/// Above everything. From this level on, windows are also not taken for something to capture.
const LEVEL: NSWindowLevel = 1000;
const STEPS: i32 = 11;
/// Until the window is closed after it.
const LATER: f64 = 50.0;

thread_local! {
    static SHOWN: RefCell<Vec<(Retained<NSWindow>, Timer)>> = const { RefCell::new(Vec::new()) };
}

pub fn flash(area: Rect, outline: Option<Vec<Point>>, is_window: bool, length: f64, level: fn(f64) -> f64) {
    let place = to_appkit(area);
    let main = main_thread();
    // SAFETY: it is made as Apple says, and lives as long as somebody holds it because it is not released when it closes.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), place, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false);
        window.setReleasedWhenClosed(false);
        window
    };
    window.setIgnoresMouseEvents(true);
    window.setOpaque(false);
    window.setHasShadow(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    above_everything(&window, LEVEL);
    set_left_out(&window, true);

    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let inside = CGRect::new(CGPoint::ZERO, place.size);
    let white = outline.filter(|points| points.len() > 2).map_or_else(|| block(is_window), |points| shape(&points, inside.size.height));
    white.setFrame(inside);
    white.setOpacity(0.0);
    if let Some(view) = window.contentView() {
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            layer.addSublayer(&white);
        }
    }
    window.orderFrontRegardless();
    let fade = CAKeyframeAnimation::animationWithKeyPath(Some(ns_string!("opacity")));
    let steps: Vec<_> = (0..=STEPS).map(|step| NSNumber::new_f64(level(length * f64::from(step) / f64::from(STEPS)))).collect();
    // SAFETY: numbers are what the opacity of a layer goes through.
    unsafe { fade.setValues(Some(NSArray::from_retained_slice(&steps).cast_unchecked())) };
    fade.setDuration(length / 1000.0);
    white.addAnimation_forKey(&fade, Some(ns_string!("flash")));
    CATransaction::commit();
    // Or it would only begin once OddSnap has nothing left to do.
    CATransaction::flush();

    let number = window.windowNumber();
    let end = Timer::new((length + LATER) as u32, false, move || close(number));
    SHOWN.with_borrow_mut(|shown| shown.push((window, end)));
}

fn close(number: isize) {
    let over = SHOWN.with_borrow_mut(|shown| {
        let at = shown.iter().position(|(window, _)| window.windowNumber() == number)?;
        Some(shown.remove(at))
    });
    if let Some((window, _)) = &over {
        window.close();
        locked(&LEFT_OUT).remove(&(number as u32));
    }
}

fn block(is_window: bool) -> Retained<CALayer> {
    let layer = CALayer::new();
    layer.setBackgroundColor(Some(&NSColor::whiteColor().CGColor()));
    if is_window {
        layer.setCornerRadius(SURFACE_RADIUS.into());
    }
    layer
}

fn shape(outline: &[Point], height: f64) -> Retained<CALayer> {
    let space = space();
    let path = CGMutablePath::new();
    for (i, point) in outline.iter().enumerate() {
        let (x, y) = (space.length(point.x), height - space.length(point.y));
        // SAFETY: without a transform.
        unsafe {
            if i == 0 {
                CGMutablePath::move_to_point(Some(&path), std::ptr::null(), x, y);
            } else {
                CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), x, y);
            }
        }
    }
    CGMutablePath::close_subpath(Some(&path));
    let shape = CAShapeLayer::new();
    shape.setFillColor(Some(&NSColor::whiteColor().CGColor()));
    // SAFETY: a name that is always there.
    shape.setFillRule(unsafe { kCAFillRuleEvenOdd });
    shape.setPath(Some(&path));
    Retained::into_super(shape)
}
