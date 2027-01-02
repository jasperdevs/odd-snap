//! Apple's own icons, where it has one for what OddSnap shows. The others are those of OddSnap.

use super::kit::{draw_in, for_appkit, part_of, srgb, Alpha};
use super::rules::symbols::name_of;
use objc2::rc::{autoreleasepool, Retained};
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use oddsnap_core::geometry::Rect;
use oddsnap_core::icons;

/// How large the text is that a symbol belongs to, for one that fills its square about as much as an icon of OddSnap.
const SHARE: f64 = 0.8;

fn symbol(icon: &str, filled: bool, points: f64) -> Option<Retained<NSImage>> {
    let name = name_of(icon)?;
    let find = |name: &str| NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None);
    let image = filled.then(|| find(&format!("{name}.fill"))).flatten().or_else(|| find(name))?;
    // SAFETY: a number that is always there.
    let how = NSImageSymbolConfiguration::configurationWithPointSize_weight(points, unsafe { NSFontWeightRegular });
    // In one shade. Otherwise some of them are filled with a second one.
    let one = NSImageSymbolConfiguration::configurationPreferringMonochrome();
    image.imageWithSymbolConfiguration(&how.configurationByApplyingConfiguration(&one))
}

/// For `oddsnap_core::icons`. From any thread.
pub fn cover(icon: &str, filled: bool, size: i32) -> Option<Vec<u8>> {
    autoreleasepool(|_| {
        let image = symbol(icon, filled, f64::from(size) * SHARE)?;
        let (own, room) = (image.size(), f64::from(size));
        let share = (room / own.width.max(own.height)).min(1.0);
        let (w, h) = (own.width * share, own.height * share);
        let mut pixels = vec![0; (size * size) as usize];
        let done = draw_in(&mut pixels, (size, size), srgb().as_deref(), |context| {
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&NSGraphicsContext::graphicsContextWithCGContext_flipped(context, false)));
            let place = CGRect::new(CGPoint::new((room - w) / 2.0, (room - h) / 2.0), CGSize::new(w, h));
            let draw = block2::RcBlock::new(move || image.drawInRect(place));
            // Some are drawn the other way round for a dark window, which only the color of the icon should do here.
            match super::surface::appearance(false) {
                Some(light) => light.performAsCurrentDrawingAppearance(&draw),
                None => draw.call(()),
            }
            NSGraphicsContext::restoreGraphicsState_class();
        });
        done.then(|| pixels.into_iter().map(|pixel| (pixel >> 24) as u8).collect())
    })
}

/// For menus and buttons of macOS, which give it their own color.
pub fn for_menu(icon: &str) -> Option<Retained<NSImage>> {
    const POINTS: f64 = 13.0;
    const SIDE: i32 = 32;
    let image = symbol(icon, false, POINTS).or_else(|| {
        let mask = icons::render(icons::outline(icon, false)?, SIDE as usize);
        let pixels: Vec<u32> = mask.into_iter().map(|cover| u32::from(cover) << 24).collect();
        Some(for_appkit(&*part_of(&pixels, SIDE, Rect::new(0, 0, SIDE, SIDE), Alpha::Plain, srgb().as_deref())?, 16.0, 16.0))
    })?;
    image.setTemplate(true);
    Some(image)
}
