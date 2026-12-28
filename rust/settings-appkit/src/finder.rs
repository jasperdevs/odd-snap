//! A list of choices that is so long that it has a field to search in it.

use crate::later::{guarded, later};
use crate::look::{announce, high as high_of, Ink, Look};
use crate::places::{Area, SIDE};
use crate::views::{as_view, on_typing, put, size_of, List, Room, Rows, Typing};
use objc2::rc::{Retained, Weak};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{ns_string, NSIndexSet, NSObject, NSRect, NSRectEdge, NSSize, NSString};
use oddsnap_pages::matching;
use std::cell::RefCell;
use std::rc::Rc;

type Open = Rc<dyn Fn()>;

pub struct LongParts {
    /// What can be typed instead of the name of each.
    codes: Vec<String>,
    /// Is there when nothing fits.
    none: String,
    open: RefCell<Option<Open>>,
}

define_class!(
    /// Looks like every other list of choices, and opens something else.
    #[unsafe(super(NSPopUpButton, NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = LongParts]
    pub struct LongList;

    impl LongList {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _: &NSEvent) {
            self.open();
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            const OPENS: [u16; 3] = [49, 125, 126];
            if OPENS.contains(&event.keyCode()) {
                self.open();
            } else {
                // SAFETY: the same method of the button.
                let _: () = unsafe { msg_send![super(self), keyDown: event] };
            }
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            self.open();
            true
        }

        #[unsafe(method(accessibilityPerformShowMenu))]
        fn show_menu(&self) -> bool {
            self.open();
            true
        }
    }
);

impl LongList {
    pub fn new(here: MainThreadMarker, codes: Vec<String>, none: String) -> Retained<Self> {
        let this = Self::alloc(here).set_ivars(LongParts { codes, none, open: RefCell::new(None) });
        // SAFETY: the usual start of this kind of button.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO, pullsDown: false] }
    }

    /// `chosen` runs after another one was chosen.
    pub fn listen(&self, look: Look, chosen: impl Fn() + 'static) {
        let (chosen, list) = (Rc::new(chosen), Weak::from(self));
        self.ivars().open.replace(Some(Rc::new(move || {
            if let Some(list) = list.load() {
                open(&list, look, chosen.clone());
            }
        })));
    }

    fn open(&self) {
        let open = self.ivars().open.borrow().clone();
        if let Some(open) = open.filter(|_| self.isEnabled()) {
            guarded(|| open());
        }
    }
}

struct Found {
    look: Look,
    titles: Vec<String>,
    shown: RefCell<Vec<usize>>,
}

impl Rows for Found {
    fn count(&self) -> usize {
        self.shown.borrow().len()
    }

    fn height(&self, _: usize) -> f64 {
        24.0 * self.look.scale
    }

    fn view(&self, n: usize) -> Retained<NSView> {
        let room = Room::new(self.look.here);
        let label = self.look.line(&self.titles[self.shown.borrow()[n]], 13.0, false, Ink::First);
        room.addSubview(&label);
        room.set_place(move |size| {
            let high = size_of(&label).1;
            put(&label, Area::new(SIDE / 2.0, ((size.height - high) / 2.0).round(), size.width - SIDE, high));
        });
        as_view(&*room)
    }
}

fn open(button: &Retained<LongList>, look: Look, chosen: Rc<impl Fn() + 'static>) {
    let titles: Vec<String> = button.itemTitles().iter().map(|title| title.to_string()).collect();
    let found = Rc::new(Found { look, shown: RefCell::new((0..titles.len()).collect()), titles });
    let list = List::new(look.here, found.clone(), false);
    list.setStyle(NSTableViewStyle::Inset);
    let field = NSSearchField::new(look.here);
    look.fit(&field);
    look.align(&field);
    let scroll = crate::page::scrolling(look, &list);
    let room = Room::new(look.here);
    room.addSubview(&field);
    room.addSubview(&scroll);
    let none = look.label(&button.ivars().none, 11.0, false, Ink::Second);
    none.setHidden(true);
    room.addSubview(&none);
    {
        let (field, scroll, none) = (field.clone(), scroll.clone(), none.clone());
        room.set_place(move |size| {
            let high = size_of(&field).1;
            put(&field, Area::new(SIDE, SIDE, size.width - 2.0 * SIDE, high));
            let top = high + 2.0 * SIDE;
            put(&scroll, Area::new(0.0, top, size.width, size.height - top));
            let wide = size.width - 2.0 * SIDE;
            put(&none, Area::new(SIDE, top, wide, high_of(&none, wide)));
        });
    }
    let holder = NSViewController::new(look.here);
    holder.setView(&room);
    let popover = NSPopover::new(look.here);
    popover.setBehavior(NSPopoverBehavior::Transient);
    popover.setContentViewController(Some(&holder));
    popover.setContentSize(NSSize::new(280.0 * look.scale, 340.0 * look.scale));

    let take = {
        let (found, list, button, popover) = (found.clone(), Weak::from(&*list), button.clone(), Weak::from(&*popover));
        Rc::new(move || {
            let row = list.load().and_then(|list| usize::try_from(list.selectedRow()).ok());
            let Some(n) = row.and_then(|row| found.shown.borrow().get(row).copied()) else { return };
            button.selectItemAtIndex(n as isize);
            if let Some(popover) = popover.load() {
                popover.close();
            }
            chosen();
        })
    };
    {
        let take = take.clone();
        crate::views::on_act(&list, move || take());
    }
    let (of_changed, of_keys) = (Weak::from(&*list), Weak::from(&*list));
    let (text, shown, codes) = (Weak::from(&*field), found.clone(), button.ivars().codes.clone());
    let of_escape = Weak::from(&*popover);
    on_typing(
        &field,
        Typing {
            changed: Some(Rc::new(move || {
                let (Some(text), Some(list)) = (text.load(), of_changed.load()) else { return };
                let all = shown.titles.iter().zip(&codes).map(|(title, code)| (&**title, &**code));
                let left = matching(all, &text.stringValue().to_string());
                if none.isHidden() == left.is_empty() {
                    none.setHidden(!left.is_empty());
                    if let Some(window) = none.window().filter(|_| left.is_empty()) {
                        announce(&window, &none.stringValue().to_string());
                    }
                }
                shown.shown.replace(left);
                list.reloadData();
                choose(&list, 0);
            })),
            command: Some(Box::new(move |command| {
                let Some(list) = of_keys.load() else { return false };
                if command == sel!(moveDown:) {
                    choose(&list, list.selectedRow() + 1);
                } else if command == sel!(moveUp:) {
                    choose(&list, (list.selectedRow() - 1).max(0));
                } else if command == sel!(insertNewline:) {
                    let take = take.clone();
                    later(move || take());
                } else if command == sel!(cancelOperation:) {
                    if let Some(popover) = of_escape.load() {
                        popover.close();
                    }
                } else {
                    return false;
                }
                true
            })),
            ..Typing::default()
        },
    );
    popover.showRelativeToRect_ofView_preferredEdge(button.bounds(), button, NSRectEdge::MaxY);
    choose(&list, button.indexOfSelectedItem());
    if let Some(window) = room.window() {
        window.makeFirstResponder(Some(&field));
    }
    field.setPlaceholderString(Some(ns_string!("")));
    field.setAccessibilityLabel(NSAccessibility::accessibilityLabel(&***button).as_deref().or(Some(&NSString::new())));
}

/// Marks this row, as long as there is one.
pub fn choose(list: &NSTableView, row: isize) {
    if row >= 0 && row < list.numberOfRows() {
        list.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row as usize), false);
        list.scrollRowToVisible(row);
    }
}
