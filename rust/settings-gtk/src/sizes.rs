//! Numbers behind the windows.

use oddsnap_core::image::Image;
use oddsnap_core::preview_buttons::Slot;
use oddsnap_pages::SPOTS;
use std::ops::Range;

/// The size that the user wants for everything, as a whole percentage.
pub fn percent(scale: f64) -> i32 {
    (scale.clamp(0.8, 1.4) * 100.0).round() as i32
}

/// The place that is closest to where a button was let go, on a preview of this size.
pub fn nearest(x: f64, y: f64, preview: (i32, i32)) -> Slot {
    let far = |slot: Slot| {
        let (left, top) = slot.place(preview.0, preview.1);
        (x - f64::from(left) - 16.0).powi(2) + (y - f64::from(top) - 16.0).powi(2)
    };
    SPOTS.iter().map(|(slot, _)| *slot).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(Slot::TopLeft)
}

/// The place among the other rows for one that is dragged, with the pointer here. Each row is where it starts and its height.
pub fn drop_place(others: impl IntoIterator<Item = (f64, f64)>, y: f64) -> usize {
    others.into_iter().filter(|(top, height)| top + height / 2.0 < y).count()
}

/// How far a page scrolls in a second while a row is dragged. Faster close to an edge, and not at all away from it.
pub fn drag_scroll(y: f64, height: f64) -> f64 {
    const EDGE: f64 = 56.0;
    const FASTEST: f64 = 900.0;
    if y < EDGE {
        -FASTEST * ((EDGE - y) / EDGE).min(1.0)
    } else {
        FASTEST * ((y - height + EDGE) / EDGE).clamp(0.0, 1.0)
    }
}

/// The step that is closest to a value of a slider.
pub fn stepped(value: f64, min: i64, max: i64, step: i64) -> i64 {
    let step = step.max(1);
    let steps = ((value - min as f64) / step as f64).round() as i64;
    (min + steps * step).clamp(min, max)
}

/// The middle of a picture with these proportions, so it fills its place.
pub fn filling(image: &Image, width: f64, height: f64) -> Image {
    let (w, h) = (f64::from(image.width), f64::from(image.height));
    let share = (width / w).max(height / h);
    let size = |all: i32, wanted: f64| ((wanted / share).round() as i32).clamp(1, all);
    let (new_w, new_h) = (size(image.width, width), size(image.height, height));
    let (left, top) = ((image.width - new_w) / 2, (image.height - new_h) / 2);
    let row = |y: i32| {
        let start = (y * image.width + left) as usize;
        &image.pixels[start..start + new_w as usize]
    };
    Image { pixels: (top..top + new_h).flat_map(row).copied().collect(), width: new_w, height: new_h }
}

/// GTK counts characters, and `oddsnap_pages::put_tag` counts in UTF-16.
pub fn to_utf16(text: &str, characters: usize) -> usize {
    text.chars().take(characters).map(char::len_utf16).sum()
}

pub fn from_utf16(text: &str, place: usize) -> usize {
    let mut left = place;
    text.chars().take_while(|c| left.checked_sub(c.len_utf16()).map(|rest| left = rest).is_some()).count()
}

/// Where something is from the left, in a window that is read from right to left.
pub fn mirrored(x: f64, width: f64, all: f64, right_to_left: bool) -> f64 {
    if right_to_left { all - x - width } else { x }
}

/// The part of a list that can be seen, and half as much on both sides.
pub fn around(top: f64, height: f64, more: f64) -> Range<f64> {
    top - height * more..top + height * (1.0 + more)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_goes_to_the_closest_spot() {
        let preview = (320, 180);
        for (slot, _) in SPOTS {
            let (x, y) = slot.place(preview.0, preview.1);
            assert_eq!(nearest(f64::from(x) + 20.0, f64::from(y) + 12.0, preview), slot);
        }
        assert_eq!(nearest(-50.0, -50.0, preview), Slot::TopLeft);
        assert_eq!(nearest(900.0, 900.0, preview), Slot::BottomRight);
    }

    #[test]
    fn a_dragged_tool_finds_its_place_and_scrolls_at_the_edges() {
        let rows = [(0.0, 40.0), (40.0, 40.0), (120.0, 40.0)];
        assert_eq!([-5.0, 21.0, 100.0, 141.0].map(|y| drop_place(rows, y)), [0, 1, 2, 3]);
        assert_eq!([0.0, 28.0, 56.0, 200.0, 372.0, 999.0].map(|y| drag_scroll(y, 400.0)), [-900.0, -450.0, 0.0, 0.0, 450.0, 900.0]);
    }

    #[test]
    fn a_slider_only_stops_at_its_steps() {
        assert_eq!([0.0, 12.4, 12.6, 99.0, 200.0].map(|value| stepped(value, 0, 95, 5)), [0, 10, 15, 95, 95]);
        assert_eq!(stepped(83.0, 80, 140, 10), 80);
        assert_eq!(stepped(3.6, 0, 10, 0), 4);
    }

    #[test]
    fn a_picture_fills_its_place_from_the_middle() {
        let image = Image { pixels: (0..12).collect(), width: 4, height: 3 };
        let wide = filling(&image, 40.0, 10.0);
        assert_eq!((wide.width, wide.height, wide.pixels), (4, 1, vec![4, 5, 6, 7]));
        let high = filling(&image, 10.0, 30.0);
        assert_eq!((high.width, high.height, high.pixels), (1, 3, vec![1, 5, 9]));
        assert_eq!(filling(&image, 8.0, 6.0), image);
    }

    #[test]
    fn places_in_a_text_are_counted_both_ways() {
        let text = "a\u{1f600}b";
        assert_eq!([0, 1, 2, 3, 9].map(|n| to_utf16(text, n)), [0, 1, 3, 4, 4]);
        assert_eq!([0, 1, 3, 4, 9].map(|n| from_utf16(text, n)), [0, 1, 2, 3, 3]);
    }

    #[test]
    fn the_last_card_of_a_line_is_the_first_in_arabic() {
        assert_eq!(mirrored(0.0, 100.0, 320.0, true), 220.0);
        assert_eq!(mirrored(20.0, 100.0, 320.0, false), 20.0);
        assert_eq!(around(100.0, 40.0, 0.5), 80.0..160.0);
        assert_eq!((percent(1.25), percent(0.1), percent(9.0)), (125, 80, 140));
    }
}
