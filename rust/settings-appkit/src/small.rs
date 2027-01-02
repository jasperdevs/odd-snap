//! The small windows: `oddsnap-panels` says what is in them, and this shows it with the controls of the Mac.

use crate::controls::{quiet_list, set_on, switch, text_view};
use crate::dialogs;
use crate::finder::LongList;
use crate::keys;
use crate::later::{later, Timer};
use crate::look::{announce, bits, high, list_size, set_dark, set_text, set_title, Ink, Look};
use crate::page::{back, scrolling, separator};
use crate::places::{column, grid, row, scale_that_fits, Area, Row};
use crate::symbols;
use crate::views::{ns, on_act, on_typing, on_use, on_writing, put, size_of, Room, Typing, Watcher, WindowParts};
use crate::window::{main_thread, pointed_screen, to_front, Error};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSMutableAttributedString, NSObject, NSPoint, NSRange, NSRect, NSSize, NSString};
use objc2_quartz_core::kCAGravityResizeAspect;
use oddsnap_panels::{Control, Event, Field, Note, Panel, Part, Press, View};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

/// Around all that is in it.
const EDGE: f64 = 24.0;

pub struct Small {
    /// The name of the window. There is only one of each.
    pub id: &'static str,
    pub panel: Rc<dyn Panel>,
    pub is_right_to_left: bool,
    /// What a shortcut says while it waits, in the language of the user.
    pub press_keys: String,
    /// The size for everything of OddSnap, 1 is normal.
    pub scale: f64,
    /// `None` follows the Mac.
    pub dark: Option<bool>,
}

struct Window {
    start: Small,
    look: Cell<Look>,
    /// What a shortcut says while it waits.
    press_keys: RefCell<String>,
    /// Of the user. The window can have less, to fit on the screen.
    wanted_scale: Cell<f64>,
    window: Retained<Pane>,
    /// What everything is in. It stays when the page changes.
    room: Retained<Room>,
    body: RefCell<Option<Body>>,
    /// What the controls show now.
    shown: RefCell<View>,
    opened: Instant,
    timer: RefCell<Option<Timer>>,
    /// How high the picture is for its width.
    picture: Cell<f64>,
}

thread_local! {
    static OPEN: RefCell<Vec<Rc<Window>>> = const { RefCell::new(Vec::new()) };
}

fn get(id: &str) -> Option<Rc<Window>> {
    OPEN.with_borrow(|open| open.iter().find(|window| window.start.id == id).cloned())
}

/// For what the controls call: they never keep the window alive.
fn with(id: &str, run: impl FnOnce(&Window)) {
    if let Some(window) = get(id) {
        run(&window);
    }
}

fn look_of(here: MainThreadMarker, is_right_to_left: bool, scale: f64, view: &View) -> Look {
    Look { here, scale, turn: is_right_to_left && !view.is_left_to_right }
}

fn tell(id: &'static str, part: &'static str, event: Event) {
    with(id, |window| window.tell(part, event));
}

define_class!(
    /// A panel, because it can show itself without taking the keyboard from another program.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = &'static str]
    struct Pane;

    impl Pane {
        /// Escape, when nothing in the window has a use for it.
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&AnyObject>) {
            let id = *self.ivars();
            later(move || {
                with(id, |window| {
                    // The setup is not left by accident.
                    if !window.window.isMovableByWindowBackground() {
                        window.tell("", Event::Closing);
                    }
                });
            });
        }
    }
);

/// Shows it, or brings the one that is open to the front.
pub fn open(start: Small) -> Result<(), Error> {
    let here = main_thread()?;
    if let Some(window) = get(start.id) {
        window.window.deminiaturize(None);
        to_front(here);
        window.window.makeKeyAndOrderFront(None);
        return Ok(());
    }
    let view = start.panel.view();
    let is_quiet = view.is_in_corner;
    let window = Rc::new(Window::new(start, here, &view));
    OPEN.with_borrow_mut(|open| open.push(window.clone()));
    window.build(view);
    window.settle();
    if is_quiet {
        window.window.orderFrontRegardless();
    } else {
        to_front(here);
        window.window.makeKeyAndOrderFront(None);
        window.focus_first();
    }
    window.tick();
    Ok(())
}

/// Without asking.
pub fn close(id: &str) {
    with(id, |window| window.window.close());
}

pub fn handle(id: &str) -> Option<u64> {
    u64::try_from(get(id)?.window.windowNumber()).ok()
}

/// Shows what is different now.
pub fn refresh(id: &'static str) {
    with(id, |window| {
        window.fill();
        window.tick();
    });
}

/// The language or the size for everything of OddSnap is another one. Everything that is open is made again.
pub fn restyle_all(is_right_to_left: bool, press_keys: &str, scale: f64) {
    for window in OPEN.with_borrow(Clone::clone) {
        let view = window.start.panel.view();
        window.window.setTitle(&NSString::from_str(&view.title));
        window.press_keys.replace(press_keys.to_owned());
        let new = look_of(window.look.get().here, is_right_to_left, scale, &view);
        let is_resized = window.wanted_scale.replace(scale) != scale;
        // It can be smaller than wanted already, to fit on the screen.
        let old = window.look.get().scale;
        window.look.set(if is_resized { new } else { Look { scale: old, ..new } });
        window.build(view);
        if is_resized {
            window.settle();
        }
    }
}

/// Asks in this window. `then` comes after a yes to all. Each is a title, a text, yes and no.
pub fn ask(id: &'static str, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() + 'static) {
    with(id, |window| {
        let owner: Retained<NSWindow> = Retained::into_super(Retained::into_super(window.window.clone()));
        dialogs::ask(&owner, questions, danger, then);
    });
}

