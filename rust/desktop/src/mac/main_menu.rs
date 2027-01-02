//! The menu of the program. It is never seen, because OddSnap has no menu bar. But without it nothing hears the shortcuts to
//! copy, paste, close and quit, in windows of OddSnap and in those of macOS.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

fn item(main: MainThreadMarker, title: &str, action: Sel, key: &str) -> Retained<NSMenuItem> {
    // SAFETY: whoever has the keyboard has the method, or the item does nothing.
    unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &NSString::from_str(title), Some(action), &NSString::from_str(key)) }
}

pub fn make(main: MainThreadMarker, app: &NSApplication) {
    let (all, top, edit) = (NSMenu::new(main), NSMenuItem::new(main), NSMenu::new(main));
    // The first menu belongs to the program.
    let (first, own) = (NSMenuItem::new(main), NSMenu::new(main));
    own.addItem(&item(main, "Quit OddSnap", sel!(oddsnapQuits:), "q"));
    first.setSubmenu(Some(&own));
    all.addItem(&first);
    // A large letter means Shift too.
    for (title, action, key) in [
        ("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"),
        ("Select all", sel!(selectAll:), "a"), ("Close", sel!(performClose:), "w"), ("Minimize", sel!(performMiniaturize:), "m"),
    ] {
        edit.addItem(&item(main, title, action, key));
    }
    top.setSubmenu(Some(&edit));
    all.addItem(&top);
    app.setMainMenu(Some(&all));
}
