//! The picture of the sound for captures, in the button that plays it.

use crate::bindings::*;
use crate::window::Window;
use crate::xaml::{find, load};
use std::fmt::Write;
use windows_core::Result;

pub const FRAME: usize = 0x63;
const FRAME_MS: u32 = 15;
const TALLEST: i32 = 20;

/// Empty, `draw` puts the bars in it.
pub fn write() -> String {
    format!("<Grid x:Name=\"wave\" Height=\"{TALLEST}\" Margin=\"8,0,0,0\" FlowDirection=\"LeftToRight\"/>")
}

fn bars(bars: &[(f64, f64)]) -> String {
    let mut text = String::from("<StackPanel Orientation=\"Horizontal\" Spacing=\"2\">");
    for (height, heard) in bars {
        let bar = |colour: &str, opacity: f64| {
            format!("<Rectangle Width=\"2\" Height=\"{height:.2}\" RadiusX=\"1\" RadiusY=\"1\" Fill=\"{{ThemeResource {colour}}}\" Opacity=\"{opacity:.2}\"/>")
        };
        write!(text, "<Grid>{}{}</Grid>", bar("TextSecond", 1.0), bar("Accent", *heard)).unwrap();
    }
    text + "</StackPanel>"
}

impl Window {
    /// Again and again while it moves.
    pub fn draw_wave(&self) -> Result<()> {
        let page = self.built.borrow().get(&self.page.get()).cloned();
        let Some(place) = page.and_then(|page| find::<Panel>(&page, "wave").ok()) else { return Ok(()) };
        let Some((all, moves)) = self.start.app.wave() else { return Ok(()) };
        let new = bars(&all);
        if *self.wave.borrow() != new || place.Children()?.Size()? == 0 {
            place.Children()?.Clear()?;
            place.Children()?.Append(&load::<UIElement>(&new)?)?;
            self.wave.replace(new);
        }
        if moves {
            self.set_timer(FRAME, FRAME_MS);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{tests::check, whole};

    #[test]
    fn bars_are_good_xaml() {
        check(&whole(&write()));
        check(&whole(&bars(&[(2.0, 0.0), (20.0, 1.0)])));
    }
}