/// The view of the whole window, for pictures of it.
#[doc(hidden)]
pub fn whole(id: &str) -> Option<Retained<NSView>> {
    let content = get(id)?.window.contentView()?;
    // SAFETY: this is the main thread.
    Some(unsafe { content.superview() }.unwrap_or(content))
}

fn closed(id: &'static str) {
    let gone = OPEN.with_borrow_mut(|open| open.iter().position(|window| window.start.id == id).map(|n| open.swap_remove(n)));
    if let Some(gone) = &gone {
        gone.timer.take();
    }
    // Not from inside of its own event.
    later(move || drop(gone));
}

enum Knob {
    Switch(Retained<NSSwitch>),
    Choice(Retained<NSPopUpButton>),
    Button(Retained<NSButton>),
    Shortcut(Retained<NSButton>),
}

impl Knob {
    /// `is_quiet` is for a list at the end of a row.
    fn new(look: Look, window: &'static str, id: &'static str, name: &str, control: &Control, is_quiet: bool) -> Self {
        let knob = match control {
            Control::Switch(_) => {
                let made = switch(look);
                on_use(&made, move |of| tell(window, id, Event::Switched(of.state() == NSControlStateValueOn)));
                Self::Switch(made)
            }
            Control::Choice { items, .. } | Control::Languages { items, .. } => {
                let long = if let Control::Languages { codes, none, .. } = control {
                    Some(LongList::new(look.here, codes.iter().map(|code| (*code).to_owned()).collect(), none.clone()))
                } else {
                    None
                };
                let list = long.clone().map_or_else(|| NSPopUpButton::new(look.here), Retained::into_super);
                look.choices(&list, items.iter().map(String::as_str));
                look.fit(&list);
                if is_quiet {
                    quiet_list(look, &list);
                }
                let of = Weak::from(&*list);
                let chosen = move || {
                    if let Some(chosen) = of.load().and_then(|list| usize::try_from(list.indexOfSelectedItem()).ok()) {
                        tell(window, id, Event::Chosen(chosen));
                    }
                };
                match &long {
                    Some(long) => long.listen(look, chosen),
                    None => on_act(&list, chosen),
                }
                Self::Choice(list)
            }
            Control::Button { is_main, .. } => {
                let button = look.button("");
                if *is_main {
                    look.make_main(&button);
                }
                on_act(&button, move || tell(window, id, Event::Pressed));
                Self::Button(button)
            }
            Control::Shortcut(_) => {
                let button = look.button("");
                on_act(&button, move || with(window, |window| window.hear(id)));
                Self::Shortcut(button)
            }
        };
        if !name.is_empty() {
            knob.view().setAccessibilityLabel(Some(&NSString::from_str(name)));
        }
        knob.show(control);
        knob
    }

    fn view(&self) -> &NSControl {
        match self {
            Self::Switch(view) => view,
            Self::Choice(view) => view,
            Self::Button(view) | Self::Shortcut(view) => view,
        }
    }

    fn size(&self, look: Look) -> (f64, f64) {
        let (w, h) = if let Self::Choice(list) = self { list_size(list, 260.0 * look.scale) } else { size_of(self.view()) };
        (if let Self::Shortcut(_) = self { w.max(130.0 * look.scale) } else { w }, h)
    }

    fn show(&self, control: &Control) {
        match (self, control) {
            (Self::Switch(switch), Control::Switch(on)) => set_on(switch, *on),
            (Self::Choice(list), Control::Choice { chosen, .. } | Control::Languages { chosen, .. }) => list.selectItemAtIndex(*chosen as isize),
            (Self::Button(button), Control::Button { label, .. }) => set_title(button, label),
            (Self::Shortcut(button), Control::Shortcut(keys)) if !keys::is_hearing(button) => set_title(button, keys),
            _ => {}
        }
    }
}

/// The controls of a part.
enum Made {
    /// What is in it are parts of their own.
    Middle,
    Logo(Retained<NSImageView>),
    Text(Retained<NSTextField>),
    Title { logo: Retained<NSImageView>, text: Retained<NSTextField> },
    Row { icon: Option<Retained<NSImageView>>, title: Option<Retained<NSTextField>>, help: Retained<NSTextField>, knob: Knob },
    Line(Vec<Knob>),
    Field { scroll: Retained<NSScrollView>, text: Retained<NSTextView>, status: Retained<NSTextField>, busy: Retained<NSProgressIndicator> },
    Presets(Vec<Retained<NSButton>>),
    Short { field: Retained<NSTextField>, after: Retained<NSTextField> },
    Notes { scroll: Retained<NSScrollView>, sheet: Retained<Room>, lines: Vec<NoteLine>, most: f64 },
    Link(Retained<NSButton>),
    Picture(Retained<NSView>),
    Step { number: usize, badge: Retained<NSImageView>, title: Retained<NSTextField>, text: Retained<NSTextField>, button: Retained<NSButton> },
}

struct NoteLine {
    dot: Option<Retained<NSTextField>>,
    text: Retained<NSTextField>,
}

/// The rows of one group, which can lie next to each other without a gap.
struct Card {
    first: usize,
    last: usize,
    back: Retained<NSBox>,
    /// One less than it has rows.
    lines: Vec<Retained<NSBox>>,
}

struct Body {
    scroll: Retained<NSScrollView>,
    sheet: Retained<Room>,
    made: Vec<Made>,
    cards: Vec<Card>,
    dots: Vec<Retained<NSImageView>>,
    note: Retained<NSTextField>,
    buttons: Vec<Retained<NSButton>>,
}

/// All parts in their order, also those inside of others, and whether each is in the middle.
fn parts(view: &View) -> Vec<(&Part, bool)> {
    let mut all = Vec::new();
    for part in &view.body {
        all.push((part, false));
        if let Part::Middle(inner) = part {
            all.extend(inner.iter().map(|part| (part, true)));
        }
    }
    all
}

