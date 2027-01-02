//! What a turn of the wheel does. These controls always move by 48 pixels, however many lines the user chose in Windows,
//! which is half of what other programs do and feels slow on a long page.

use crate::bindings::*;
use crate::motion;
use crate::xaml::reported;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows_core::{Interface, Ref, Result};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWHEELSCROLLLINES, WHEEL_DELTA};

/// What is in the `ScrollViewer` of a page, and of the captures. It is there also between the things on it.
pub const AREAS: [&str; 2] = ["area", "h_area"];
const LINE: f64 = 32.0;
/// Longer than one move takes.
const STILL_MOVES: Duration = Duration::from_millis(400);

thread_local! {
    /// Where the page is going, and since when. A turn that comes before it is there adds up.
    static GOING: Cell<Option<(f64, Instant)>> = const { Cell::new(None) };
}

/// For one whole step of the wheel. Windows can also be told to go one screen at a time.
fn step(lines: u32, view: f64) -> f64 {
    if lines == u32::MAX { view } else { (f64::from(lines) * LINE).min(view) }
}

fn lines() -> u32 {
    let mut lines = 3u32;
    // SAFETY: Windows writes one number.
    unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
    lines
}

pub fn listen(page: &FrameworkElement) -> Result<()> {
    for area in AREAS {
        // Most pages have only one.
        let Ok(area) = page.FindName(&area.into()).and_then(|area| area.cast::<UIElement>()) else { continue };
        area.PointerWheelChanged(&PointerEventHandler::new(|area, turned: Ref<PointerRoutedEventArgs>| {
            reported(turned_over(&area.ok()?.cast()?, turned.ok()?));
            Ok(())
        }))?;
    }
    Ok(())
}

fn turned_over(area: &FrameworkElement, turned: &PointerRoutedEventArgs) -> Result<()> {
    let how = turned.GetCurrentPoint(None)?.Properties()?;
    if how.IsHorizontalMouseWheel()? {
        return Ok(());
    }
    if turn(&area.Parent()?.cast()?, how.MouseWheelDelta()?)? { turned.SetHandled(true) } else { Ok(()) }
}

/// False when it cannot go any further.
fn turn(viewer: &ScrollViewer, by: i32) -> Result<bool> {
    let (now, end) = (viewer.VerticalOffset()?, viewer.ScrollableHeight()?);
    let from = GOING.get().filter(|(_, since)| since.elapsed() < STILL_MOVES).map_or(now, |(to, _)| to);
    let to = (from - f64::from(by) / f64::from(WHEEL_DELTA) * step(lines(), viewer.ViewportHeight()?)).clamp(0.0, end);
    if to == now && from == now {
        return Ok(false);
    }
    GOING.set(Some((to, Instant::now())));
    // Fine wheels tell about small parts of a step so often that it is smooth without help.
    let at_once = motion::is_off() || by.unsigned_abs() < WHEEL_DELTA;
    let to = PropertyValue::CreateDouble(to)?.cast::<IReference<f64>>()?;
    viewer.ChangeViewWithOptionalAnimation(None, &to, None, at_once)?;
    Ok(true)
}

fn viewer() -> Option<ScrollViewer> {
    let window = crate::window::current()?;
    let page = window.built.borrow().get(&window.page.get()).cloned()?;
    let area = AREAS.iter().rev().find_map(|area| page.FindName(&(*area).into()).ok())?;
    area.cast::<FrameworkElement>().ok()?.Parent().ok()?.cast().ok()
}

/// Turns the wheel over the page that is open, for tests.
pub fn turn_page(by: i32) -> bool {
    viewer().is_some_and(|viewer| turn(&viewer, by) == Ok(true))
}

/// Where the page that is open is now, for tests.
pub fn offset() -> f64 {
    viewer().and_then(|viewer| viewer.VerticalOffset().ok()).unwrap_or(-1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_far_as_the_user_chose_in_windows() {
        assert_eq!([step(3, 700.0), step(1, 700.0), step(0, 700.0), step(u32::MAX, 700.0), step(100, 700.0)], [96.0, 32.0, 0.0, 700.0, 700.0]);
    }
}
