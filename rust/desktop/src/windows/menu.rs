//! Menus of Windows itself, so the keys and screen readers work as in every program, but the rows are drawn here.

use super::letters::SystemFonts;
use super::long::{GetClassLongPtrW, GetWindowLongPtrW, SetClassLongPtrW, SetWindowLongPtrW};
use super::picture::Picture;
use super::surface::of;
use crate::handle::Handle;
use crate::menu::{Corner, Entry, Row};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::icons::{render, IconCache, TO_LEFT, TO_RIGHT};
use oddsnap_core::look::{Color, Look, CONTROL_RADIUS};
use oddsnap_core::text::{Fonts, Style};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GetLastError, SetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Only documented by those who use it, but every version of Windows 11 and the later ones of 10 have it.
fn follow_the_look_of_windows() {
    type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemes = unsafe extern "system" fn();
    type Any = unsafe extern "system" fn() -> isize;
    // SAFETY: the two calls have these arguments since version 1903, and 135 took a BOOL before that, for which 1 is fine.
    unsafe {
        let library = LoadLibraryW(super::wide("uxtheme.dll").as_ptr());
        if library.is_null() {
            return;
        }
        if let (Some(set), Some(flush)) = (GetProcAddress(library, 135 as *const u8), GetProcAddress(library, 136 as *const u8)) {
            std::mem::transmute::<Any, SetPreferredAppMode>(set)(1);
            std::mem::transmute::<Any, FlushMenuThemes>(flush)();
        }
    }
}

const ROW: i32 = 32;
const LINE: i32 = 9;
const ICON: i32 = 20;
const NARROWEST: i32 = 240;
/// Windows itself leaves this much around the rows.
const EDGE: i32 = 3;
/// And it adds this for a check mark that is not there.
const CHECK: i32 = 13;

/// What Windows keeps for each row. It begins as `MSAAMENUINFO`, where screen readers find the text of a row that is not
/// drawn by Windows.
#[repr(C)]
struct Item {
    signature: u32,
    length: u32,
    text_for_readers: *const u16,
    text: Vec<u16>,
    row: Row,
    /// Another row of the same menu has a picture.
    has_icons: bool,
}

/// Windows keeps where each one is, so they must not move when another is added.
type Items = Vec<Box<Item>>;

impl Item {
    fn new(row: &Row, has_icons: bool) -> Box<Self> {
        let text = super::wide(&match row {
            Row::Entry(entry) => label(entry),
            Row::Group(name, _) => name.replace('&', "&&"),
            Row::Line => String::new(),
        });
        let text_for_readers = text.as_ptr();
        Box::new(Self { signature: 0xAA0D_F00D, length: text.len() as u32 - 1, text_for_readers, text, row: row.clone(), has_icons })
    }
}

/// The menu that is open.
struct Open {
    /// The window procedure of the owner, which gets everything that is not about the menu.
    before: WNDPROC,
    look: Look,
    right_to_left: bool,
    fonts: SystemFonts,
    icons: IconCache,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// The window procedure of Windows for menus.
    static OF_MENUS: Cell<isize> = const { Cell::new(0) };
}

fn label(entry: &Entry) -> String {
    // A single & would underline the next letter.
    let text = entry.text.replace('&', "&&");
    if entry.shortcut.is_empty() { text } else { format!("{text}\t{}", entry.shortcut) }
}

fn has_icon(row: &Row) -> bool {
    matches!(row, Row::Entry(Entry { icon: Some(_), .. }))
}

impl Open {
    fn style(&self) -> Style {
        Style::plain(14.0 * self.look.scale)
    }

    fn size(&mut self, item: &Item) -> (i32, i32) {
        let style = self.style();
        let px = |size| self.look.px(size);
        let (text, shortcut) = match &item.row {
            Row::Line => return (0, px(LINE)),
            Row::Entry(entry) => (&entry.text, entry.shortcut.as_str()),
            Row::Group(name, _) => (name, ""),
        };
        let (around, narrowest, lowest) = (px(if item.has_icons { 124 } else { 76 }), px(NARROWEST), px(ROW));
        let (wide, high) = self.fonts.measure(text, &style);
        let beside = if shortcut.is_empty() { 0 } else { self.fonts.measure(shortcut, &style).0 };
        ((wide + beside + around).max(narrowest) - 2 * EDGE - px(CHECK), lowest.max(high + self.look.px(12)))
    }