fn is_titled(part: &Part) -> bool {
    matches!(part, Part::Row { title, .. } if !title.is_empty())
}

fn note_line(look: Look, note: &Note) -> NoteLine {
    if note.is_heading {
        return NoteLine { dot: None, text: look.label(&note.text, 13.0, true, Ink::First) };
    }
    let start = if note.label.is_empty() { String::new() } else { format!("{} ", note.label) };
    let text = look.label("", 13.0, false, Ink::First);
    let whole = NSMutableAttributedString::from_nsstring(&NSString::from_str(&format!("{start}{}", note.text)));
    let length = whole.length();
    // SAFETY: the names are those of the system, each has a value of its kind, and the ranges are in the text.
    unsafe {
        whole.addAttribute_value_range(NSFontAttributeName, &look.font(13.0, false), NSRange::new(0, length));
        whole.addAttribute_value_range(NSForegroundColorAttributeName, &NSColor::labelColor(), NSRange::new(0, length));
        whole.addAttribute_value_range(NSFontAttributeName, &look.font(13.0, true), NSRange::new(0, start.encode_utf16().count()));
    }
    text.setAttributedStringValue(&whole);
    NoteLine { dot: Some(look.line("\u{2022}", 13.0, false, Ink::First)), text }
}

impl Made {
    fn new(look: Look, window: &'static str, part: &Part, in_middle: bool) -> Self {
        let text = |text: &str, size: f64, bold: bool, ink: Ink| {
            let label = look.label(text, size, bold, ink);
            if in_middle {
                label.setAlignment(NSTextAlignment::Center);
            }
            label
        };
        let is_heading = |label: &NSTextField| label.setAccessibilityRole(Some(&NSString::from_str("AXHeading")));
        let press = |button: &NSButton, id: &'static str| on_act(button, move || tell(window, id, Event::Pressed));
        match part {
            Part::Middle(_) => Self::Middle,
            Part::Logo => Self::Logo(look.logo(56.0 * look.scale)),
            Part::Heading(says) => {
                let label = text(says, 22.0, true, Ink::First);
                is_heading(&label);
                Self::Text(label)
            }
            Part::Title(says) => {
                let label = text(says, 17.0, true, Ink::First);
                is_heading(&label);
                Self::Title { logo: look.logo(32.0 * look.scale), text: label }
            }
            Part::Quiet(says) => Self::Text(text(says, 13.0, false, Ink::Second)),
            Part::Text(says) => Self::Text(text(says, 13.0, false, Ink::First)),
            Part::Small(says) => Self::Text(text(says, 11.0, false, Ink::Second)),
            Part::Row { id, icon, title, help, control } => Self::Row {
                icon: icon.map(|icon| look.image(look.symbol(symbols::of_id(icon), 15.0).as_deref())),
                title: (!title.is_empty()).then(|| look.label(title, 13.0, false, Ink::First)),
                help: look.label(help, 11.0, false, Ink::Second),
                knob: Knob::new(look, window, id, title, control, !title.is_empty()),
            },
            Part::Line(items) => Self::Line(items.iter().map(|item| Knob::new(look, window, item.id, &item.name, &item.control, false)).collect()),
            Part::Field(field) => Self::field(look, window, field),
            Part::Presets(all) => Self::Presets(all.iter().map(|one| {
                let button = look.button(&one.label);
                press(&button, one.id);
                button
            }).collect()),
            Part::Short { id, name, after, most, .. } => {
                let field = NSTextField::new(look.here);
                look.fit(&field);
                look.align(&field);
                field.setAccessibilityLabel(Some(&NSString::from_str(name)));
                let (id, most, of) = (*id, *most, Weak::from(&*field));
                let changed = move || {
                    let Some(of) = of.load() else { return };
                    let typed = of.stringValue().to_string();
                    if typed.chars().count() > most {
                        let cut: String = typed.chars().take(most).collect();
                        of.setStringValue(&NSString::from_str(&cut));
                        return tell(window, id, Event::Typed(cut));
                    }
                    tell(window, id, Event::Typed(typed));
                };
                on_typing(&field, Typing { changed: Some(Rc::new(changed)), ..Typing::default() });
                Self::Short { field, after: look.line(after, 13.0, false, Ink::First) }
            }
            Part::Notes(notes, most) => {
                // In English, whatever the language is.
                let look = Look { turn: false, ..look };
                let sheet = Room::new(look.here);
                let lines: Vec<_> = notes.iter().map(|note| note_line(look, note)).collect();
                for line in &lines {
                    for label in line.dot.iter().chain([&line.text]) {
                        sheet.addSubview(label);
                    }
                }
                Self::Notes { scroll: scrolling(look, &sheet), sheet, lines, most: f64::from(*most) * look.scale }
            }
            Part::Link { id, label } => {
                let link = look.button(label);
                link.setBordered(false);
                link.setContentTintColor(Some(&NSColor::linkColor()));
                link.setAccessibilityRole(Some(&NSString::from_str("AXLink")));
                press(&link, id);
                Self::Link(link)
            }
            Part::Picture(says) => {
                let view = NSView::new(look.here);
                view.setWantsLayer(true);
                if let Some(layer) = view.layer() {
                    // SAFETY: the name is one of the system.
                    layer.setContentsGravity(unsafe { kCAGravityResizeAspect });
                    layer.setCornerRadius(8.0);
                    layer.setMasksToBounds(true);
                }
                view.setAccessibilityElement(true);
                view.setAccessibilityRole(Some(&NSString::from_str("AXImage")));
                view.setAccessibilityLabel(Some(&NSString::from_str(says)));
                Self::Picture(view)
            }
            Part::Step { id, number, title, text, .. } => {
                let button = look.button("");
                button.setTransparent(true);
                button.setAccessibilityLabel(Some(&NSString::from_str(&format!("{number}. {title}"))));
                button.setAccessibilityHelp(Some(&NSString::from_str(text)));
                press(&button, id);
                Self::Step {
                    number: *number,
                    badge: look.image(None),
                    title: look.label(title, 13.0, false, Ink::First),
                    text: look.label(text, 11.0, false, Ink::Second),
                    button,
                }
            }
        }
    }

