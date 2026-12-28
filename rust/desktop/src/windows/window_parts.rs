//! What a program tells screen readers about its window: panes, lists and buttons, for a capture of one of them.

use oddsnap_core::geometry::{Point, Rect};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::*;

/// Some programs are slow. What was found by then has to do.
const LONGEST: Duration = Duration::from_millis(600);
const DEEPEST: usize = 40;

/// Around a point of the screen, the largest first. Takes a while, so it needs a thread of its own.
pub fn around(window: windows_sys::Win32::Foundation::HWND, at: Point) -> Vec<Rect> {
    // SAFETY: COM is closed after everything that belongs to it.
    unsafe {
        let opened = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        // A window that closed, or one of a program with more rights, tells nothing.
        let found = Finder::new(at).and_then(|finder| finder.inside(&finder.automation.ElementFromHandle(HWND(window))?, 0)).unwrap_or_default();
        if opened {
            CoUninitialize();
        }
        found
    }
}

struct Finder {
    automation: IUIAutomation,
    everything: IUIAutomationCondition,
    /// Gets the places along with the list, which is much faster than asking for each.
    places: IUIAutomationCacheRequest,
    at: Point,
    until: Instant,
}

impl Finder {
    unsafe fn new(at: Point) -> Result<Self> {
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let places = automation.CreateCacheRequest()?;
        places.SetTreeFilter(&automation.ControlViewCondition()?)?;
        places.AddProperty(UIA_BoundingRectanglePropertyId)?;
        Ok(Self { everything: automation.CreateTrueCondition()?, automation, places, at, until: Instant::now() + LONGEST })
    }

    unsafe fn inside(&self, element: &IUIAutomationElement, depth: usize) -> Result<Vec<Rect>> {
        if depth >= DEEPEST || Instant::now() >= self.until {
            return Ok(Vec::new());
        }
        let children = element.FindAllBuildCache(TreeScope_Children, &self.everything, &self.places)?;
        let mut around = Vec::new();
        for i in 0..children.Length()? {
            let child = children.GetElement(i)?;
            let r = child.CachedBoundingRectangle()?;
            let area = Rect::edges(r.left, r.top, r.right, r.bottom);
            if area.contains(self.at) {
                around.push((child, area));
            }
        }
        // They can lie on top of each other, and the smallest is meant. Of several with the same size, like the page and
        // the frame of a browser, only one has what is in it.
        around.sort_by_key(|(_, area)| i64::from(area.w) * i64::from(area.h));
        let Some(smallest) = around.first().map(|(_, area)| *area) else { return Ok(Vec::new()) };
        let mut best = Vec::new();
        for (child, area) in around.iter().filter(|(_, area)| *area == smallest).take(4) {
            let mut found = vec![*area];
            found.extend(self.inside(child, depth + 1).unwrap_or_default());
            if found.len() > best.len() {
                best = found;
            }
        }
        Ok(best)
    }
}