    /// As in `drawn_menu`, with the measures of the menus on Windows. `size` is that of the row.
    fn draw(&mut self, pixels: &mut [u32], size: (i32, i32), item: &Item, is_selected: bool) {
        let (look, style, right_to_left) = (self.look, self.style(), self.right_to_left);
        let (w, h) = size;
        let all = Rect::new(0, 0, w, h);
        let mut to = Canvas::new(pixels, w, h, all);
        to.fill(all, look.surface);
        // The same place from the other side, in a language that begins there.
        let turned = |x: i32, wide: i32| if right_to_left { w - x - wide } else { x };
        let middle = |high: i32| (h - high) / 2;
        let start = look.px(if item.has_icons { 44 } else { 12 }) - EDGE;
        let end = look.px(12) - EDGE;
        let nothing = Entry::default();
        let (entry, text) = match &item.row {
            Row::Line => {
                let line = w - start - end;
                return to.fill(Rect::new(turned(start, line), middle(1), line, look.px(1)), look.ink(20, 20));
            }
            Row::Entry(entry) => (entry, &entry.text),
            Row::Group(name, _) => (&nothing, name),
        };
        let back = Rect::edges(look.px(4) - EDGE, look.px(2), w - look.px(4) + EDGE, h - look.px(2));
        if is_selected && !entry.is_off || entry.is_chosen {
            to.hover(back, look.px(CONTROL_RADIUS) as f32, &look);
        }
        if entry.is_chosen {
            let (wide, high) = (look.px(3), look.px(16));
            to.fill_round(Rect::new(turned(back.x, wide), middle(high), wide, high), wide as f32 / 2.0, look.accent);
        }
        let ink = if entry.is_off { look.muted } else { look.text };
        if let Some(icon) = entry.icon {
            let size = look.px(ICON);
            to.fill_mask(self.icons.get(icon, entry.is_chosen, size), Rect::new(turned(end, size), middle(size), size, size), ink);
        }
        let fonts = &mut self.fonts;
        let mut write = |text: &str, x: Option<i32>, color| {
            let mask = fonts.draw(text, &style);
            let x = x.unwrap_or(w - end - mask.width);
            to.fill_mask(&mask.cover, Rect::new(turned(x, mask.width), middle(mask.height), mask.width, mask.height), color);
        };
        write(text, Some(start), ink);
        if !entry.shortcut.is_empty() {
            write(&entry.shortcut, None, if entry.is_off { look.muted } else { look.quiet() });
        }
        if matches!(item.row, Row::Group(..)) {
            let size = look.px(16);
            let arrow = render(if right_to_left { TO_LEFT } else { TO_RIGHT }, size as usize);
            to.fill_mask(&arrow, Rect::new(turned(w - end - size, size), middle(size), size, size), look.quiet());
        }
    }
}

/// The item that Windows asks about. SAFETY: `data` is what `add` gave to Windows, whose menu is open.
unsafe fn item<'a>(data: usize) -> Option<&'a Item> {
    (data as *const Item).as_ref().filter(|item| item.signature == 0xAA0D_F00D)
}

/// Draws one row into the menu.
unsafe fn draw(asked: &DRAWITEMSTRUCT) {
    let Some(item) = item(asked.itemData) else { return };
    let place = asked.rcItem;
    let (w, h) = (place.right - place.left, place.bottom - place.top);
    let Some(mut picture) = Picture::new(w, h) else { return };
    OPEN.with_borrow_mut(|open| {
        if let Some(open) = open {
            open.draw(picture.pixels_mut(), (w, h), item, asked.itemState & ODS_SELECTED != 0);
        }
    });
    // A menu from the right is a window seen in a mirror, but the row was drawn for it already.
    let layout = GetLayout(asked.hDC);
    if layout & LAYOUT_RTL != 0 {
        SetLayout(asked.hDC, layout | LAYOUT_BITMAPORIENTATIONPRESERVED);
    }
    BitBlt(asked.hDC, place.left, place.top, w, h, picture.dc, 0, 0, SRCCOPY);
    if layout & LAYOUT_RTL != 0 {
        SetLayout(asked.hDC, layout);
    }
    // Or Windows draws an arrow of its own on a row that opens more.
    ExcludeClipRect(asked.hDC, place.left, place.top, place.right, place.bottom);
}

unsafe fn is_menu(window: HWND) -> bool {
    let mut name = [0u16; 8];
    let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32);
    String::from_utf16_lossy(&name[..length.max(0) as usize]) == "#32768"
}