    fn field(look: Look, window: &'static str, field: &Field) -> Self {
        let (scroll, text) = text_view(look, false);
        text.setEditable(!field.is_read_only);
        text.setAccessibilityLabel(Some(&NSString::from_str(&field.name)));
        let (id, of) = (field.id, Weak::from(&*text));
        let typing = Typing {
            changed: Some(Rc::new(move || {
                if let Some(text) = of.load() {
                    tell(window, id, Event::Typed(text.string().to_string()));
                }
            })),
            // Escape would offer words to end the one that is written.
            command: Some(Box::new(move |command| {
                let is_escape = command == sel!(cancelOperation:) || command == sel!(complete:);
                if is_escape {
                    later(move || tell(window, "", Event::Closing));
                }
                is_escape
            })),
            tab_leaves: true,
            ..Typing::default()
        };
        on_writing(&text, typing);
        let status = look.label("", 11.0, false, Ink::Second);
        status.setAlignment(NSTextAlignment::Center);
        let busy = NSProgressIndicator::new(look.here);
        busy.setStyle(NSProgressIndicatorStyle::Bar);
        busy.setIndeterminate(true);
        busy.setControlSize(NSControlSize::Small);
        busy.setDisplayedWhenStopped(false);
        Self::Field { scroll, text, status, busy }
    }

    fn views(&self) -> Vec<&NSView> {
        match self {
            Self::Middle => Vec::new(),
            Self::Logo(view) => vec![view],
            Self::Text(view) => vec![view],
            Self::Title { logo, text } => vec![logo, text],
            Self::Row { icon, title, help, knob } => {
                let mut all: Vec<&NSView> = vec![help, knob.view()];
                all.extend(icon.iter().map(|icon| -> &NSView { icon }));
                all.extend(title.iter().map(|title| -> &NSView { title }));
                all
            }
            Self::Line(knobs) => knobs.iter().map(|knob| -> &NSView { knob.view() }).collect(),
            Self::Field { scroll, status, busy, .. } => vec![scroll, status, busy],
            Self::Presets(all) => all.iter().map(|button| -> &NSView { button }).collect(),
            Self::Short { field, after } => vec![field, after],
            Self::Notes { scroll, .. } => vec![scroll],
            Self::Link(view) => vec![view],
            Self::Picture(view) => vec![view],
            Self::Step { badge, title, text, button, .. } => vec![badge, title, text, button],
        }
    }

    fn show(&self, look: Look, window: &NSWindow, part: &Part) {
        let live = |label: &NSTextField, text: &str| {
            if label.stringValue().to_string() != text {
                set_text(label, text);
                announce(window, text);
            }
        };
        match (self, part) {
            (Self::Text(label), Part::Small(text)) => live(label, text),
            (Self::Text(label), Part::Text(text) | Part::Heading(text) | Part::Quiet(text)) | (Self::Title { text: label, .. }, Part::Title(text)) => {
                set_text(label, text);
            }
            (Self::Row { help, knob, .. }, Part::Row { help: says, control, .. }) => {
                set_text(help, says);
                knob.show(control);
            }
            (Self::Line(knobs), Part::Line(items)) => {
                for (knob, item) in knobs.iter().zip(items) {
                    knob.show(&item.control);
                    knob.view().setEnabled(item.is_enabled);
                }
            }
            (Self::Field { text, status, busy, .. }, Part::Field(field)) => {
                let new = field.text.replace("\r\n", "\n");
                // Not while someone writes: then it already has the text, and the cursor would jump.
                if text.string().to_string() != new {
                    text.setString(&NSString::from_str(&new));
                }
                live(status, &field.status);
                // SAFETY: it takes any sender.
                unsafe {
                    if field.is_busy {
                        busy.startAnimation(None);
                    } else {
                        busy.stopAnimation(None);
                    }
                }
            }
            (Self::Presets(buttons), Part::Presets(all)) => {
                for (button, press) in buttons.iter().zip(all) {
                    show_button(button, press);
                }
            }
            (Self::Short { field, .. }, Part::Short { text, is_enabled, .. }) => {
                set_text(field, text);
                field.setEnabled(*is_enabled);
            }
            (Self::Link(link), Part::Link { label, .. }) => set_title(link, label),
            (Self::Step { number, badge, .. }, Part::Step { is_marked, .. }) => {
                badge.setImage(look.symbol(&format!("{number}.circle.fill"), 20.0).as_deref());
                badge.setContentTintColor(Some(&*if *is_marked { NSColor::controlAccentColor() } else { NSColor::tertiaryLabelColor() }));
            }
            _ => {}
        }
    }

    /// Between it and what comes next.
    fn gap(&self) -> f64 {
        match self {
            Self::Middle | Self::Step { .. } => 0.0,
            Self::Title { .. } | Self::Picture(_) | Self::Logo(_) => 12.0,
            _ => 8.0,
        }
    }

