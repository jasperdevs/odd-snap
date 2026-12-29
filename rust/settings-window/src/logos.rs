//! The logos in lists and before the parts about a service. The text of a page cannot have pictures in it.

use crate::bindings::*;
use crate::history::picture;
use crate::page::own_picture;
use crate::xaml::find;
use oddsnap_core::image::Image as Drawn;
use oddsnap_pages::{logo, Picture};
use oddsnap_pictures::{open, smaller};
use std::fmt::Write;
use windows_core::{Interface, Result};

/// Sharp enough for the largest scale of Windows.
const LONGEST: i32 = 64;

fn drawn(name: &str, dark: bool) -> Option<Drawn> {
    let image = open::read(logo(name, dark)?).ok()?;
    Some(smaller::with_longest_side(&image, LONGEST).unwrap_or(image))
}

pub fn fill(root: &FrameworkElement, name: &str, logo: &str, dark: bool) -> Result<()> {
    let Some(image) = drawn(logo, dark) else { return Ok(()) };
    find::<Image>(root, name)?.SetSource(&picture(&image)?.cast::<ImageSource>()?)
}

/// `fill` puts the logo in it.
pub fn place(name: &str, size: i32) -> String {
    format!("<Image x:Name=\"{name}\" Width=\"{size}\" Height=\"{size}\" AutomationProperties.AccessibilityView=\"Raw\"/>")
}

/// A choice with its picture before it. The label is already quoted.
pub fn choice(name: &str, picture: Picture, label: &str) -> String {
    let before = match picture {
        Picture::Logo(_) => place(name, 16),
        Picture::Icon(id) => own_picture(id, 16),
    };
    let mut text = String::new();
    write!(
        text,
        "<ComboBoxItem AutomationProperties.Name=\"{label}\"><StackPanel Orientation=\"Horizontal\" Spacing=\"8\">{before}\
         <TextBlock Style=\"{{StaticResource Text}}\" TextWrapping=\"NoWrap\" Text=\"{label}\"/></StackPanel></ComboBoxItem>"
    )
    .unwrap();
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logos_are_read_and_made_small() {
        let image = drawn("github_sq.png", true).unwrap();
        assert!(image.width.max(image.height) <= LONGEST && image.pixels.iter().any(|pixel| pixel >> 24 != 0));
        assert!(drawn("nothing.png", true).is_none());
    }
}
