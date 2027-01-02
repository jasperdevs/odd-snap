use super::kit::{area_of, space};
use super::rules::places::Area;
use super::surface;
use crate::events::{Handle, NO_WINDOW};
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption};
use oddsnap_core::capture::Window;
use oddsnap_core::geometry::{Point, Rect};
use std::ptr::NonNull;

/// A window of any program.
pub struct Found {
    pub handle: Handle,
    pub area: Rect,
    pub process: i32,
}

/// From the top one down.
pub fn found() -> Vec<Found> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else { return Vec::new() };
    // SAFETY: Apple says it is a list of dictionaries with texts as keys.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    list.iter().filter_map(|about| read(&about)).collect()
}

fn read(about: &CFDictionary<CFString, CFType>) -> Option<Found> {
    let get = |name: &'static str| about.get(&CFString::from_static_str(name));
    let number = |name: &'static str| get(name)?.downcast_ref::<CFNumber>()?.as_i64();
    let layer = number("kCGWindowLayer")?;
    // Not the menu bar with its symbols, the Dock, and what lies above everything.
    if layer < 0 || (20..=25).contains(&layer) || layer >= 1000 {
        return None;
    }
    if get("kCGWindowAlpha").and_then(|alpha| alpha.downcast_ref::<CFNumber>()?.as_f64()) == Some(0.0) {
        return None;
    }
    let bounds = get("kCGWindowBounds")?;
    let mut place = CGRect::ZERO;
    // SAFETY: the place for the answer is there.
    if !unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut place) } {
        return None;
    }
    Some(Found { handle: Handle(number("kCGWindowNumber")? as u64), area: space().pixels(area_of(place)), process: number("kCGWindowOwnerPID")? as i32 })
}

/// Too small to be something that a person sees.
const SPECK: i32 = 2;

fn is_ours(window: &Found) -> bool {
    window.process == std::process::id() as i32
}

/// Without those of OddSnap that no picture has, and without what cannot be seen.
fn seen(except: Handle) -> impl Iterator<Item = Found> {
    found().into_iter().filter(move |window| {
        window.handle != except && window.area.w > SPECK && window.area.h > SPECK && !surface::is_left_out(window.handle.0 as u32, is_ours(window))
    })
}

pub fn all(area: Rect, except: Handle) -> Vec<Window> {
    let inside = |window: Found| {
        let shown = window.area.intersect(area);
        let place = Rect::new(shown.x - area.x, shown.y - area.y, shown.w, shown.h);
        // Menus too: here nobody has to open one again for a picture of it.
        (!shown.is_empty()).then_some(Window { area: place, can_be_taken: true })
    };
    seen(except).filter_map(inside).collect()
}

pub fn at(area: Rect) -> Option<Handle> {
    seen(NO_WINDOW).find(|window| window.area == area).map(|window| window.handle)
}

pub fn in_front(except: Handle) -> Result<(Handle, Rect), &'static str> {
    const NONE: &str = "Couldn't find the active window. Focus a visible app window and try again.";
    const OWN: &str = "OddSnap cannot capture its own capture controls. Focus another visible window and try again.";
    const NOT_THIS: &str = "The active window is not a regular capturable window. Focus a visible app window or use region capture.";
    let process = NSWorkspace::sharedWorkspace().frontmostApplication().ok_or(NONE)?.processIdentifier();
    let window = found().into_iter().find(|window| window.process == process && window.handle != except).ok_or(NONE)?;
    if surface::is_left_out(window.handle.0 as u32, is_ours(&window)) {
        return Err(OWN);
    }
    if window.area.w <= 1 || window.area.h <= 1 {
        return Err(NOT_THIS);
    }
    Ok((window.handle, window.area))
}

const PATIENCE: f32 = 0.3;
const DEEPEST: usize = 40;

pub fn parts_around(window: Handle, at: Point) -> Vec<Rect> {
    // SAFETY: only a question. Without it nothing below would be answered.
    if !unsafe { AXIsProcessTrusted() } {
        return Vec::new();
    }
    let Some(found) = found().into_iter().find(|found| found.handle == window) else { return Vec::new() };
    let space = space();
    let (x, y) = (space.length(at.x) as f32, space.length(at.y) as f32);
    // SAFETY: a plain question to a program, which may be slow to answer.
    let mut element = unsafe {
        let program = AXUIElement::new_application(found.process);
        program.set_messaging_timeout(PATIENCE);
        let mut element = std::ptr::null();
        let answer = program.copy_element_at_position(x, y, NonNull::from(&mut element));
        if answer != AXError::Success {
            return Vec::new();
        }
        NonNull::new(element.cast_mut()).map(|element| CFRetained::from_raw(element))
    };
    let mut parts = Vec::new();
    for _ in 0..DEEPEST {
        let Some(part) = element else { break };
        parts.extend(place_of(&part).filter(|area| !area.is_empty()));
        element = ask(&part, "AXParent").and_then(|parent| parent.downcast::<AXUIElement>().ok());
    }
    parts.reverse();
    parts
}

fn ask(element: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut value = std::ptr::null();
    // SAFETY: what it gives belongs to who asked.
    unsafe {
        let answer = element.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut value));
        NonNull::new(value.cast_mut()).filter(|_| answer == AXError::Success).map(|value| CFRetained::from_raw(value))
    }
}

fn place_of(element: &AXUIElement) -> Option<Rect> {
    let (at, size) = (ask(element, "AXPosition")?, ask(element, "AXSize")?);
    let (mut corner, mut extent) = (CGPoint::ZERO, CGSize::ZERO);
    // SAFETY: each has the type that its place is for, or macOS says no.
    let is_known = unsafe {
        at.downcast_ref::<AXValue>()?.value(AXValueType::CGPoint, NonNull::from(&mut corner).cast())
            && size.downcast_ref::<AXValue>()?.value(AXValueType::CGSize, NonNull::from(&mut extent).cast())
    };
    is_known.then(|| space().pixels(Area { x: corner.x, y: corner.y, w: extent.width, h: extent.height }))
}

pub fn activate(window: Handle) {
    if surface::is_own(window) {
        return surface::activate(window);
    }
    let Some(found) = found().into_iter().find(|found| found.handle == window) else { return };
    if let Some(program) = NSRunningApplication::runningApplicationWithProcessIdentifier(found.process) {
        program.activateWithOptions(NSApplicationActivationOptions(0));
    }
}