    fn row<'a>(&'a self, look: Look) -> Option<Row<'a>> {
        let Self::Row { icon, title: Some(title), help, knob } = self else { return None };
        Some(Row {
            icon: icon.as_ref().map(|_| 20.0 * look.scale),
            title: Some(Box::new(|width| high(title, width))),
            description: (help.stringValue().length() > 0).then(|| -> crate::places::Height { Box::new(|width| high(help, width)) }),
            right: vec![knob.size(look)],
            below: Vec::new(),
        })
    }

    fn height(&self, look: Look, part: &Part, width: f64, picture: f64) -> f64 {
        let scale = look.scale;
        if let Some(one) = self.row(look) {
            return row(&one, width, scale, look.turn).height;
        }
        match self {
            Self::Middle => 0.0,
            Self::Logo(view) => size_of(view).1,
            Self::Text(label) => high(label, width),
            Self::Title { logo, text } => size_of(logo).1.max(high(text, width - 44.0 * scale)),
            Self::Row { knob, .. } => knob.size(look).1,
            Self::Line(knobs) => {
                let each = knobs.iter().map(|knob| knob.size(look).1).fold(0.0, f64::max);
                grid(knobs.len(), width, (width - 8.0 * scale) / 2.0, each, 8.0 * scale, look.turn).1
            }
            Self::Field { text, .. } => {
                let Part::Field(field) = part else { return 0.0 };
                // As high as its text, between its two ends.
                // SAFETY: the parts of the text view are its own.
                let used = unsafe { text.layoutManager().zip(text.textContainer()) }.map_or(0.0, |(manager, container)| {
                    manager.ensureLayoutForTextContainer(&container);
                    manager.usedRectForTextContainer(&container).size.height + 12.0
                });
                let least = f64::from(field.least) * scale;
                if field.grows { least } else { used.clamp(least, (f64::from(field.most) * scale).max(least)) }
            }
            Self::Presets(all) => all.first().map_or(0.0, |button| size_of(button).1),
            Self::Short { field, .. } => size_of(field).1,
            Self::Notes { lines, most, .. } => lines_of_notes(lines, width, scale).1.min(*most),
            Self::Link(link) => size_of(link).1,
            Self::Picture(_) => width * picture,
            Self::Step { title, text, .. } => {
                let room = width - 60.0 * scale;
                (high(title, room) + high(text, room) + 12.0 * scale).max(38.0 * scale)
            }
        }
    }

    fn place(&self, look: Look, in_middle: bool, area: Area) {
        let scale = look.scale;
        let at = |view: &NSView, x: f64, y: f64, w: f64, h: f64| {
            let x = if in_middle { (area.w - w) / 2.0 } else { x };
            let one = Area::new(x, y.round(), w, h).turned(look.turn, area.w);
            put(view, Area { x: one.x + area.x, y: one.y + area.y, ..one });
        };
        let moved = |one: Area| Area { x: one.x + area.x, y: one.y + area.y, ..one };
        if let (Some(one), Self::Row { icon, title: Some(title), help, knob }) = (self.row(look), self) {
            let placed = row(&one, area.w, scale, look.turn);
            for (view, one) in [(&**title, placed.title), (&**help, placed.description)] {
                put(view, moved(one));
            }
            if let Some(icon) = icon {
                put(icon, moved(placed.icon));
            }
            if let Some(one) = placed.right.first() {
                put(knob.view(), moved(*one));
            }
            return;
        }
        match self {
            Self::Middle => {}
            Self::Logo(view) => {
                let (w, h) = size_of(view);
                at(view, 0.0, 0.0, w, h);
            }
            Self::Text(label) => at(label, 0.0, 0.0, area.w, area.h),
            Self::Title { logo, text } => {
                let (w, h) = size_of(logo);
                at(logo, 0.0, (area.h - h) / 2.0, w, h);
                let (x, room) = (44.0 * scale, area.w - 44.0 * scale);
                let h = high(text, room);
                at(text, x, (area.h - h) / 2.0, room, h);
            }
            // Without a title, it is in the middle of the line.
            Self::Row { knob, .. } => {
                let (w, h) = knob.size(look);
                at(knob.view(), (area.w - w) / 2.0, 0.0, w, h);
            }
            Self::Line(knobs) => {
                let each = knobs.iter().map(|knob| knob.size(look).1).fold(0.0, f64::max);
                let (areas, _) = grid(knobs.len(), area.w, (area.w - 8.0 * scale) / 2.0, each, 8.0 * scale, look.turn);
                for (knob, one) in knobs.iter().zip(areas) {
                    put(knob.view(), moved(one));
                }
            }
            Self::Field { scroll, status, busy, .. } => {
                put(scroll, area);
                let room = area.w - 32.0 * scale;
                let h = high(status, room);
                at(status, 16.0 * scale, (area.h - h) / 2.0, room, h);
                let h = size_of(busy).1;
                at(busy, 8.0, area.h - h - 4.0, area.w - 16.0, h);
            }
            Self::Presets(all) => {
                let mut x = 0.0;
                for button in all.iter().filter(|button| !button.isHidden()) {
                    let (w, h) = size_of(button);
                    at(button, x, 0.0, w, h);
                    x += w + 8.0 * scale;
                }
            }
            Self::Short { field, after } => {
                let (wide, h) = (96.0 * scale, size_of(after).1);
                at(field, 0.0, 0.0, wide, area.h);
                let x = wide + 8.0 * scale;
                at(after, x, (area.h - h) / 2.0, area.w - x, h);
            }
            Self::Notes { scroll, sheet, lines, .. } => {
                scroll.setFrame(ns(area));
                let (places, height) = lines_of_notes(lines, area.w, scale);
                sheet.setFrameSize(NSSize::new(area.w, height));
                for (line, (y, h)) in lines.iter().zip(places) {
                    let start = if let Some(dot) = &line.dot {
                        put(dot, Area::new(0.0, y, 14.0 * scale, size_of(dot).1));
                        16.0 * scale
                    } else {
                        0.0
                    };
                    put(&line.text, Area::new(start, y, area.w - start - 12.0, h));
                }
            }
            Self::Link(link) => {
                let (w, h) = size_of(link);
                at(link, 0.0, 0.0, w.min(area.w), h);
            }
            Self::Picture(view) => view.setFrame(ns(area)),
            Self::Step { badge, title, text, button, .. } => {
                put(button, area);
                let wide = 26.0 * scale;
                at(badge, 10.0 * scale, (area.h - wide) / 2.0, wide, wide);
                let (x, room) = (48.0 * scale, area.w - 60.0 * scale);
                let (first, second) = (high(title, room), high(text, room));
                let top = (area.h - first - second) / 2.0;
                at(title, x, top, room, first);
                at(text, x, top + first, room, second);
            }
        }
    }
}