/// No shadow and no line around it, like everything else of OddSnap. Windows keeps the window of a menu for the next one.
unsafe fn make_flat(window: HWND) {
    let own = listen_to_menu as *const () as isize;
    let before = GetWindowLongPtrW(window, GWLP_WNDPROC);
    if before == own {
        return;
    }
    let style = GetClassLongPtrW(window, GCL_STYLE);
    if style & CS_DROPSHADOW as usize != 0 {
        SetClassLongPtrW(window, GCL_STYLE, (style & !(CS_DROPSHADOW as usize)) as isize);
    }
    OF_MENUS.set(before);
    SetWindowLongPtrW(window, GWLP_WNDPROC, own);
}

/// Menus that were made before anybody looked.
unsafe extern "system" fn find_menu(window: HWND, _: LPARAM) -> i32 {
    if is_menu(window) {
        make_flat(window);
    }
    1
}

/// Menus are made while this is asked.
unsafe extern "system" fn made(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HCBT_CREATEWND as i32 && is_menu(w as HWND) {
        make_flat(w as HWND);
    }
    CallNextHookEx(null_mut(), code, w, l)
}

/// The line that Windows draws around a menu gets the color of the menu.
unsafe fn cover_line(window: HWND, dc: HDC) {
    let Some(look) = OPEN.with_borrow(|open| open.as_ref().map(|open| open.look)).filter(|look| !look.has_contrast) else { return };
    let mut area: RECT = std::mem::zeroed();
    GetWindowRect(window, &mut area);
    let brush = CreateSolidBrush(number(look.surface));
    FrameRect(dc, &RECT { left: 0, top: 0, right: area.right - area.left, bottom: area.bottom - area.top }, brush);
    DeleteObject(brush);
}

/// Stands before the window of a menu, which Windows draws.
unsafe extern "system" fn listen_to_menu(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let before = std::mem::transmute::<isize, WNDPROC>(OF_MENUS.get());
    let answer = CallWindowProcW(before, window, message, w, l);
    match message {
        WM_WINDOWPOSCHANGING => {
            DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR as u32, (&DWMWA_COLOR_NONE as *const u32).cast(), 4);
        }
        WM_NCPAINT => {
            let dc = GetWindowDC(window);
            cover_line(window, dc);
            ReleaseDC(window, dc);
        }
        // For the moment in which it fades in.
        WM_PRINT => cover_line(window, w as HDC),
        _ => {}
    }
    answer
}

/// A color as GDI wants it.
fn number(color: Color) -> u32 {
    u32::from(color.b) << 16 | u32::from(color.g) << 8 | u32::from(color.r)
}

/// Which row a letter means: the next one that begins with it. What Windows does with the answer is in the upper half.
unsafe fn by_letter(menu: HMENU, letter: u32) -> Option<isize> {
    let letter = char::from_u32(letter)?.to_lowercase().next()?;
    let count = GetMenuItemCount(menu).max(0) as u32;
    let (mut fitting, mut selected) = (Vec::new(), None);
    for n in 0..count {
        let mut info: MENUITEMINFOW = std::mem::zeroed();
        info.cbSize = size_of::<MENUITEMINFOW>() as u32;
        info.fMask = MIIM_DATA | MIIM_STATE;
        GetMenuItemInfoW(menu, n, 1, &mut info);
        if info.fState & MFS_HILITE != 0 {
            selected = Some(n);
        }
        let text = match item(info.dwItemData).map(|item| &item.row) {
            Some(Row::Entry(entry)) if !entry.is_off => &entry.text,
            Some(Row::Group(name, _)) => name,
            _ => continue,
        };
        if text.to_lowercase().starts_with(letter) {
            fitting.push(n);
        }
    }
    let next = fitting.iter().find(|n| selected.is_none_or(|selected| **n > selected)).or(fitting.first())?;
    let act = if fitting.len() == 1 { MNC_EXECUTE } else { MNC_SELECT };
    Some((act << 16 | next) as isize)
}

/// Stands before the owner while a menu is open.
unsafe extern "system" fn listen(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_MEASUREITEM => {
            let asked = &mut *(l as *mut MEASUREITEMSTRUCT);
            if let Some(item) = item(asked.itemData).filter(|_| asked.CtlType == ODT_MENU) {
                let size = OPEN.with_borrow_mut(|open| open.as_mut().map(|open| open.size(item)));
                let (width, height) = size.unwrap_or_default();
                (asked.itemWidth, asked.itemHeight) = (width as u32, height as u32);
                return 1;
            }
        }
        WM_DRAWITEM => {
            let asked = &*(l as *const DRAWITEMSTRUCT);
            if asked.CtlType == ODT_MENU {
                draw(asked);
                return 1;
            }
        }
        WM_MENUCHAR => {
            if let Some(answer) = by_letter(l as HMENU, w as u32 & 0xFFFF) {
                return answer;
            }
        }
        _ => {}
    }
    let before = OPEN.with_borrow(|open| open.as_ref().and_then(|open| open.before));
    match before {
        Some(_) => CallWindowProcW(before, window, message, w, l),
        None => DefWindowProcW(window, message, w, l),
    }
}

