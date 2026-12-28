//! Text as Windows draws it.

use crate::screen::Picture;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::direction;
use oddsnap_core::text::{Fonts, Mask, Style};
use std::collections::BTreeSet;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{LPARAM, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;

const OWN: &str = "Segoe UI";

#[derive(Default)]
pub struct WindowsFonts {
    /// Made once, because it is asked for with every move of the mouse.
    made: Vec<(Style, HFONT)>,
}

impl Drop for WindowsFonts {
    fn drop(&mut self) {
        for (_, font) in &self.made {
            // SAFETY: made here, and in no DC any more.
            unsafe { DeleteObject(*font) };
        }
    }
}

const PLAIN: DRAW_TEXT_FORMAT = DT_NOPREFIX | DT_NOCLIP;

impl WindowsFonts {
    fn font(&mut self, style: &Style) -> HFONT {
        if let Some((_, font)) = self.made.iter().find(|(made, _)| made == style) {
            return *font;
        }
        let name = crate::wide(style.family.as_deref().unwrap_or(OWN));
        // SAFETY: the name lives as long as the call.
        let font = unsafe {
            CreateFontW(
                -(style.size.round() as i32).max(1), 0, 0, 0, if style.bold { 700 } else { 400 }, u32::from(style.italic), 0, 0,
                u32::from(DEFAULT_CHARSET), u32::from(OUT_TT_PRECIS), u32::from(CLIP_DEFAULT_PRECIS), u32::from(ANTIALIASED_QUALITY), 0,
                name.as_ptr(),
            )
        };
        self.made.push((style.clone(), font));
        font
    }

    /// Runs with the font chosen in a DC of its own.
    fn with<T>(&mut self, style: &Style, act: impl FnOnce(HDC) -> T) -> T {
        let font = self.font(style);
        // SAFETY: the DC gets its own font back before it goes.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let before = SelectObject(dc, font);
            let result = act(dc);
            SelectObject(dc, before);
            DeleteDC(dc);
            result
        }
    }
}

impl Fonts for WindowsFonts {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        self.with(style, |dc| {
            // SAFETY: the length is that of the text.
            unsafe {
                let mut size = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if !wide.is_empty() {
                    DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut size, PLAIN | DT_CALCRECT);
                }
                if size.bottom == 0 {
                    let mut line: TEXTMETRICW = std::mem::zeroed();
                    GetTextMetricsW(dc, &mut line);
                    size.bottom = line.tmHeight;
                }
                (size.right, size.bottom)
            }
        })
    }

    fn draw(&mut self, text: &str, style: &Style) -> Mask {
        let (width, height) = self.measure(text, style);
        let Some(picture) = Picture::new(width, height) else { return Mask { cover: Vec::new(), width: 0, height } };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let font = self.font(style);
        // SAFETY: the picture is as large as the text, and gets its own font back.
        unsafe {
            let before = SelectObject(picture.dc, font);
            SetBkMode(picture.dc, TRANSPARENT as i32);
            SetTextColor(picture.dc, 0xFF_FFFF);
            let mut place = RECT { left: 0, top: 0, right: width, bottom: height };
            let order = if direction(text) == Some(true) { DT_RTLREADING } else { 0 };
            DrawTextW(picture.dc, wide.as_ptr(), wide.len() as i32, &mut place, PLAIN | order);
            SelectObject(picture.dc, before);
        }
        Mask { cover: picture.pixels().iter().map(|pixel| (pixel >> 8) as u8).collect(), width, height }
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        let wide: Vec<u16> = line.encode_utf16().collect();
        let mut ends = vec![0; wide.len()];
        self.with(style, |dc| {
            let mut size = SIZE { cx: 0, cy: 0 };
            // SAFETY: there is a place for the end of each character.
            unsafe { GetTextExtentExPointW(dc, wide.as_ptr(), wide.len() as i32, 0, null_mut(), ends.as_mut_ptr(), &mut size) };
        });
        let mut at = 0;
        let mut carets = vec![0];
        for character in line.chars() {
            at += character.len_utf16();
            carets.push(ends[at - 1]);
        }
        carets
    }

    fn emoji(&mut self, _: &str, _: i32) -> Option<Image> {
        None // Needs DirectWrite. To come with the drawing tools.
    }

    fn families(&mut self) -> Vec<String> {
        unsafe extern "system" fn add(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, list: LPARAM) -> i32 {
            let name = &(*font).lfFaceName;
            let length = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            // Those with an @ are the same ones for writing from top to bottom.
            if name[0] != u16::from(b'@') {
                (*(list as *mut BTreeSet<String>)).insert(String::from_utf16_lossy(&name[..length]));
            }
            1
        }
        let mut names = BTreeSet::new();
        // SAFETY: the list lives until Windows is done with it.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut all: LOGFONTW = std::mem::zeroed();
            all.lfCharSet = DEFAULT_CHARSET;
            EnumFontFamiliesExW(dc, &all, Some(add), &mut names as *mut BTreeSet<String> as LPARAM, 0);
            DeleteDC(dc);
        }
        names.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_and_draws_the_same_size() {
        let mut fonts = WindowsFonts::default();
        let style = Style::bold(15.0);
        for text in ["800 × 600", "A & B\nlonger line", "日本語", "عربي", ""] {
            let (w, h) = fonts.measure(text, &style);
            let mask = fonts.draw(text, &style);
            assert_eq!((mask.width, mask.height), (w, h), "{text}");
            assert_eq!(mask.cover.len(), (w * h) as usize);
            assert_eq!(mask.cover.iter().any(|c| *c > 200), !text.is_empty(), "{text}");
        }
        assert_eq!(fonts.measure("a\nb", &style).1, fonts.measure("", &style).1 * 2);
        let carets = fonts.carets("ab😀c", &style);
        assert_eq!(carets.len(), 5);
        assert!(carets.is_sorted() && *carets.last().unwrap() > 0);
        assert!(fonts.families().iter().any(|name| name == OWN));
    }
}