/// Where each line is and how high it is, and how high all of them are.
fn lines_of_notes(lines: &[NoteLine], width: f64, scale: f64) -> (Vec<(f64, f64)>, f64) {
    let heights: Vec<f64> = lines.iter().map(|line| high(&line.text, width - 12.0 - if line.dot.is_some() { 16.0 * scale } else { 0.0 })).collect();
    // More before a heading.
    let gaps: Vec<f64> = lines.iter().skip(1).map(|next| if next.dot.is_some() { 8.0 } else { 16.0 } * scale).collect();
    column(&heights, &gaps, None, 0.0)
}

fn show_button(button: &NSButton, press: &Press) {
    set_title(button, &press.label);
    button.setEnabled(!press.is_off);
    button.setHidden(press.is_hidden);
}

impl Body {
    fn new(look: Look, window: &'static str, view: &View) -> Self {
        let sheet = Room::new(look.here);
        let all = parts(view);
        let mut cards: Vec<Card> = Vec::new();
        for (n, (part, _)) in all.iter().enumerate().filter(|(_, (part, _))| is_titled(part)) {
            match cards.last_mut() {
                Some(card) if card.last + 1 == n && is_titled(part) => {
                    card.last = n;
                    card.lines.push(separator(look));
                }
                _ => cards.push(Card { first: n, last: n, back: back(look), lines: Vec::new() }),
            }
        }
        for card in &cards {
            sheet.addSubview(&card.back);
            for line in &card.lines {
                sheet.addSubview(line);
            }
        }
        let made: Vec<_> = all.iter().map(|(part, in_middle)| Made::new(look, window, part, *in_middle)).collect();
        for one in made.iter().flat_map(Made::views) {
            sheet.addSubview(one);
        }
        let dot = |n: usize, page: usize| {
            let dot = look.image(look.symbol("circle.fill", 6.0).as_deref());
            dot.setContentTintColor(Some(&*if n == page { NSColor::labelColor() } else { NSColor::tertiaryLabelColor() }));
            dot
        };
        let buttons = view.buttons.iter().map(|press| {
            let button = look.button(&press.label);
            if press.is_main {
                look.make_main(&button);
            }
            let id = press.id;
            on_act(&button, move || tell(window, id, Event::Pressed));
            button
        });
        Self {
            scroll: scrolling(look, &sheet),
            sheet,
            made,
            cards,
            dots: view.dots.map(|(page, all)| (0..all).map(|n| dot(n, page)).collect()).unwrap_or_default(),
            note: look.line(&view.note, 11.0, false, Ink::Second),
            buttons: buttons.collect(),
        }
    }

    fn footer(&self, scale: f64) -> f64 {
        let tallest = self.buttons.iter().map(|button| size_of(button).1).fold(0.0, f64::max);
        let is_empty = self.buttons.is_empty() && self.dots.is_empty() && self.note.stringValue().length() == 0;
        if is_empty { EDGE * scale } else { tallest.max(16.0 * scale) + 36.0 * scale }
    }

    /// The height of each part and the gaps between them.
    fn heights(&self, look: Look, view: &View, width: f64, picture: f64) -> (Vec<f64>, Vec<f64>) {
        let all = parts(view);
        let heights: Vec<_> = self.made.iter().zip(&all).map(|(made, (part, _))| made.height(look, part, width, picture)).collect();
        let is_within = |n: usize| self.cards.iter().any(|card| (card.first..card.last).contains(&n));
        let gap = |n: usize| if heights[n] == 0.0 || is_within(n) { 0.0 } else { self.made[n].gap() * look.scale };
        let gaps = (0..heights.len().saturating_sub(1)).map(gap).collect();
        (heights, gaps)
    }
}

