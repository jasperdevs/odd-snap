use super::events::happen;
use super::kit::{for_appkit, guarded, main_thread, whole};
use super::menu::{fill, MenuListener};
use super::rules::icon;
use super::surface::Lowered;
use crate::events::{post, Event, Mouse};
use crate::menu::Row;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSBundle, NSError, NSString, NSUUID};
use objc2_user_notifications::*;

struct Parts {
    icon: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
}

define_class!(
    // SAFETY: an NSObject asks nothing of those that build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapTrayListener"]
    #[ivars = Parts]
    struct TrayListener;

    unsafe impl NSObjectProtocol for TrayListener {}

    impl TrayListener {
        #[unsafe(method(clicked:))]
        fn clicked(&self, _: &NSStatusBarButton) {
            guarded((), || self.click());
        }
    }
);

impl TrayListener {
    fn click(&self) {
        let event = super::kit::app().currentEvent();
        let kind = event.as_ref().map_or(NSEventType::LeftMouseUp, |event| event.r#type());
        let is_held = |flag| event.as_ref().is_some_and(|event| event.modifierFlags().contains(flag));
        match kind {
            NSEventType::OtherMouseUp => happen(Event::Click(Mouse::Middle)),
            NSEventType::RightMouseUp => self.open(),
            _ if is_held(NSEventModifierFlags::Control) => self.open(),
            _ => happen(Event::Click(Mouse::Left)),
        }
    }

    /// The icon only has its menu while that is open. Otherwise it would also open with the left button.
    fn open(&self) {
        happen(Event::MenuOpens);
        let Parts { icon, menu } = self.ivars();
        if menu.numberOfItems() == 0 {
            return;
        }
        let _lowered = Lowered::below_menus();
        icon.setMenu(Some(menu));
        if let Some(button) = icon.button(main_thread()) {
            // SAFETY: it needs nobody who asks for it.
            unsafe { button.performClick(None) };
        }
        icon.setMenu(None);
    }
}

pub struct Tray {
    icon: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    _listener: Retained<TrayListener>,
    chooser: Retained<MenuListener>,
}

/// In points, as high as the symbols of macOS beside it.
const SIDE: f64 = 18.0;

impl Tray {
    pub fn new(tip: &str) -> Self {
        let main: MainThreadMarker = main_thread();
        let icon = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        icon.setVisible(false);
        let menu = NSMenu::new(main);
        let listener = TrayListener::alloc(main).set_ivars(Parts { icon: icon.clone(), menu: menu.clone() });
        // SAFETY: how every NSObject is made.
        let listener: Retained<TrayListener> = unsafe { msg_send![super(listener), init] };
        if let Some(button) = icon.button(main) {
            // SAFETY: the listener has this method, and stays as long as the icon.
            unsafe {
                button.setTarget(Some(&listener));
                button.setAction(Some(sel!(clicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp | NSEventMask::OtherMouseUp);
        }
        let chooser = MenuListener::new(main, Box::new(|id| post(move || happen(Event::Chosen(id)))));
        let mut this = Self { icon, menu, _listener: listener, chooser };
        this.change(tip, false);
        this
    }

    pub fn add(&self) {
        self.icon.setVisible(true);
    }

    pub fn change(&mut self, tip: &str, dot: bool) {
        let Some(button) = self.icon.button(main_thread()) else { return };
        button.setToolTip(Some(&NSString::from_str(tip)));
        button.setAccessibilityLabel(Some(&NSString::from_str(tip)));
        if let Some(picture) = whole(&icon::draw(dot)) {
            let image = for_appkit(&picture, SIDE, SIDE);
            image.setTemplate(true);
            button.setImage(Some(&image));
        }
    }

    /// As the C# app has it on a Mac: without icons and shortcuts.
    pub fn set_menu(&self, rows: Vec<Row>) {
        fill(&self.menu, &rows, &self.chooser);
    }

    pub fn tell(&self, title: &str, text: &str) {
        // Only a program in a bundle has notifications. Without one, asking for them ends the program.
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return;
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let (to, title, text) = (center.clone(), NSString::from_str(title), NSString::from_str(text));
        let answered = RcBlock::new(move |allowed: Bool, _: *mut NSError| {
            if allowed.as_bool() {
                let content = UNMutableNotificationContent::new();
                content.setTitle(&title);
                content.setBody(&text);
                let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSUUID::UUID().UUIDString(), &content, None);
                to.addNotificationRequest_withCompletionHandler(&request, None);
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &answered);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.icon);
    }
}
