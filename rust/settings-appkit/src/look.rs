//! What the texts, pictures and controls of all windows have in common.

use crate::cards::{multiplied, Said};
use crate::outline::{steps, Step};
use crate::symbols;
use crate::views::{on_item, size_of};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObjectProtocol};
use objc2::{msg_send, sel, AnyThread, MainThreadMarker};
use objc2_app_kit::*;
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_foundation::{ns_string, NSData, NSInteger, NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString};
use oddsnap_core::image::Image;
use oddsnap_pages::{Icon, Picture, LOGO};

/// The size for everything of OddSnap, and whether the language is written from right to left.
#[derive(Clone, Copy)]
pub struct Look {
    pub here: MainThreadMarker,
    pub scale: f64,
    pub turn: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ink {
    First,
    Second,
    Danger,
    White,
}

impl Ink {
    pub fn color(self) -> Retained<NSColor> {
        match self {
            Self::First => NSColor::labelColor(),
            Self::Second => NSColor::secondaryLabelColor(),
            Self::Danger => NSColor::systemRedColor(),
            Self::White => NSColor::whiteColor(),
        }
    }
}

impl Look {
    pub fn font(self, size: f64, bold: bool) -> Retained<NSFont> {
        let size = size * self.scale;
        if bold { NSFont::boldSystemFontOfSize(size) } else { NSFont::systemFontOfSize(size) }
    }

    fn control_size(self) -> NSControlSize {
        match self.scale {
            scale if scale < 0.9 => NSControlSize::Small,
            scale if scale > 1.15 => NSControlSize::Large,
            _ => NSControlSize::Regular,
        }
    }

    pub fn direct(self, view: &NSView) {
        let way = if self.turn { NSUserInterfaceLayoutDirection::RightToLeft } else { NSUserInterfaceLayoutDirection::LeftToRight };
        view.setUserInterfaceLayoutDirection(way);
    }

    /// For every control with text in it.
    pub fn fit(self, control: &NSControl) {
        control.setControlSize(self.control_size());
        control.setFont(Some(&self.font(13.0, false)));
        self.direct(control);
    }

    /// Starts at the start of the line, whatever is written in it.
    pub fn align(self, control: &NSControl) {
        control.setAlignment(if self.turn { NSTextAlignment::Right } else { NSTextAlignment::Left });
        control.setBaseWritingDirection(if self.turn { NSWritingDirection::RightToLeft } else { NSWritingDirection::LeftToRight });
    }

    /// As many lines as it needs.
    pub fn label(self, text: &str, size: f64, bold: bool, ink: Ink) -> Retained<NSTextField> {
        let label = NSTextField::wrappingLabelWithString(&NSString::from_str(text), self.here);
        label.setSelectable(false);
        label.setFont(Some(&self.font(size, bold)));
        label.setTextColor(Some(&ink.color()));
        self.align(&label);
        label
    }

    /// One line, that ends with three dots when there is no room.
    pub fn line(self, text: &str, size: f64, bold: bool, ink: Ink) -> Retained<NSTextField> {
        let label = NSTextField::labelWithString(&NSString::from_str(text), self.here);
        label.setFont(Some(&self.font(size, bold)));
        label.setTextColor(Some(&ink.color()));
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        label.setAllowsExpansionToolTips(true);
        self.align(&label);
        label
    }

