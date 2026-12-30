//! What libadwaita has no style for.

use std::fmt::Write;

const OWN: &str = "
.oddsnap-badge { padding: 1px 6px; border-radius: 6px; background: alpha(currentColor, .1); font-size: .82em; }
.oddsnap-found { background: alpha(@accent_bg_color, .25); transition: background 300ms; }
.oddsnap-preview { background: alpha(currentColor, .08); border: 1px solid alpha(currentColor, .15); border-radius: 8px; }
.oddsnap-spot { min-width: 30px; min-height: 30px; padding: 0; }
.oddsnap-picked { outline: 2px solid @accent_bg_color; outline-offset: -1px; }
.oddsnap-drop { background: alpha(@accent_bg_color, .15); border-radius: 8px; }
.oddsnap-tool-above { box-shadow: inset 0 2px @accent_bg_color; }
.oddsnap-tool-below { box-shadow: inset 0 -2px @accent_bg_color; }
.oddsnap-text { border-radius: 6px; background: alpha(currentColor, .08); }
.oddsnap-text textview, .oddsnap-text textview text { background: transparent; }
.oddsnap-corner { border-radius: 12px; }
.oddsnap-step { padding: 8px 12px; }
.oddsnap-number { min-width: 24px; min-height: 24px; border-radius: 12px; font-size: .82em; font-weight: bold;
  background: alpha(currentColor, .12); }
.oddsnap-marked .oddsnap-number { background: @accent_bg_color; color: @accent_fg_color; }
.oddsnap-marked { background: alpha(currentColor, .07); }
.oddsnap-capture { border-radius: 8px; background: @card_bg_color; color: @card_fg_color;
  box-shadow: 0 0 0 1px alpha(currentColor, .12); }
.oddsnap-capture:hover { background: mix(@card_bg_color, currentColor, .05); }
.oddsnap-capture:focus-visible { outline: 2px solid @accent_color; outline-offset: 1px; }
.oddsnap-capture .oddsnap-shown { background: alpha(currentColor, .06); }
.oddsnap-chosen { box-shadow: 0 0 0 2px @accent_bg_color; }
.oddsnap-mark { min-width: 20px; min-height: 20px; border-radius: 10px; color: transparent; background: rgba(28, 28, 28, .6);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, .9); }
.oddsnap-mark.oddsnap-on { color: @accent_fg_color; background: @accent_bg_color; }
.oddsnap-sign { padding: 1px 6px; border-radius: 4px; color: white; background: rgba(0, 0, 0, .7); }
.oddsnap-play { min-width: 36px; min-height: 36px; border-radius: 18px; color: white; background: rgba(0, 0, 0, .6); }
.oddsnap-no-drop { border-radius: 10px; color: white; background: #c01c28; }
.oddsnap-code { font-family: monospace; }
";

/// Menus and tips on a screen without see-through windows.
#[cfg(target_os = "linux")]
pub const FLAT: &str = "
popover > contents, popover.menu > contents { margin: 0; border-radius: 0; box-shadow: none; border: 1px solid @borders; }
popover > arrow { background: none; border: none; min-width: 0; min-height: 0; }
tooltip, tooltip.background { margin: 0; border-radius: 0; box-shadow: none; }
";

/// The class that makes the texts in a window larger or smaller.
pub fn size_class(percent: i32) -> String {
    format!("oddsnap-size-{percent}")
}

/// Classes of libadwaita whose texts have a size of their own, in points, whatever the size of the window is.
const FIXED: [(&str, i32); 5] = [("title-1", 20), ("title-2", 15), ("title-4", 13), ("heading", 11), ("caption", 9)];

pub fn css() -> String {
    let mut css = OWN.to_owned();
    for percent in 80..=140 {
        let (class, size) = (size_class(percent), |normal: i32| f64::from(normal * percent) / 100.0);
        // The places of the captures are counted in pixels, so their texts are too.
        write!(
            css,
            "window.{class} {{ font-size: {percent}%; }}\n.{class} .oddsnap-capture {{ font-size: {}px; }}\n\
             .{class} .oddsnap-capture .oddsnap-line {{ font-size: {}px; }}\n",
            size(14),
            size(12)
        )
        .unwrap();
        for (text, points) in FIXED {
            writeln!(css, "window.{class} .{text} {{ font-size: {}pt; }}", size(points)).unwrap();
        }
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_has_its_style() {
        let css = css();
        assert_eq!(css.matches('{').count(), css.matches('}').count());
        for percent in [80, 100, 125, 140] {
            assert!(css.contains(&format!("window.{} {{", size_class(percent))));
        }
        assert!(css.contains("font-size: 17.5px"));
        assert!(css.contains("window.oddsnap-size-140 .caption { font-size: 12.6pt; }"));
    }
}
