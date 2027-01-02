//! One card of the History page. AppKit uses it again for another capture when it leaves the view.

use crate::cards::{Button, Card, Look as Shows, Said};
use crate::history::{with_history, Does};
use crate::later::{guarded, later};
use crate::look::{high, say, set_text, set_title, solid, Ink, Look};
use crate::places::Area;
use crate::views::{as_view, drag, is_drag, on_act, put, size_of};
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSBundle, NSObject, NSPoint, NSRect, NSSize, NSString, NSURL};
use objc2_quartz_core::{kCAGravityResizeAspect, kCAGravityResizeAspectFill};
use std::cell::{Cell, OnceCell, RefCell};

/// The names under which AppKit keeps cards to use them again: a card stays what it is.
pub const KINDS: [&str; 5] = ["day", "file", "text", "color", "code"];

pub fn kind_of(card: &Card) -> &'static str {
    match card.look {
        Shows::Day(_) => KINDS[0],
        Shows::File { .. } => KINDS[1],
        Shows::Text { .. } => KINDS[2],
        Shows::Color { .. } => KINDS[3],
        Shows::Code { .. } => KINDS[4],
    }
}

/// The logo of a provider.
const LOGO: f64 = 16.0;

/// White on a dark ground, over a picture.
struct Sign {
    ground: Retained<NSBox>,
    label: Retained<NSTextField>,
}

/// Everything a card can have. Each kind only makes what it needs.
struct Parts {
    look: Look,
    back: Option<Retained<NSBox>>,
    /// A thumbnail or a code.
    picture: Option<Retained<NSView>>,
    waits: Option<Retained<NSImageView>>,
    plays: Option<Retained<NSImageView>>,
    mark: Option<Sign>,
    provider: Option<Sign>,
    /// Of the provider, in place of its letters.
    logo: Option<Retained<NSImageView>>,
    swatch: Option<Retained<NSBox>>,
    title: Retained<NSTextField>,
    lines: Vec<Retained<NSTextField>>,
    more: Option<Retained<NSButton>>,
    open: Option<Retained<NSButton>>,
    copy: Option<Retained<NSButton>>,
    /// While captures are selected.
    chosen: Option<Retained<NSImageView>>,
    ring: Option<Retained<NSBox>>,
}

#[derive(Default)]
pub struct ViewParts {
    parts: OnceCell<Parts>,
    card: RefCell<Option<Card>>,
    high: Cell<f64>,
    selecting: Cell<bool>,
    /// The keys are for this one.
    is_current: Cell<bool>,
    /// Has no picture yet.
    is_waiting: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ViewParts]
    pub struct CardView;

    impl CardView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: the same method of NSView.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.setNeedsLayout(true);
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: the same method of NSView.
            let _: () = unsafe { msg_send![super(self), layout] };
            guarded(|| self.place());
        }

        /// The texts and pictures on it are the card, only its buttons are not.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, at: NSPoint) -> Option<Retained<NSView>> {
            // SAFETY: the same method of NSView.
            let hit: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: at] };
            hit.map(|hit| if hit.downcast_ref::<NSButton>().is_some() { hit } else { as_view(self) })
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            guarded(|| {
                let is_drag = is_drag(self, event);
                if !is_drag {
                    self.does(Does::Press);
                } else if let Some(key) = self.key() {
                    with_history(|_, history| {
                        if let Some(path) = history.file_to_drag(&key) {
                            let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
                            drag(self, ProtocolObject::from_ref(&*url), event, ProtocolObject::from_ref(self));
                        }
                    });
                }
            });
        }

        #[unsafe(method_id(menuForEvent:))]
        fn menu_for(&self, _: &NSEvent) -> Option<Retained<NSMenu>> {
            guarded(|| {
                let (key, mut menu) = (self.key()?, None);
                with_history(|window, history| menu = history.menu_of(window, &key));
                menu
            })
        }

        /// The keyboard is in the whole list, so a screen reader has to be told for which card it is.
        #[unsafe(method(isAccessibilityFocused))]
        fn is_focused(&self) -> bool {
            self.ivars().is_current.get()
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            self.does(Does::Press);
            true
        }

        #[unsafe(method(accessibilityPerformShowMenu))]
        fn show_menu(&self) -> bool {
            self.does(Does::Menu);
            true
        }
    }

    unsafe impl NSObjectProtocol for CardView {}

    unsafe impl NSDraggingSource for CardView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _: &NSDraggingSession, context: NSDraggingContext) -> NSDragOperation {
            // The file stays in history, wherever its copy goes.
            if context == NSDraggingContext::OutsideApplication { NSDragOperation::Copy } else { NSDragOperation::None }
        }
    }
);

