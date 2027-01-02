//! Tells screen readers about the buttons of a window that OddSnap draws itself. They see nothing in such a window
//! otherwise.
//!
//! `surface` gives `WM_GETOBJECT` to [`answer`], and gets [`PRESS`] when a screen reader presses something, with its
//! number in `w`.

use super::drag::Ole;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::readable::{Readable, Role};
use windows::core::{implement, Interface, Result, BSTR, GUID, PCWSTR};
use windows::Win32::Foundation::{DISP_E_MEMBERNOTFOUND, E_INVALIDARG, E_NOTIMPL, HWND, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{IDispatch, IDispatch_Impl, ITypeInfo, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows_sys::Win32::Foundation as sys;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, PostMessageW, EVENT_OBJECT_FOCUS, EVENT_OBJECT_VALUECHANGE, OBJID_CLIENT, OBJID_WINDOW, WM_APP};

/// A button was pressed without the mouse or the keyboard.
pub const PRESS: u32 = WM_APP + 40;

const PRESSED: i32 = 0x8;
const FOCUSED: i32 = 0x4;
const FOCUSABLE: i32 = 0x10_0000;
const CHECKED: i32 = 0x10;
const UNAVAILABLE: i32 = 0x1;

thread_local! {
    /// Screen readers are other programs, and reach this thread only with it.
    static OLE: Ole = Ole::open();
}

#[implement(IAccessible)]
struct Reader {
    window: HWND,
    name: String,
    buttons: Box<dyn Fn() -> Vec<Readable>>,
}

/// The answer to `WM_GETOBJECT`. None when it asks for something that Windows knows itself. `name` is that of the window,
/// and `buttons` gives those that can be used at that time, in the window.
pub fn answer(window: sys::HWND, w: usize, l: isize, name: &str, buttons: impl Fn() -> Vec<Readable> + 'static) -> Option<isize> {
    if l as i32 != OBJID_CLIENT {
        return None;
    }
    OLE.with(|_| ());
    let reader: IAccessible = Reader { window: HWND(window), name: name.to_owned(), buttons: Box::new(buttons) }.into();
    // SAFETY: the number stands for the object, and Windows holds it until the other program has it.
    let answer = unsafe { LresultFromObject(&IAccessible::IID, WPARAM(w), &reader) };
    (answer.0 > 0).then_some(answer.0)
}

/// The keyboard is on another button now.
pub fn tell_focus(window: sys::HWND, buttons: &[Readable]) {
    if let Some(i) = buttons.iter().position(|button| button.has_focus) {
        // SAFETY: only numbers.
        unsafe { NotifyWinEvent(EVENT_OBJECT_FOCUS, HWND(window), OBJID_CLIENT, i as i32 + 1) };
    }
}

/// Something was typed in it or chosen.
pub fn tell_value(window: sys::HWND, button: usize) {
    // SAFETY: only numbers.
    unsafe { NotifyWinEvent(EVENT_OBJECT_VALUECHANGE, HWND(window), OBJID_CLIENT, button as i32 + 1) };
}

/// What the number of a child means: 0 is the bar itself, and the buttons start at 1.
fn child(of: &VARIANT) -> Result<usize> {
    i32::try_from(of).ok().and_then(|number| usize::try_from(number).ok()).ok_or_else(|| E_INVALIDARG.into())
}

impl Reader {
    fn button(&self, number: usize) -> Result<Readable> {
        let i = number.checked_sub(1).ok_or(E_INVALIDARG)?;
        (self.buttons)().into_iter().nth(i).ok_or_else(|| E_INVALIDARG.into())
    }

    /// Where the window starts on the screen, and how large it is.
    fn place(&self) -> Rect {
        let (mut from, mut area) = (POINT::default(), sys::RECT::default());
        // SAFETY: both are filled in. A window that is gone leaves them empty.
        unsafe {
            let _ = ClientToScreen(self.window, &mut from);
            GetClientRect(self.window.0, &mut area);
        }
        Rect::new(from.x, from.y, area.right, area.bottom)
    }
}

impl IAccessible_Impl for Reader_Impl {
    fn accParent(&self) -> Result<IDispatch> {
        let mut parent = std::ptr::null_mut();
        // SAFETY: Windows fills in an object of this kind, or fails.
        unsafe {
            AccessibleObjectFromWindow(self.window, OBJID_WINDOW as u32, &IDispatch::IID, &mut parent)?;
            Ok(IDispatch::from_raw(parent))
        }
    }

    fn accChildCount(&self) -> Result<i32> {
        Ok((self.buttons)().len() as i32)
    }

    fn get_accChild(&self, _: &VARIANT) -> Result<IDispatch> {
        // Buttons are only numbers of this object.
        Err(E_INVALIDARG.into())
    }

    fn get_accName(&self, of: &VARIANT) -> Result<BSTR> {
        Ok(match child(of)? {
            0 => BSTR::from(&self.name),
            number => BSTR::from(self.button(number)?.name),
        })
    }

    fn get_accValue(&self, of: &VARIANT) -> Result<BSTR> {
        let number = child(of)?;
        if number == 0 {
            return Err(DISP_E_MEMBERNOTFOUND.into());
        }
        let button = self.button(number)?;
        match button.role {
            Role::Field | Role::Slider | Role::Choice => Ok(BSTR::from(button.value)),
            _ => Err(DISP_E_MEMBERNOTFOUND.into()),
        }
    }

    fn get_accDescription(&self, of: &VARIANT) -> Result<BSTR> {
        Ok(match child(of)? {
            0 => BSTR::new(),
            number => BSTR::from(self.button(number)?.help),
        })
    }

    fn get_accRole(&self, of: &VARIANT) -> Result<VARIANT> {
        let role = match child(of)? {
            0 => ROLE_SYSTEM_TOOLBAR,
            number => match self.button(number)?.role {
                Role::Button => ROLE_SYSTEM_PUSHBUTTON,
                Role::Text => ROLE_SYSTEM_STATICTEXT,
                Role::Picture => ROLE_SYSTEM_GRAPHIC,
                Role::Field => ROLE_SYSTEM_TEXT,
                Role::Check => ROLE_SYSTEM_CHECKBUTTON,
                Role::Slider => ROLE_SYSTEM_SLIDER,
                Role::Choice => ROLE_SYSTEM_BUTTONMENU,
            },
        };
        Ok(VARIANT::from(role as i32))
    }

    fn get_accState(&self, of: &VARIANT) -> Result<VARIANT> {
        let number = child(of)?;
        if number == 0 {
            return Ok(VARIANT::from(0));
        }
        let button = self.button(number)?;
        let is_control = !matches!(button.role, Role::Text | Role::Picture);
        let on = if button.role == Role::Check { CHECKED } else { PRESSED };
        let state = [(is_control && !button.is_off, FOCUSABLE), (button.is_on, on), (button.has_focus, FOCUSED), (button.is_off, UNAVAILABLE)];
        Ok(VARIANT::from(state.into_iter().filter(|(has, _)| *has).fold(0, |all, (_, one)| all | one)))
    }

    fn get_accHelp(&self, _: &VARIANT) -> Result<BSTR> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }

    fn get_accHelpTopic(&self, _: *mut BSTR, _: &VARIANT) -> Result<i32> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }

    fn get_accKeyboardShortcut(&self, of: &VARIANT) -> Result<BSTR> {
        Ok(match child(of)? {
            0 => BSTR::new(),
            number => BSTR::from(self.button(number)?.shortcut),
        })
    }

    fn accFocus(&self) -> Result<VARIANT> {
        let focused = (self.buttons)().iter().position(|button| button.has_focus);
        Ok(focused.map_or_else(VARIANT::default, |i| VARIANT::from(i as i32 + 1)))
    }

    fn accSelection(&self) -> Result<VARIANT> {
        Ok(VARIANT::default())
    }

    fn get_accDefaultAction(&self, of: &VARIANT) -> Result<BSTR> {
        Ok(match child(of)? {
            0 => BSTR::new(),
            number if matches!(self.button(number)?.role, Role::Text | Role::Picture) => BSTR::new(),
            _ => BSTR::from("Press"),
        })
    }

    fn accSelect(&self, _: i32, _: &VARIANT) -> Result<()> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }

    fn accLocation(&self, x: *mut i32, y: *mut i32, w: *mut i32, h: *mut i32, of: &VARIANT) -> Result<()> {
        let all = self.place();
        let place = match child(of)? {
            0 => all,
            number => {
                let button = self.button(number)?.place;
                Rect::new(all.x + button.x, all.y + button.y, button.w, button.h)
            }
        };
        for (to, value) in [(x, place.x), (y, place.y), (w, place.w), (h, place.h)] {
            // SAFETY: the caller gives a place for each of the four.
            if let Some(to) = unsafe { to.as_mut() } {
                *to = value;
            }
        }
        Ok(())
    }

    fn accNavigate(&self, direction: i32, from: &VARIANT) -> Result<VARIANT> {
        let (from, count) = (child(from)?, (self.buttons)().len());
        let to = match direction as u32 {
            NAVDIR_FIRSTCHILD if from == 0 => 1,
            NAVDIR_LASTCHILD if from == 0 => count,
            NAVDIR_NEXT | NAVDIR_RIGHT | NAVDIR_DOWN if from > 0 => from + 1,
            NAVDIR_PREVIOUS | NAVDIR_LEFT | NAVDIR_UP if from > 0 => from - 1,
            _ => 0,
        };
        Ok(if (1..=count).contains(&to) { VARIANT::from(to as i32) } else { VARIANT::default() })
    }

    fn accHitTest(&self, x: i32, y: i32) -> Result<VARIANT> {
        let all = self.place();
        if !all.contains(Point { x, y }) {
            return Ok(VARIANT::default());
        }
        let at = Point { x: x - all.x, y: y - all.y };
        // The last one is over the others.
        let button = (self.buttons)().iter().rposition(|button| button.place.contains(at));
        Ok(VARIANT::from(button.map_or(0, |i| i as i32 + 1)))
    }

    fn accDoDefaultAction(&self, of: &VARIANT) -> Result<()> {
        let number = child(of)?;
        if self.button(number)?.is_off {
            return Err(DISP_E_MEMBERNOTFOUND.into());
        }
        // Later, because it can close the window while the screen reader still waits.
        // SAFETY: only numbers. A window that is gone only makes this fail.
        unsafe { PostMessageW(self.window.0, PRESS, number - 1, 0) };
        Ok(())
    }

    fn put_accName(&self, _: &VARIANT, _: &BSTR) -> Result<()> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }

    fn put_accValue(&self, _: &VARIANT, _: &BSTR) -> Result<()> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }
}