/// The items have to live as long as the menu.
unsafe fn add(menu: HMENU, row: &Row, has_icons: bool, items: &mut Items) {
    let item = Item::new(row, has_icons);
    let mut info: MENUITEMINFOW = std::mem::zeroed();
    info.cbSize = size_of::<MENUITEMINFOW>() as u32;
    info.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_DATA | MIIM_STRING;
    info.fType = MFT_OWNERDRAW;
    info.dwItemData = &raw const *item as usize;
    info.dwTypeData = item.text.as_ptr().cast_mut();
    match row {
        Row::Entry(entry) => {
            info.wID = entry.id as u32;
            info.fState = if entry.is_chosen { MFS_CHECKED } else { 0 } | if entry.is_off { MFS_DISABLED } else { 0 };
        }
        Row::Group(_, entries) => {
            info.fMask |= MIIM_SUBMENU;
            info.hSubMenu = fill(entries.iter().cloned().map(Row::Entry), items);
        }
        Row::Line => info.fType |= MFT_SEPARATOR,
    }
    InsertMenuItemW(menu, u32::MAX, 1, &info);
    items.push(item);
}

unsafe fn fill(rows: impl Iterator<Item = Row>, items: &mut Items) -> HMENU {
    let menu = CreatePopupMenu();
    let rows: Vec<Row> = rows.collect();
    let has_icons = rows.iter().any(has_icon);
    rows.iter().for_each(|row| add(menu, row, has_icons, items));
    menu
}

thread_local! {
    static FAILED: Cell<u32> = const { Cell::new(0) };
}

/// What Windows said when it did not show the last one. It is asked once.
pub fn why_not() -> Option<String> {
    Some(FAILED.take()).filter(|number| *number != 0).map(|number| std::io::Error::from_raw_os_error(number as i32).to_string())
}

/// Waits until something is chosen or the menu is closed, while other messages are still handled. So nothing may be
/// borrowed. The menu of the icon has no window, but Windows shows none without one.
pub fn show(owner: Handle, rows: &[Row], at: Point, corner: Corner, right_to_left: bool, look: &Look) -> Option<usize> {
    if OPEN.with_borrow(Option::is_some) {
        // Windows only shows one at a time.
        return None;
    }
    follow_the_look_of_windows();
    let owner = if owner.is_null() { super::events::window() } else { of(owner) };
    let mut items = Items::new();
    // SAFETY: the menu is destroyed again with those in it, and its items and its brush live until then. The owner belongs
    // to this thread and gets its own procedure back.
    unsafe {
        let menu = fill(rows.iter().cloned(), &mut items);
        let back = CreateSolidBrush(number(look.surface));
        let mut info: MENUINFO = std::mem::zeroed();
        info.cbSize = size_of::<MENUINFO>() as u32;
        info.fMask = MIM_BACKGROUND | MIM_STYLE | MIM_APPLYTOSUBMENUS;
        info.dwStyle = MNS_NOCHECK;
        info.hbrBack = back;
        SetMenuInfo(menu, &info);
        SetForegroundWindow(owner); // or a click next to the menu does not close it
        let before: WNDPROC = std::mem::transmute::<isize, WNDPROC>(GetWindowLongPtrW(owner, GWLP_WNDPROC));
        OPEN.set(Some(Open { before, look: *look, right_to_left, fonts: SystemFonts::default(), icons: IconCache::default() }));
        SetWindowLongPtrW(owner, GWLP_WNDPROC, listen as *const () as isize);
        let side = side(corner, right_to_left);
        EnumThreadWindows(GetCurrentThreadId(), Some(find_menu), 0);
        let hook = SetWindowsHookExW(WH_CBT, Some(made), null_mut(), GetCurrentThreadId());
        SetLastError(0);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | side, at.x, at.y, 0, owner, null());
        FAILED.set(if chosen == 0 { GetLastError() } else { 0 });
        UnhookWindowsHookEx(hook);
        if IsWindow(owner) != 0 {
            SetWindowLongPtrW(owner, GWLP_WNDPROC, before.map_or(0, |before| before as *const () as isize));
        }
        OPEN.set(None);
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        DeleteObject(back);
        (chosen > 0).then_some(chosen as usize)
    }
}