impl Window {
    fn new(start: Small, here: MainThreadMarker, view: &View) -> Self {
        let look = look_of(here, start.is_right_to_left, start.scale, view);
        let (id, press_keys, wanted_scale) = (start.id, RefCell::new(start.press_keys.clone()), Cell::new(start.scale));
        let mut style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        if view.smallest.is_some() {
            style |= NSWindowStyleMask::Resizable | NSWindowStyleMask::Miniaturizable;
        }
        if view.is_in_corner {
            style |= NSWindowStyleMask::NonactivatingPanel;
        }
        let this = Pane::alloc(here).set_ivars(id);
        // SAFETY: the usual start of a window. It is not released when it closes, because we have it.
        let window: Retained<Pane> = unsafe {
            let window: Retained<Pane> =
                msg_send![super(this), initWithContentRect: NSRect::ZERO, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false];
            window.setReleasedWhenClosed(false);
            window
        };
        // A panel goes away with its program otherwise.
        window.setHidesOnDeactivate(false);
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        // Once a window has a first place for the keyboard, macOS no longer finds the order for Tab by itself.
        window.setAutorecalculatesKeyViewLoop(true);
        window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::MoveToActiveSpace);
        if view.stays_on_top || view.is_in_corner {
            window.setLevel(NSFloatingWindowLevel);
        }
        window.setTitle(&NSString::from_str(&view.title));
        set_dark(&window, start.dark);
        window.setMovableByWindowBackground(view.moves_anywhere);
        let parts = WindowParts {
            // The app decides, and then calls `close`.
            closes: Some(Box::new(move || {
                later(move || tell(id, "", Event::Closing));
                false
            })),
            closed: Some(Rc::new(move || closed(id))),
            // By then it is known which window has the keyboard.
            left: Some(Rc::new(move || later(move || with(id, Window::left)))),
            ..WindowParts::default()
        };
        Watcher::watch(&window, parts);
        let room = Room::new(here);
        window.setContentView(Some(&room));
        room.set_place(move |_| with(id, Window::place));
        Self {
            start, look: Cell::new(look), press_keys, wanted_scale, window, room, body: RefCell::new(None), shown: RefCell::default(), opened: Instant::now(), timer: RefCell::new(None),
            picture: Cell::new(0.0),
        }
    }

    /// Tells the app, and shows what became of it. The app can close the window meanwhile.
    fn tell(&self, part: &str, event: Event) {
        self.shown.borrow_mut().was_used(part, &event);
        self.start.panel.event(part, event);
        refresh(self.start.id);
    }

    fn left(&self) {
        let window = &self.window;
        // A question or a list of this window is still this window.
        let own = NSApplication::sharedApplication(self.look.get().here).keyWindow().and_then(|key| key.parentWindow());
        let is_own = own.is_some_and(|parent| std::ptr::addr_eq(&*parent, &**window));
        if !window.isKeyWindow() && !window.isMiniaturized() && window.attachedSheet().is_none() && !is_own {
            self.tell("", Event::Left);
        }
    }

    /// Everything of a page.
    fn build(&self, view: View) {
        keys::stop();
        let scale = self.look.get().scale;
        if let Some((width, height)) = view.smallest {
            self.window.setContentMinSize(NSSize::new(f64::from(width) * scale, f64::from(height) * scale));
        }
        for old in self.room.subviews() {
            old.removeFromSuperview();
        }
        let body = Body::new(self.look.get(), self.start.id, &view);
        self.room.addSubview(&body.scroll);
        self.room.addSubview(&body.note);
        for dot in &body.dots {
            self.room.addSubview(dot);
        }
        for button in &body.buttons {
            self.room.addSubview(button);
        }
        for (made, (part, _)) in body.made.iter().zip(parts(&view)) {
            made.show(self.look.get(), &self.window, part);
        }
        for (button, press) in body.buttons.iter().zip(&view.buttons) {
            show_button(button, press);
        }
        self.body.replace(Some(body));
        self.shown.replace(view);
        self.show_picture();
        self.place();
    }

    /// Only what is different.
    fn fill(&self) {
        let view = self.start.panel.view();
        let is_other = {
            let shown = self.shown.borrow();
            view.page != shown.page || parts(&view).len() != parts(&shown).len() || view.buttons.len() != shown.buttons.len()
        };
        if is_other {
            self.build(view);
            return self.focus_first();
        }
        let old = self.shown.replace(view.clone());
        if old != view {
            if let Some(body) = &*self.body.borrow() {
                for ((made, (part, _)), (was, _)) in body.made.iter().zip(parts(&view)).zip(parts(&old)) {
                    if part != was {
                        made.show(self.look.get(), &self.window, part);
                    }
                }
                for (button, press) in body.buttons.iter().zip(&view.buttons) {
                    show_button(button, press);
                }
                set_text(&body.note, &view.note);
            }
            self.place();
        }
        self.show_picture();
    }

    /// Comes back when something moves or counts by itself.
    fn tick(&self) {
        let id = self.start.id;
        let next = self.start.panel.changes_in(self.opened.elapsed().as_secs_f64());
        self.timer.replace(next.map(|seconds| Timer::after(seconds.max(0.01), move || refresh(id))));
    }

    fn width(&self) -> f64 {
        f64::from(self.shown.borrow().width) * self.look.get().scale
    }

    fn show_picture(&self) {
        let body = self.body.borrow();
        let Some(view) = body.iter().flat_map(|body| &body.made).find_map(|made| if let Made::Picture(view) = made { Some(view) } else { None }) else {
            return;
        };
        let dots = (self.width() - 2.0 * EDGE * self.look.get().scale) * self.window.backingScaleFactor();
        let Some(picture) = self.start.panel.picture(dots as i32, self.opened.elapsed().as_secs_f64()) else { return };
        self.picture.set(f64::from(picture.height) / f64::from(picture.width.max(1)));
        if let (Some(layer), Some(image)) = (view.layer(), bits(&picture)) {
            // SAFETY: a layer shows an image like this.
            unsafe { layer.setContents(Some((*image).as_ref())) };
        }
    }

    /// The height it wants to have.
    fn height(&self) -> f64 {
        let (look, view) = (self.look.get(), self.shown.borrow());
        view.height.map(|height| f64::from(height) * look.scale).unwrap_or_else(|| {
            self.body.borrow().as_ref().map_or(0.0, |body| {
                let (heights, gaps) = body.heights(look, &view, self.width() - 2.0 * EDGE * look.scale, self.picture.get());
                (heights.iter().chain(&gaps).sum::<f64>() + 16.0 * look.scale + body.footer(look.scale)).ceil()
            })
        })
    }

    /// As large as it wants to be, in the middle of the screen or in its corner.
    fn settle(&self) {
        // It stays where it is when what it shows changes.
        let screen = self.window.screen().filter(|_| self.window.isVisible()).or_else(|| pointed_screen(self.look.get().here));
        let Some(free) = screen.map(|screen| screen.visibleFrame()) else { return };
        let look = self.look.get();
        let fits = scale_that_fits(look.scale, self.height() / look.scale, free.size.height);
        if fits < look.scale {
            self.look.set(Look { scale: fits, ..look });
            let view = self.shown.borrow().clone();
            self.build(view);
        }
        let (width, height, in_corner) = (self.width(), self.height(), self.shown.borrow().is_in_corner);
        let whole = self.window.frameRectForContentRect(ns(Area::new(0.0, 0.0, width, height))).size;
        let size = NSSize::new(whole.width.min(free.size.width), whole.height.min(free.size.height));
        // The bottom of the screen is 0.
        let at = if in_corner {
            NSPoint::new(free.origin.x + free.size.width - size.width - 16.0, free.origin.y + 16.0)
        } else {
            NSPoint::new(free.origin.x + (free.size.width - size.width) / 2.0, free.origin.y + (free.size.height - size.height) / 2.0)
        };
        self.window.setFrame_display(NSRect::new(at, size), false);
        self.place();
    }

    fn place(&self) {
        let look = self.look.get();
        let scale = look.scale;
        let all = self.room.bounds().size;
        let (body, view) = (self.body.borrow(), self.shown.borrow());
        let Some(body) = body.as_ref().filter(|_| all.width > 1.0) else { return };
        let (edge, footer) = (EDGE * scale, body.footer(scale));
        let high_room = (all.height - footer).max(1.0);
        body.scroll.setFrame(ns(Area::new(0.0, 0.0, all.width, high_room)));

        let all_parts = parts(&view);
        let width = all.width - 2.0 * edge;
        let (heights, gaps) = body.heights(look, &view, width, self.picture.get());
        let grows = all_parts.iter().position(|(part, _)| matches!(part, Part::Field(Field { grows: true, .. })));
        let above = 16.0 * scale;
        let (places, height) = column(&heights, &gaps, grows, high_room - above);
        let is_middle = matches!(view.body[..], [Part::Middle(_)]);
        let top = if is_middle { ((high_room - height) / 2.0).max(above) } else { above };
        body.sheet.setFrameSize(NSSize::new(all.width, (top + height).max(high_room)));
        let area = |n: usize| Area::new(edge, top + places[n].0, width, places[n].1);
        for (n, (made, (_, in_middle))) in body.made.iter().zip(&all_parts).enumerate() {
            made.place(look, *in_middle, area(n));
        }
        for card in &body.cards {
            let (first, last) = (area(card.first), area(card.last));
            put(&card.back, Area { h: last.y + last.h - first.y, ..first });
            for (n, line) in card.lines.iter().enumerate() {
                let inset = crate::places::SIDE * scale;
                line.setFrame(ns(Area::new(edge + inset, area(card.first + n + 1).y - 0.5, width - 2.0 * inset, 1.0)));
            }
        }

        let at = |view: &NSView, x: f64, w: f64, h: f64| {
            put(view, Area::new(x, (high_room + 16.0 * scale + (footer - 36.0 * scale - h) / 2.0).round(), w, h).turned(look.turn, all.width));
        };
        let mut end = all.width - edge;
        for button in body.buttons.iter().rev().filter(|button| !button.isHidden()) {
            let (w, h) = size_of(button);
            let w = w.max(80.0 * scale);
            end -= w;
            at(button, end, w, h);
            end -= 8.0 * scale;
        }
        let mut start = edge;
        for dot in &body.dots {
            at(dot, start, 10.0 * scale, 10.0 * scale);
            start += 14.0 * scale;
        }
        at(&body.note, start, (end - start).max(1.0), size_of(&body.note).1);
    }

    fn focus_first(&self) {
        let body = self.body.borrow();
        let Some(body) = &*body else { return };
        let field = body.made.iter().find_map(|made| -> Option<&NSView> {
            match made {
                Made::Field { text, .. } => Some(text),
                Made::Short { field, .. } => Some(field),
                _ => None,
            }
        });
        let main = self.shown.borrow().buttons.iter().position(|press| press.is_main);
        let first = field.or_else(|| body.buttons.get(main?).map(|button| -> &NSView { button }));
        // A button only takes the keyboard when the user turned that on for the whole Mac. Enter presses the main one
        // anyway.
        if let Some(first) = first.filter(|first| first.canBecomeKeyView()) {
            self.window.makeFirstResponder(Some(first));
        }
    }

    // Shortcuts

    fn hear(&self, id: &'static str) {
        let of_part = |body: &Body| {
            let view = self.shown.borrow();
            let found = body.made.iter().zip(parts(&view)).find_map(|(made, (part, _))| match (made, part) {
                (Made::Row { knob: Knob::Shortcut(button), .. }, Part::Row { id: other, .. }) if *other == id => Some(button.clone()),
                (Made::Line(knobs), Part::Line(items)) => knobs.iter().zip(items).find_map(|(knob, item)| match knob {
                    Knob::Shortcut(button) if item.id == id => Some(button.clone()),
                    _ => None,
                }),
                _ => None,
            });
            found
        };
        let Some(button) = self.body.borrow().as_ref().and_then(of_part) else { return };
        let (window, of) = (self.start.id, button.clone());
        let back = move || {
            with(window, |window| {
                if let Some(keys) = window.keys_of(id) {
                    set_title(&of, &keys);
                }
            });
        };
        keys::hear(&button, &self.press_keys.borrow(), back, move |modifiers, key| {
            later(move || tell(window, id, Event::Keys(modifiers, key)));
        });
    }

    /// The shortcut that a part shows when it does not wait for one.
    fn keys_of(&self, id: &str) -> Option<String> {
        parts(&self.shown.borrow()).into_iter().find_map(|(part, _)| match part {
            Part::Row { id: other, control: Control::Shortcut(keys), .. } if *other == id => Some(keys.clone()),
            Part::Line(items) => items.iter().find_map(|item| match &item.control {
                Control::Shortcut(keys) if item.id == id => Some(keys.clone()),
                _ => None,
            }),
            _ => None,
        })
    }
}