/// Only for scripts, which do not ask for these windows.
impl IDispatch_Impl for Reader_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }

    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }

    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Invoke(
        &self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_reader_hears_what_is_on_a_bar() {
        let button = |name: &str, x, is_on| Readable {
            name: name.into(), shortcut: "T".into(), place: Rect::new(x, 4, 36, 36), is_on, has_focus: !is_on, ..Readable::default()
        };
        let buttons = move || vec![button("Text", 4, true), button("Close", 44, false)];
        let reader: IAccessible = Reader { window: HWND::default(), name: "OddSnap".into(), buttons: Box::new(buttons) }.into();
        let number = |n: i32| VARIANT::from(n);
        // SAFETY: an object of this thread, without a window.
        unsafe {
            assert_eq!(reader.accChildCount().unwrap(), 2);
            assert!(reader.get_accValue(&number(1)).is_err());
            assert_eq!(reader.get_accName(&number(0)).unwrap(), "OddSnap");
            assert_eq!(reader.get_accName(&number(2)).unwrap(), "Close");
            assert!(reader.get_accName(&number(3)).is_err() && reader.get_accName(&number(-1)).is_err());
            assert_eq!(reader.get_accKeyboardShortcut(&number(1)).unwrap(), "T");
            let state = |n| i32::try_from(&reader.get_accState(&number(n)).unwrap()).unwrap();
            assert_eq!((state(1), state(2)), (FOCUSABLE | PRESSED, FOCUSABLE | FOCUSED));
            assert_eq!(i32::try_from(&reader.accFocus().unwrap()).unwrap(), 2);
            let next = |n| i32::try_from(&reader.accNavigate(NAVDIR_NEXT as i32, &number(n)).unwrap()).ok();
            assert_eq!(next(1), Some(2));
            let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
            reader.accLocation(&mut x, &mut y, &mut w, &mut h, &number(2)).unwrap();
            assert_eq!((x, y, w, h), (44, 4, 36, 36));
        }
    }

    #[test]
    fn a_screen_reader_hears_what_is_typed_and_what_cannot_be_used() {
        let field = Readable { value: "640".into(), ..Readable::new(Role::Field, "Width", "", Rect::EMPTY) };
        let check = Readable { is_on: true, is_off: true, ..Readable::new(Role::Check, "Keep the shape", "", Rect::EMPTY) };
        let buttons = move || vec![field.clone(), check.clone()];
        let reader: IAccessible = Reader { window: HWND::default(), name: "OddSnap".into(), buttons: Box::new(buttons) }.into();
        let number = |n: i32| VARIANT::from(n);
        // SAFETY: an object of this thread, without a window.
        unsafe {
            assert_eq!(reader.get_accValue(&number(1)).unwrap(), "640");
            let state = |n| i32::try_from(&reader.get_accState(&number(n)).unwrap()).unwrap();
            assert_eq!((state(1), state(2)), (FOCUSABLE, CHECKED | UNAVAILABLE));
            assert!(reader.accDoDefaultAction(&number(2)).is_err());
        }
    }
}
