//! Where a tool or a button goes that was dragged.

use oddsnap_core::preview_buttons::Slot;
use oddsnap_pages::{List, Values, SPOTS};

/// The preview in the picture, in the same proportions as a real one.
pub const PREVIEW: (i32, i32) = (320, 180);

/// The place that is closest to where a button was let go.
pub fn nearest(x: f64, y: f64) -> Slot {
    let far = |slot: Slot| {
        let (left, top) = slot.place(PREVIEW.0, PREVIEW.1);
        (x - f64::from(left) - 16.0).powi(2) + (y - f64::from(top) - 16.0).powi(2)
    };
    SPOTS.iter().map(|(slot, _)| *slot).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(Slot::TopLeft)
}

/// `before` is the place in the list it was let go over, as the list was before. False when nothing is different.
pub fn drop_tool(values: &mut Values, id: &str, list: List, before: usize) -> bool {
    let old = values.toolbar();
    let into = match list {
        List::ToolbarTools => &old.0,
        List::MoreTools => &old.1,
        _ => return false,
    };
    let at = into.iter().take(before).filter(|other| **other != id).count();
    values.place_tool(id, list == List::ToolbarTools, at);
    values.toolbar() != old
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_pages::Usual;

    #[test]
    fn a_button_goes_to_the_nearest_place() {
        assert_eq!([nearest(0.0, 0.0), nearest(170.0, 200.0), nearest(319.0, 60.0)], [Slot::TopLeft, Slot::BottomCenter, Slot::TopRight]);
    }

    #[test]
    fn a_tool_goes_where_it_is_let_go() {
        let mut values = Values::new(Usual { folder: Default::default(), portable: false });
        values.set_toolbar(&["select", "rect", "ocr", "arrow"], &["blur", "text"]);
        let start = |values: &Values| {
            let (toolbar, more) = values.toolbar();
            (toolbar.join(" "), more[..3.min(more.len())].join(" "))
        };
        assert!(drop_tool(&mut values, "rect", List::ToolbarTools, 4));
        assert_eq!(start(&values).0, "select ocr arrow rect");
        assert!(drop_tool(&mut values, "rect", List::ToolbarTools, 0));
        assert_eq!(start(&values).0, "select rect ocr arrow");
        // On either side of itself nothing is different.
        assert!(!drop_tool(&mut values, "ocr", List::ToolbarTools, 2) && !drop_tool(&mut values, "ocr", List::ToolbarTools, 3));
        assert!(drop_tool(&mut values, "ocr", List::MoreTools, 1));
        assert_eq!(start(&values), ("select rect arrow".into(), "blur ocr text".into()));
        assert!(!drop_tool(&mut values, "select", List::MoreTools, 0) && !drop_tool(&mut values, "gone", List::MoreTools, 0));
        assert!(!drop_tool(&mut values, "rect", List::OtherShortcuts, 0));
    }
}