fn rounded(look: Look, radius: f64) -> Retained<NSBox> {
    let made = NSBox::new(look.here);
    made.setBoxType(NSBoxType::Custom);
    made.setTitlePosition(NSTitlePosition::NoTitle);
    made.setBorderWidth(0.0);
    made.setCornerRadius(radius);
    made
}

fn sign(look: Look) -> Sign {
    let ground = rounded(look, 4.0);
    ground.setFillColor(&solid(0xB300_0000));
    Sign { ground, label: look.line("", 10.0, true, Ink::White) }
}

/// Shows a picture without drawing it: the graphics card does that.
fn picture(look: Look, fills: bool) -> Retained<NSView> {
    let view = NSView::new(look.here);
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        // SAFETY: the names are those of the system.
        layer.setContentsGravity(unsafe { if fills { kCAGravityResizeAspectFill } else { kCAGravityResizeAspect } });
        layer.setMasksToBounds(true);
        layer.setCornerRadius(4.0);
    }
    view
}

impl CardView {
    fn new(look: Look) -> Retained<Self> {
        let this = Self::alloc(look.here).set_ivars(ViewParts::default());
        // SAFETY: the usual start of a view.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }

    pub fn key(&self) -> Option<String> {
        self.ivars().card.borrow().as_ref().map(|card| card.key.clone()).filter(|key| !key.is_empty())
    }

    fn does(&self, what: Does) {
        if let Some(key) = self.key() {
            later(move || with_history(|window, history| history.does(window, &key, what)));
        }
    }

    fn make(&self, look: Look, card: &Card) -> Parts {
        let (is_day, is_file) = (matches!(card.look, Shows::Day(_)), matches!(card.look, Shows::File { .. }));
        let back = (!is_day).then(|| {
            let back = rounded(look, 8.0);
            back.setFillColor(&NSColor::controlBackgroundColor());
            back.setBorderWidth(1.0);
            back.setBorderColor(&NSColor::separatorColor());
            back
        });
        let title = match card.look {
            Shows::Day(_) => look.line("", 13.0, true, Ink::First),
            Shows::Text { .. } | Shows::Code { .. } => {
                let label = look.label("", 12.0, false, Ink::First);
                // The last line that fits ends with three dots.
                if let Some(cell) = label.cell() {
                    cell.setTruncatesLastVisibleLine(true);
                }
                label
            }
            Shows::Color { .. } => {
                let label = look.line("", 13.0, true, Ink::First);
                label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(13.0 * look.scale, {
                    // SAFETY: the weight is one of the system.
                    unsafe { NSFontWeightSemibold }
                })));
                label
            }
            Shows::File { .. } => look.line("", 12.0, false, Ink::First),
        };
        let small = |does: Does| {
            let button = look.button("");
            button.setControlSize(NSControlSize::Small);
            button.setFont(Some(&look.font(11.0, false)));
            let this = objc2::rc::Weak::from(self);
            on_act(&button, move || {
                if let Some(view) = this.load() {
                    view.does(does);
                }
            });
            button
        };
        let white = |symbol: &str, size: f64| {
            let image = look.image(look.symbol(symbol, size).as_deref());
            image.setContentTintColor(Some(&NSColor::whiteColor()));
            image
        };
        let count = if is_file { 4 } else { usize::from(!is_day) };
        let parts = Parts {
            look,
            back,
            picture: matches!(card.look, Shows::File { .. } | Shows::Code { .. })
                .then(|| picture(look, !matches!(card.look, Shows::File { is_sticker: true, .. } | Shows::Code { .. }))),
            waits: is_file.then(|| {
                let image = look.image(None);
                image.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
                image
            }),
            plays: is_file.then(|| white("play.circle.fill", 30.0)),
            mark: is_file.then(|| sign(look)),
            provider: is_file.then(|| sign(look)),
            logo: is_file.then(|| look.image(None)),
            swatch: matches!(card.look, Shows::Color { .. }).then(|| {
                let swatch = rounded(look, 18.0 * look.scale);
                swatch.setBorderWidth(1.0);
                swatch.setBorderColor(&NSColor::separatorColor());
                swatch
            }),
            title,
            lines: (0..count).map(|_| look.line("", 11.0, false, Ink::Second)).collect(),
            more: is_file.then(|| {
                let more = look.icon_button("ellipsis.circle", 13.0, "");
                more.setAccessibilityRole(Some(&NSString::from_str("AXMenuButton")));
                let this = objc2::rc::Weak::from(self);
                on_act(&more, move || {
                    if let Some(view) = this.load() {
                        view.does(Does::Menu);
                    }
                });
                more
            }),
            open: matches!(card.look, Shows::Text { .. } | Shows::Code { .. }).then(|| small(Does::Open)),
            copy: (!is_day && !is_file).then(|| small(Does::Copy)),
            chosen: (!is_day).then(|| white("circle", 18.0)),
            ring: (!is_day).then(|| {
                let ring = rounded(look, 8.0);
                ring.setFillColor(&NSColor::clearColor());
                ring.setBorderWidth(2.0);
                ring.setBorderColor(&NSColor::controlAccentColor());
                ring
            }),
        };
        let all = [
            parts.back.as_deref().map(AsRef::<NSView>::as_ref),
            parts.waits.as_deref().map(AsRef::as_ref),
            parts.picture.as_deref(),
            parts.plays.as_deref().map(AsRef::as_ref),
            parts.mark.as_ref().map(|sign| (*sign.ground).as_ref()),
            parts.mark.as_ref().map(|sign| (*sign.label).as_ref()),
            parts.provider.as_ref().map(|sign| (*sign.ground).as_ref()),
            parts.provider.as_ref().map(|sign| (*sign.label).as_ref()),
            parts.logo.as_deref().map(AsRef::as_ref),
            parts.swatch.as_deref().map(AsRef::as_ref),
            Some((*parts.title).as_ref()),
        ];
        for view in all.into_iter().flatten().chain(parts.lines.iter().map(|line| (**line).as_ref())) {
            self.addSubview(view);
        }
        let over = [&parts.more, &parts.open, &parts.copy].into_iter().flatten().map(|button| (**button).as_ref());
        let last = parts.ring.iter().map(|ring| (**ring).as_ref()).chain(parts.chosen.iter().map(|chosen| (**chosen).as_ref()));
        for view in over.chain(last) {
            self.addSubview(view);
        }
        self.setAccessibilityElement(true);
        self.setAccessibilityRole(Some(&NSString::from_str(if is_day { "AXHeading" } else { "AXButton" })));
        parts
    }

    /// `picture_high` is how high the picture of a file is.
    pub fn fill(&self, look: Look, card: Card, picture_high: f64) {
        let ivars = self.ivars();
        if ivars.high.replace(picture_high) != picture_high {
            self.setNeedsLayout(true);
        }
        if ivars.card.borrow().as_ref() == Some(&card) {
            return;
        }
        let parts = ivars.parts.get_or_init(|| self.make(look, &card));
        let is_same = ivars.card.borrow().as_ref().is_some_and(|old| old.key == card.key);
        if !is_same {
            self.set_picture(None);
        }
        // An edited capture keeps its old picture until the new one is there.
        ivars.is_waiting.set(matches!(card.look, Shows::File { .. } | Shows::Code { .. }));
        say(self, &card.said);
        let line = |n: usize, text: &str, ink: Ink| {
            if let Some(label) = parts.lines.get(n) {
                set_text(label, text);
                label.setTextColor(Some(&ink.color()));
            }
        };
        match &card.look {
            Shows::Day(title) => set_text(&parts.title, title),
            Shows::File { info, is_moving, more, .. } => {
                set_text(&parts.title, &info.title);
                for n in 0..parts.lines.len() {
                    let one = info.lines.get(n);
                    line(n, one.map_or("", |line| &line.text), if one.is_some_and(|line| line.is_error) { Ink::Danger } else { Ink::Second });
                }
                if let Some(waits) = &parts.waits {
                    waits.setImage(look.symbol(if *is_moving { "video" } else { "photo" }, 22.0).as_deref());
                }
                if let Some(plays) = &parts.plays {
                    plays.setHidden(info.plays.is_none());
                }
                let marks = [(&parts.mark, info.mark.as_ref().map(|(text, _)| *text)), (&parts.provider, info.provider.as_ref().map(|(text, _)| &**text))];
                for (sign, text) in marks {
                    if let Some(sign) = sign {
                        set_text(&sign.label, text.unwrap_or(""));
                        sign.ground.setHidden(text.is_none());
                        sign.label.setHidden(text.is_none());
                    }
                }
                if let (Some(sign), Some(view)) = (&parts.provider, &parts.logo) {
                    let logo = info.logo.filter(|_| info.provider.is_some()).and_then(|name| look.service(name, LOGO * look.scale));
                    view.setHidden(logo.is_none());
                    sign.label.setHidden(info.provider.is_none() || logo.is_some());
                    view.setImage(logo.as_deref());
                }
                if let Some(button) = &parts.more {
                    say(button, more);
                }
                // The marks only have pictures, so the card says what they mean.
                let more_words = [&info.plays, &info.mark.as_ref().map(|(_, says)| says.clone()), &info.provider.as_ref().map(|(_, says)| says.clone())];
                // Nobody hears that it is red.
                let lines = info.lines.iter().map(|line| if line.is_error { format!("{}: {}", line.name, line.text) } else { line.text.clone() });
                let words = lines.chain(more_words.into_iter().flatten().cloned());
                let words = NSString::from_str(&words.collect::<Vec<_>>().join(", "));
                // SAFETY: the value can be a text.
                unsafe { self.setAccessibilityValue(Some(&words)) };
            }
            Shows::Text { text, lines, right_to_left, when } => {
                parts.title.setMaximumNumberOfLines(*lines as isize);
                Look { turn: *right_to_left, ..look }.align(&parts.title);
                set_text(&parts.title, text);
                line(0, when, Ink::Second);
            }
            Shows::Color { color, hex, about } => {
                if let Some(swatch) = &parts.swatch {
                    swatch.setFillColor(&color.map_or_else(NSColor::clearColor, |[r, g, b]| solid(u32::from_be_bytes([0xFF, r, g, b]))));
                }
                set_text(&parts.title, hex);
                line(0, about, Ink::Second);
            }
            Shows::Code { text, about, .. } => {
                parts.title.setMaximumNumberOfLines(2);
                set_text(&parts.title, text);
                line(0, about, Ink::Second);
            }
        }
        for (button, of) in [(&parts.open, &card.open), (&parts.copy, &card.copy)] {
            if let (Some(button), Some(of)) = (button, of) {
                set_title(button, &of.label);
                say(button, &of.said);
            }
        }
        self.offer(&card);
        ivars.card.replace(Some(card));
        self.setNeedsLayout(true);
    }

    /// The buttons on it, for a screen reader that takes the card as one.
    fn offer(&self, card: &Card) {
        let action = |button: &Button, does: Does| {
            let Said { name, .. } = &button.said;
            let this = objc2::rc::Weak::from(self);
            let run = block2::RcBlock::new(move || {
                if let Some(view) = this.load() {
                    view.does(does);
                }
                objc2::runtime::Bool::YES
            });
            NSAccessibilityCustomAction::initWithName_handler(NSAccessibilityCustomAction::alloc(), &NSString::from_str(name), Some(&run))
        };
        let actions = card.open.iter().map(|button| action(button, Does::Open)).chain(card.copy.iter().map(|button| action(button, Does::Copy)));
        let actions: Vec<_> = actions.collect();
        self.setAccessibilityCustomActions(Some(&NSArray::from_retained_slice(&actions)));
    }

    pub fn is_waiting(&self) -> bool {
        self.ivars().is_waiting.get()
    }

    pub fn set_picture(&self, image: Option<&CGImage>) {
        let Some(parts) = self.ivars().parts.get() else { return };
        self.ivars().is_waiting.set(image.is_none());
        if let Some(layer) = parts.picture.as_ref().and_then(|picture| picture.layer()) {
            // SAFETY: a layer shows an image like this.
            unsafe { layer.setContents(image.map(AsRef::as_ref)) };
        }
        if let Some(waits) = &parts.waits {
            waits.setHidden(image.is_some());
        }
    }

    /// `is_current` is the one that the keys are for.
    pub fn mark(&self, is_selecting: bool, is_selected: bool, is_current: bool) {
        self.ivars().is_current.set(is_current);
        let Some(parts) = self.ivars().parts.get() else { return };
        if let (Some(ring), Some(chosen)) = (&parts.ring, &parts.chosen) {
            ring.setHidden(!is_selected && !is_current);
            chosen.setHidden(!is_selecting);
            chosen.setImage(parts.look.symbol(if is_selected { "checkmark.circle.fill" } else { "circle" }, 18.0).as_deref());
            chosen.setContentTintColor(Some(&*if is_selected { NSColor::controlAccentColor() } else { NSColor::secondaryLabelColor() }));
        }
        let has = |button: &Option<Button>| button.is_some();
        let card = self.ivars().card.borrow();
        for (button, is_there) in [
            (&parts.more, true),
            (&parts.open, card.as_ref().is_some_and(|card| has(&card.open))),
            (&parts.copy, card.as_ref().is_some_and(|card| has(&card.copy))),
        ] {
            if let Some(button) = button {
                button.setHidden(is_selecting || !is_there);
            }
        }
        self.setAccessibilitySelected(is_selected);
        if self.ivars().selecting.replace(is_selecting) != is_selecting {
            self.setNeedsLayout(true);
        }
    }

    pub fn more_button(&self) -> Option<Retained<NSButton>> {
        self.ivars().parts.get()?.more.clone()
    }

    fn place(&self) {
        let (Some(parts), card) = (self.ivars().parts.get(), self.ivars().card.borrow()) else { return };
        let Some(card) = &*card else { return };
        let size = self.bounds().size;
        let scale = parts.look.scale;
        let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| put(view, Area::new(x, y.round(), w.max(0.0), h).turned(parts.look.turn, size.width));
        for whole in parts.back.iter().chain(&parts.ring) {
            put(whole, Area::new(0.0, 0.0, size.width, size.height));
        }
        let side = 12.0 * scale;
        if let Some(chosen) = &parts.chosen {
            at(chosen, 8.0 * scale, 8.0 * scale, 22.0 * scale, 22.0 * scale);
        }
        // From the end of the line, for the buttons of a note.
        let mut end = size.width - side;
        let is_text = matches!(card.look, Shows::Text { .. });
        for button in [&parts.copy, &parts.open].into_iter().flatten().filter(|button| !button.isHidden()) {
            let (w, h) = size_of(button);
            end -= w;
            at(button, end, if is_text { size.height - h - 8.0 * scale } else { (size.height - h) / 2.0 }, w, h);
            end -= 8.0 * scale;
        }
        // The sign that a card is chosen needs room where no picture is under it.
        let start = if self.ivars().selecting.get() { side + 26.0 * scale } else { side };
        match &card.look {
            Shows::Day(_) => {
                let h = size_of(&parts.title).1;
                at(&parts.title, 2.0, (size.height - h) / 2.0, size.width, h);
            }
            Shows::File { is_sticker, info, .. } => {
                let tall = self.ivars().high.get();
                if let Some(picture) = &parts.picture {
                    let edge = if *is_sticker { 8.0 } else { 4.0 } * scale;
                    at(picture, edge, edge, size.width - 2.0 * edge, tall - edge);
                }
                for (image, wide) in [(&parts.waits, 30.0), (&parts.plays, 36.0)] {
                    if let Some(image) = image {
                        let wide = wide * scale;
                        at(image, (size.width - wide) / 2.0, (tall - wide) / 2.0, wide, wide);
                    }
                }
                for (sign, is_first) in [(&parts.mark, true), (&parts.provider, false)] {
                    let Some(sign) = sign else { continue };
                    let logo = parts.logo.as_ref().filter(|logo| !is_first && !logo.isHidden());
                    let (w, h) = if logo.is_some() { (LOGO * scale, LOGO * scale) } else { size_of(&sign.label) };
                    let (w, h) = (w + 8.0 * scale, h + 3.0);
                    let x = if is_first { 8.0 * scale } else { size.width - 8.0 * scale - w };
                    at(&sign.ground, x, tall - h - 6.0 * scale, w, h);
                    if let Some(logo) = logo {
                        at(logo, x + 4.0 * scale, tall - h - 6.0 * scale + 1.5, LOGO * scale, LOGO * scale);
                    }
                    at(&sign.label, x + 4.0 * scale, tall - h - 6.0 * scale + 1.5, w - 8.0 * scale, h - 3.0);
                }
                let mut wide = size.width - 2.0 * side;
                if let Some(more) = parts.more.as_ref().filter(|more| !more.isHidden()) {
                    let (w, h) = size_of(more);
                    at(more, size.width - w - 6.0 * scale, tall + 6.0 * scale, w, h);
                    wide -= w;
                }
                let mut y = tall + 7.0 * scale;
                at(&parts.title, side, y, wide, size_of(&parts.title).1);
                y += 20.0 * scale;
                for (n, line) in parts.lines.iter().enumerate() {
                    line.setHidden(n >= info.lines.len());
                    at(line, side, y, size.width - 2.0 * side, size_of(line).1);
                    y += 16.0 * scale;
                }
            }
            Shows::Text { .. } => {
                let room = size.width - start - side;
                at(&parts.title, start, 8.0 * scale, room, high(&parts.title, room).min(size.height - 44.0 * scale));
                let h = size_of(&parts.lines[0]).1;
                at(&parts.lines[0], start, size.height - h - 12.0 * scale, end - start, h);
            }
            Shows::Color { .. } | Shows::Code { .. } => {
                let mut x = start;
                if let Some(swatch) = &parts.swatch {
                    let wide = 36.0 * scale;
                    at(swatch, x, (size.height - wide) / 2.0, wide, wide);
                    x += wide + side;
                }
                if let Some(picture) = &parts.picture {
                    let (w, h) = (if matches!(card.look, Shows::Code { is_wide: true, .. }) { 88.0 } else { 56.0 } * scale, 56.0 * scale);
                    at(picture, x, (size.height - h) / 2.0, w, h);
                    x += w + side;
                }
                let room = (end - x).max(1.0);
                let (first, second) = (high(&parts.title, room).min(32.0 * scale), size_of(&parts.lines[0]).1);
                let top = (size.height - first - second - 2.0) / 2.0;
                at(&parts.title, x, top, room, first);
                at(&parts.lines[0], x, top + first + 2.0, room, second);
            }
        }
    }
}

define_class!(
    /// What AppKit has a card in.
    #[unsafe(super(NSCollectionViewItem, NSViewController, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct CardItem;

    impl CardItem {
        #[unsafe(method_id(initWithNibName:bundle:))]
        fn init(this: objc2::rc::Allocated<Self>, name: Option<&NSString>, bundle: Option<&NSBundle>) -> Option<Retained<Self>> {
            let this = this.set_ivars(());
            // SAFETY: the same method of the item.
            unsafe { msg_send![super(this), initWithNibName: name, bundle: bundle] }
        }

        #[unsafe(method(loadView))]
        fn load_view(&self) {
            self.setView(&CardView::new(Look { here: self.mtm(), scale: 1.0, turn: false }));
        }
    }
);

impl CardItem {
    pub fn card(&self) -> Option<Retained<CardView>> {
        self.view().downcast::<CardView>().ok()
    }
}
