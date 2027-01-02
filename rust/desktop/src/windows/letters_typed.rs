//! Letters that are put together from several keys, by the part of Windows that does that for the language of the user.

use oddsnap_core::geometry::Rect;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::Ime::*;

/// Letters from the two bytes that Windows sends, of which some letters need two.
pub fn letter(half: &mut Option<u16>, unit: u16) -> Option<char> {
    match (half.take(), unit) {
        (_, 0xD800..=0xDBFF) => {
            *half = Some(unit);
            None
        }
        (Some(first), 0xDC00..=0xDFFF) => char::decode_utf16([first, unit]).next()?.ok(),
        _ => char::from_u32(unit.into()).filter(|letter| !letter.is_control()),
    }
}

/// Whether what puts letters together may have the keyboard.
pub fn allow(window: HWND, allows: bool) {
    // SAFETY: the window belongs to this thread.
    unsafe { ImmAssociateContextEx(window, null_mut(), if allows { IACE_DEFAULT } else { 0 }) };
}

/// Where Windows shows the letters that can be chosen: beside the caret.
pub fn place(window: HWND, caret: Rect) {
    with(window, |context| {
        let area = RECT { left: caret.x, top: caret.y, right: caret.right(), bottom: caret.bottom() };
        let at = POINT { x: area.left, y: area.bottom };
        // SAFETY: both are only read.
        unsafe {
            ImmSetCompositionWindow(context, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: area.left, y: area.top }, rcArea: area });
            ImmSetCandidateWindow(context, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: at, rcArea: area });
        }
    });
}

/// What `WM_IME_COMPOSITION` brought: letters that are done, and those that are still put together with the caret in them.
pub fn composed(window: HWND, what: u32) -> (Option<String>, Option<(String, usize)>) {
    let done = (what & GCS_RESULTSTR != 0).then(|| with(window, |context| text(context, GCS_RESULTSTR)).unwrap_or_default());
    let composing = (what & GCS_COMPSTR != 0).then(|| {
        let (text, caret) = with(window, |context| {
            // SAFETY: only asks for a number.
            (text(context, GCS_COMPSTR), unsafe { ImmGetCompositionStringW(context, GCS_CURSORPOS, null_mut(), 0) })
        })
        .unwrap_or_default();
        // Windows counts halves of letters.
        let caret = text.encode_utf16().take(caret.max(0) as usize).filter(|unit| !(0xDC00..=0xDFFF).contains(unit)).count();
        (text, caret)
    });
    (done, composing)
}

fn with<R>(window: HWND, act: impl FnOnce(HIMC) -> R) -> Option<R> {
    // SAFETY: the context is given back.
    unsafe {
        let context = ImmGetContext(window);
        if context.is_null() {
            return None;
        }
        let result = act(context);
        ImmReleaseContext(window, context);
        Some(result)
    }
}

fn text(context: HIMC, what: u32) -> String {
    // SAFETY: Windows says how many bytes it needs, and gets that many.
    unsafe {
        let bytes = ImmGetCompositionStringW(context, what, null_mut(), 0).max(0);
        let mut text = vec![0u16; bytes as usize / 2];
        ImmGetCompositionStringW(context, what, text.as_mut_ptr() as _, bytes as u32);
        String::from_utf16_lossy(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_can_have_two_halves() {
        let mut half = None;
        let mut all = |text: &str| text.encode_utf16().filter_map(|unit| letter(&mut half, unit)).collect::<String>();
        assert_eq!(all("a\u{e4}\u{1F600}\r\u{8}b"), "a\u{e4}\u{1F600}b");
        assert_eq!(letter(&mut None, 0xDC00), None);
    }
}