    pub fn button(self, title: &str) -> Retained<NSButton> {
        // SAFETY: it has no target yet.
        let button = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), None, None, self.here) };
        self.fit(&button);
        button
    }

    /// Only a picture. `name` is what a screen reader says.
    pub fn icon_button(self, symbol: &str, size: f64, name: &str) -> Retained<NSButton> {
        let button = self.button("");
        button.setImage(self.symbol(symbol, size).as_deref());
        button.setImagePosition(NSCellImagePosition::ImageOnly);
        button.setBordered(false);
        button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        button.setAccessibilityLabel(Some(&NSString::from_str(name)));
        button.setToolTip(Some(&NSString::from_str(name)));
        button
    }

    /// The one that Enter presses.
    pub fn make_main(self, button: &NSButton) {
        button.setKeyEquivalent(ns_string!("\r"));
        // Since macOS 26. Before it, the color of the bezel does the same.
        if button.respondsToSelector(sel!(setTintProminence:)) {
            const PRIMARY: NSInteger = 2;
            // SAFETY: it has this method, which takes a number.
            let _: () = unsafe { msg_send![button, setTintProminence: PRIMARY] };
        } else {
            button.setBezelColor(Some(&NSColor::controlAccentColor()));
        }
    }

    pub fn symbol(self, name: &str, size: f64) -> Option<Retained<NSImage>> {
        // SAFETY: the weight is one of the system.
        let weight = unsafe { NSFontWeightRegular };
        let look = NSImageSymbolConfiguration::configurationWithPointSize_weight(size * self.scale, weight);
        let one_shade = look.configurationByApplyingConfiguration(&NSImageSymbolConfiguration::configurationPreferringMonochrome());
        NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?.imageWithSymbolConfiguration(&one_shade)
    }

    /// For the start of a row, 20 wide and high.
    pub fn picture(self, icon: Icon) -> Retained<NSImageView> {
        match icon {
            Icon::Glyph(glyph) => self.image(self.symbol(symbols::of_glyph(glyph), 15.0).as_deref()),
            Icon::Drawing(parts) => {
                let parts: Vec<_> = parts.iter().map(|(color, outline)| (color.map(solid), *outline)).collect();
                self.image(Some(&drawn(parts, (16.0, 16.0), 20.0 * self.scale)))
            }
        }
    }

    pub fn image(self, image: Option<&NSImage>) -> Retained<NSImageView> {
        let view = NSImageView::new(self.here);
        view.setImage(image);
        view.setContentTintColor(Some(&NSColor::labelColor()));
        view.setImageScaling(NSImageScaling::ScaleProportionallyDown);
        // It says nothing that the text next to it does not.
        view.setAccessibilityElement(false);
        view
    }

    /// OddSnap without a tile around it.
    pub fn logo(self, width: f64) -> Retained<NSImageView> {
        let color = RcBlock::new(|look: std::ptr::NonNull<NSAppearance>| {
            // SAFETY: AppKit gives one that lives longer than this call.
            let color = if is_dark(unsafe { look.as_ref() }) { NSColor::whiteColor() } else { solid(0xFF0B_2FB8) };
            std::ptr::NonNull::new(Retained::autorelease_return(color)).expect("it is an object")
        });
        // SAFETY: the block gives back a color.
        let color = unsafe { NSColor::colorWithName_dynamicProvider(None, &color) };
        self.image(Some(&drawn(vec![(Some(color), LOGO)], (40.0, 35.0), width)))
    }

    /// The logo of a service.
    pub fn service(self, name: &str, width: f64) -> Option<Retained<NSImage>> {
        let read = |dark: bool| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(oddsnap_pages::logo(name, dark)?));
        let (light, dark) = (read(false)?, read(true)?);
        let draw = RcBlock::new(move |area: NSRect| {
            let logo = if is_dark(&NSAppearance::currentDrawingAppearance()) { &dark } else { &light };
            let size = logo.size();
            let scale = (area.size.width / size.width.max(1.0)).min(area.size.height / size.height.max(1.0));
            let (w, h) = (size.width * scale, size.height * scale);
            logo.drawInRect(NSRect::new(NSPoint::new((area.size.width - w) / 2.0, (area.size.height - h) / 2.0), NSSize::new(w, h)));
            Bool::YES
        });
        let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(width, width), false, &draw);
        // Some are other ones in the dark.
        image.setCacheMode(NSImageCacheMode::Never);
        Some(image)
    }

    /// Before a choice in a list.
    pub fn before_choice(self, picture: Picture) -> Option<Retained<NSImage>> {
        match picture {
            Picture::Logo(name) => self.service(name, 16.0 * self.scale),
            Picture::Icon(id) => self.symbol(symbols::of_id(id), 13.0),
        }
    }

    pub fn menu_item(self, title: &str, symbol: Option<&str>, is_enabled: bool, run: impl Fn() + 'static) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(self.here);
        item.setTitle(&NSString::from_str(title));
        item.setImage(symbol.and_then(|name| self.symbol(name, 13.0)).as_deref());
        item.setEnabled(is_enabled);
        on_item(&item, run);
        item
    }

    pub fn menu(self) -> Retained<NSMenu> {
        let menu = NSMenu::new(self.here);
        menu.setAutoenablesItems(false);
        menu.setUserInterfaceLayoutDirection(if self.turn {
            NSUserInterfaceLayoutDirection::RightToLeft
        } else {
            NSUserInterfaceLayoutDirection::LeftToRight
        });
        menu
    }

    /// One after another, with the texts as they are.
    pub fn choices<'a>(self, list: &NSPopUpButton, titles: impl Iterator<Item = &'a str>) {
        let menu = self.menu();
        for title in titles {
            // Not with the button itself: it removes another one with the same text.
            let item = NSMenuItem::new(self.here);
            item.setTitle(&NSString::from_str(title));
            menu.addItem(&item);
        }
        list.setMenu(Some(&menu));
    }
}

pub fn is_dark(look: &NSAppearance) -> bool {
    // SAFETY: the names are those of the system.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    look.bestMatchFromAppearancesWithNames(&objc2_foundation::NSArray::from_slice(&[light, dark])).is_some_and(|name| *name == *dark)
}

