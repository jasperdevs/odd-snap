use super::events::wait_until;
use super::kit::{main_thread, place_of, space};
use super::rules::keys::equivalent;
use super::rules::places::{menu_place, Area};
use super::surface::{self, Lowered};
use super::symbols;
use crate::events::Handle;
use crate::menu::{Corner, Entry, Row};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::NSString;
use oddsnap_core::geometry::{menu_top, Point};
use oddsnap_core::look::Look;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Gets the `id` of what was chosen.
type Chosen = Box<dyn Fn(usize)>;

define_class!(
    // SAFETY: an NSObject asks nothing of those that build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapMenuListener"]
    #[ivars = Chosen]
    pub struct MenuListener;

    unsafe impl NSObjectProtocol for MenuListener {}

    impl MenuListener {
        #[unsafe(method(chose:))]
        fn chose(&self, item: &NSMenuItem) {
            super::kit::guarded((), || self.ivars()(item.tag() as usize));
        }
    }
);

impl MenuListener {
    pub fn new(main: MainThreadMarker, chosen: Chosen) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(chosen);
        // SAFETY: how every NSObject is made.
        unsafe { msg_send![super(this), init] }
    }
}

/// `listener` has to stay as long as the menu.
pub fn fill(menu: &NSMenu, rows: &[Row], listener: &MenuListener) {
    let main = main_thread();
    menu.removeAllItems();
    // Or macOS decides by itself what can be chosen.
    menu.setAutoenablesItems(false);
    for row in rows {
        match row {
            Row::Entry(entry) => menu.addItem(&item(main, entry, listener)),
            Row::Line => menu.addItem(&NSMenuItem::separatorItem(main)),
            Row::Group(text, entries) => {
                let group = NSMenuItem::new(main);
                group.setTitle(&NSString::from_str(text));
                let inside = NSMenu::new(main);
                inside.setAutoenablesItems(false);
                entries.iter().for_each(|entry| inside.addItem(&item(main, entry, listener)));
                group.setSubmenu(Some(&inside));
                menu.addItem(&group);
            }
        }
    }
}

fn item(main: MainThreadMarker, entry: &Entry, listener: &MenuListener) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(main);
    item.setTitle(&NSString::from_str(&entry.text));
    item.setTag(entry.id as isize);
    item.setEnabled(!entry.is_off);
    item.setState(if entry.is_chosen { NSControlStateValueOn } else { NSControlStateValueOff });
    item.setImage(entry.icon.and_then(symbols::for_menu).as_deref());
    if let Some((key, held)) = equivalent(&entry.shortcut) {
        item.setKeyEquivalent(&NSString::from_str(key.encode_utf8(&mut [0; 4])));
        item.setKeyEquivalentModifierMask(NSEventModifierFlags(held));
    }
    // SAFETY: the listener has this method, and stays as long as the menu.
    unsafe {
        item.setTarget(Some(listener));
        item.setAction(Some(sel!(chose:)));
    }
    item
}

thread_local! {
    static OPEN: RefCell<Option<Retained<NSMenu>>> = const { RefCell::new(None) };
}

/// macOS may say what was chosen a moment after the menu is gone.
const PATIENCE: Duration = Duration::from_millis(300);

pub fn show(owner: Handle, rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look) -> Option<usize> {
    let main = main_thread();
    let chosen = std::rc::Rc::new(std::cell::Cell::new(0));
    let tell = chosen.clone();
    let listener = MenuListener::new(main, Box::new(move |id| tell.set(id)));
    let menu = NSMenu::new(main);
    fill(&menu, rows, &listener);
    menu.setAppearance(surface::appearance(look.is_dark()).as_deref());
    menu.setUserInterfaceLayoutDirection(if right_to_left { NSUserInterfaceLayoutDirection::RightToLeft } else { NSUserInterfaceLayoutDirection::LeftToRight });
    let (space, size) = (space(), menu.size());
    let (x, y) = menu_place((size.width, size.height), (space.length(at.x), space.length(at.y)), corner, right_to_left);
    let mut place = place_of(space.flipped(Area { x, y, w: 0.0, h: 0.0 })).origin;
    // macOS would leave its last rows below the screen, behind an arrow.
    let is_on = |(from, size): (f64, f64), at: f64| (from..=from + size).contains(&at);
    let screens = NSScreen::screens(main);
    let screen = screens.iter().map(|screen| screen.frame()).find(|area| is_on((area.origin.x, area.size.width), space.length(at.x)) && is_on((area.origin.y, area.size.height), place.y));
    if let Some(screen) = screen {
        place.y = menu_top(place.y, size.height, (screen.origin.y, screen.origin.y + screen.size.height));
    }
    OPEN.set(Some(menu.clone()));
    let lowered = Lowered::below_menus();
    let was_chosen = menu.popUpMenuPositioningItem_atLocation_inView(None, place, None);
    drop(lowered);
    OPEN.set(None);
    if was_chosen {
        let start = Instant::now();
        wait_until(&|| chosen.get() != 0 || start.elapsed() > PATIENCE);
    }
    surface::lose_mouse(owner);
    Some(chosen.get()).filter(|id| *id != 0)
}

pub fn close() {
    if let Some(menu) = OPEN.with_borrow(Clone::clone) {
        menu.cancelTracking();
    }
}