/// For `TrackPopupMenu`, which itself changes left and right when text goes the other way.
fn side(corner: Corner, right_to_left: bool) -> u32 {
    let (is_end, down) = match corner {
        Corner::Top => (false, TPM_TOPALIGN),
        Corner::Bottom => (false, TPM_BOTTOMALIGN),
        Corner::TopEnd => (true, TPM_TOPALIGN),
        Corner::BottomEnd => (true, TPM_BOTTOMALIGN),
        Corner::MiddleStart => (false, TPM_VCENTERALIGN),
        Corner::MiddleEnd => (true, TPM_VCENTERALIGN),
    };
    let across = if is_end { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
    down | across | if right_to_left { TPM_LAYOUTRTL } else { 0 }
}

/// For example because a capture starts.
pub fn close() {
    // SAFETY: takes no pointers. Without a menu it does nothing.
    unsafe { EndMenu() };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handle::NO_WINDOW;
    use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop};

    #[test]
    fn labels_have_their_shortcut_and_no_underlines() {
        let entry = |text: &str, shortcut: &str| label(&Entry { text: text.into(), shortcut: shortcut.into(), ..Default::default() });
        assert_eq!((entry("Copy", "Ctrl+C"), entry("A & B", "")), ("Copy\tCtrl+C".into(), "A && B".into()));
    }

    #[test]
    fn rows_are_as_large_as_in_the_other_menus_and_mirrored_for_arabic() {
        let mut drawn = Vec::new();
        for right_to_left in [false, true] {
            let look = Look::new(false, Color::rgb(0, 95, 184), 1.0);
            let mut open = Open { before: None, look, right_to_left, fonts: SystemFonts::default(), icons: IconCache::default() };
            let entry = |text: &str, icon| Row::Entry(Entry { id: 1, text: text.into(), icon, ..Default::default() });
            assert_eq!(open.size(&Item::new(&entry("Copy", None), false)), (221, 32));
            assert_eq!(open.size(&Item::new(&Row::Line, false)).1, 9);
            assert!(open.size(&Item::new(&entry(&"long ".repeat(20), None), false)).0 > 400);
            let size = (240, 32);
            let mut pixels = vec![0; 240 * 32];
            open.draw(&mut pixels, size, &Item::new(&Row::Group(String::new(), vec![]), false), true);
            drawn.push(pixels.chunks(240).map(<[u32]>::to_vec).collect::<Vec<_>>());
        }
        drawn[1].iter_mut().for_each(|row| row.reverse());
        // Nothing but the arrow and the light behind it, so both are the same in a mirror.
        assert!(drawn[0].iter().flatten().filter(|pixel| **pixel != 0xFFF3_F3F3).count() > 5000);
        assert_eq!(drawn[0][2], drawn[1][2]);
        assert_eq!(drawn[0][10], drawn[1][10]);
    }

    /// Chooses the first row with the keys. Closes the menu when that does not work.
    unsafe extern "system" fn choose(owner: HWND, _: u32, timer: usize, _: u32) {
        thread_local!(static TIMES: Cell<u32> = const { Cell::new(0) });
        TIMES.set(TIMES.get() + 1);
        match TIMES.get() {
            1 => {
                PostMessageW(owner, WM_KEYDOWN, 0x28, 0);
                PostMessageW(owner, WM_KEYDOWN, 0x0D, 0);
            }
            50.. => {
                KillTimer(owner, timer);
                EndMenu();
            }
            _ => {}
        }
    }

    #[test]
    fn the_menu_of_the_icon_opens_without_a_window() {
        // On a desktop that nobody sees.
        let chosen = std::thread::spawn(|| {
            let name = super::super::wide("OddSnap menu test");
            // SAFETY: the thread has no windows yet, and Windows cleans up after it.
            unsafe {
                let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, 0x1000_0000, null());
                assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0);
                super::super::events::start(|_| {}).unwrap();
                SetTimer(super::super::events::window(), 9, 100, Some(choose));
            }
            let row = Row::Entry(Entry { id: 7, text: "Settings".into(), ..Default::default() });
            show(NO_WINDOW, &[row], Point { x: 50, y: 50 }, Corner::Top, false, &Look::new(false, Color::rgb(0, 95, 184), 1.0))
        });
        assert_eq!(chosen.join().unwrap(), Some(7));
    }
}