/// `None` follows the Mac.
pub fn set_dark(window: &NSWindow, dark: Option<bool>) {
    // SAFETY: the names are those of the system.
    let name = dark.map(|dark| unsafe { if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } });
    window.setAppearance(name.and_then(NSAppearance::appearanceNamed).as_deref());
}

pub fn solid(color: u32) -> Retained<NSColor> {
    let [b, g, r, a] = color.to_le_bytes().map(|part| f64::from(part) / 255.0);
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}

/// Filled outlines. Without a color, a part has the one of text.
fn drawn(parts: Vec<(Option<Retained<NSColor>>, &'static str)>, from: (f64, f64), width: f64) -> Retained<NSImage> {
    let scale = width / from.0;
    let draw = RcBlock::new(move |_: NSRect| {
        for (color, outline) in &parts {
            color.clone().unwrap_or_else(NSColor::labelColor).setFill();
            path(outline, scale).fill();
        }
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(width, from.1 * scale), true, &draw);
    // Its colors are other ones in the dark.
    image.setCacheMode(NSImageCacheMode::Never);
    image
}

fn path(outline: &str, scale: f64) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    let at = |x: f64, y: f64| NSPoint::new(x * scale, y * scale);
    for step in steps(outline).unwrap_or_default() {
        match step {
            Step::Move(x, y) => path.moveToPoint(at(x, y)),
            Step::Line(x, y) => path.lineToPoint(at(x, y)),
            Step::Close => path.closePath(),
        }
    }
    path
}

pub fn set_text(label: &NSTextField, text: &str) {
    let new = NSString::from_str(text);
    if *label.stringValue() != *new {
        label.setStringValue(&new);
    }
}

pub fn set_title(button: &NSButton, title: &str) {
    let new = NSString::from_str(title);
    if *button.title() != *new {
        button.setTitle(&new);
        color_danger(button);
    }
}

/// A button that deletes says so in red. The tint of a button is only for its picture, so its words get the color here.
/// Also called once it can be pressed or not.
pub fn color_danger(button: &NSButton) {
    if !button.hasDestructiveAction() {
        return;
    }
    let title = NSMutableAttributedString::from_attributed_nsstring(&button.attributedTitle());
    let color = if button.isEnabled() { NSColor::systemRedColor() } else { NSColor::disabledControlTextColor() };
    // SAFETY: a color is what this attribute has, and the title is as long as it says.
    unsafe { title.addAttribute_value_range(NSForegroundColorAttributeName, &color, NSRange::new(0, title.length())) };
    button.setAttributedTitle(&title);
}

/// How high a text is when it is this wide.
pub fn high(label: &NSTextField, width: f64) -> f64 {
    if label.stringValue().length() == 0 {
        return 0.0;
    }
    let room = NSRect::new(NSPoint::ZERO, NSSize::new(width.max(1.0), 100_000.0));
    label.cell().map_or(0.0, |cell| cell.cellSizeForBounds(room).height.ceil())
}

/// A list of choices is as wide as its longest text, but not wider than `most`.
pub fn list_size(list: &NSPopUpButton, most: f64) -> (f64, f64) {
    let (width, height) = size_of(list);
    (width.min(most), height)
}

pub fn say(view: &NSView, said: &Said) {
    let text = |text: &str| (!text.is_empty()).then(|| NSString::from_str(text));
    view.setToolTip(text(&said.tip).as_deref());
    view.setAccessibilityLabel(text(&said.name).as_deref());
    view.setAccessibilityHelp(text(&said.help).as_deref());
}

/// Tells a screen reader, without moving it.
pub fn announce(from: &NSWindow, text: &str) {
    use objc2_foundation::{NSDictionary, NSNumber};
    if text.is_empty() {
        return;
    }
    let (text, how) = (NSString::from_str(text), NSNumber::new_isize(NSAccessibilityPriorityLevel::Medium.0));
    // SAFETY: the names are those of the system, and each has a value of its kind.
    unsafe {
        let about = NSDictionary::<NSString, AnyObject>::from_slices(&[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey], &[&*text as &AnyObject, &*how]);
        NSAccessibilityPostNotificationWithUserInfo(from, NSAccessibilityAnnouncementRequestedNotification, Some(&about));
    }
}

pub fn bits(image: &Image) -> Option<CFRetained<CGImage>> {
    let (width, height) = (usize::try_from(image.width).ok()?, usize::try_from(image.height).ok()?);
    if width * height == 0 || image.pixels.len() < width * height {
        return None;
    }
    let bytes = CFData::from_bytes(&multiplied(&image.pixels));
    let (provider, space) = (CGDataProvider::with_cf_data(Some(&bytes))?, CGColorSpace::new_device_rgb()?);
    let order = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
    // SAFETY: there are four bytes for each pixel, which was checked.
    unsafe {
        CGImage::new(
            width, height, 8, 32, width * 4, Some(&space), order, Some(&provider), std::ptr::null(), true, CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
