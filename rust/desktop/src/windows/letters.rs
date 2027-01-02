//! Text as Windows draws it.

use super::picture::Picture;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::direction;
use oddsnap_core::text::{Fonts, Mask, Style};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows::core::{s, w, Interface, Result, GUID, HRESULT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

const OWN: &str = "Segoe UI";
/// What Windows itself has for titles. Real bold is heavier.
const OWN_BOLD: &str = "Segoe UI Semibold";

/// Up to this size the other way makes thin lines twice as thick, which looks bold. Above it this one has steps in curves.
const SMALL: f32 = 26.0;

fn quality(style: &Style) -> u32 {
    u32::from(if style.size < SMALL { CLEARTYPE_QUALITY } else { ANTIALIASED_QUALITY })
}

/// Windows would take old fonts made of dots for these scripts. The same ones as in the settings.
fn font_of_script(text: &str, is_japanese: bool) -> Option<&'static str> {
    let has = |script: fn(char) -> bool| text.chars().any(script);
    if has(|c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7AF}')) {
        Some("Malgun Gothic")
    } else if has(|c| matches!(c, '\u{3040}'..='\u{30FF}')) {
        Some("Yu Gothic UI")
    } else if has(|c| matches!(c, '\u{3000}'..='\u{303F}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}')) {
        Some(if is_japanese { "Yu Gothic UI" } else { "Microsoft YaHei UI" })
    } else {
        None
    }
}

/// With the font for its script, unless the user chose one.
fn fitting<'a>(text: &str, style: &'a Style) -> Cow<'a, Style> {
    // Nearly every text.
    if style.family.is_some() || text.is_ascii() {
        return Cow::Borrowed(style);
    }
    match font_of_script(text, super::this_pc::language().starts_with("ja")) {
        Some(family) => Cow::Owned(Style { family: Some(family.into()), ..style.clone() }),
        None => Cow::Borrowed(style),
    }
}

#[derive(Default)]
pub struct SystemFonts {
    /// Made once, because it is asked for with every move of the mouse.
    made: Vec<(Style, HFONT)>,
    /// Loaded with the first emoji. The inner one is None when Windows has no way to draw them.
    emojis: Option<Option<Emojis>>,
}

impl Drop for SystemFonts {
    fn drop(&mut self) {
        for (_, font) in &self.made {
            // SAFETY: made here, and in no DC any more.
            unsafe { DeleteObject(*font) };
        }
    }
}

const PLAIN: DRAW_TEXT_FORMAT = DT_NOPREFIX | DT_NOCLIP;

impl SystemFonts {
    fn font(&mut self, style: &Style) -> HFONT {
        if let Some((_, font)) = self.made.iter().find(|(made, _)| made == style) {
            return *font;
        }
        let (name, bold) = match &style.family {
            Some(family) => (family.as_str(), 700),
            None if style.bold => (OWN_BOLD, 600),
            None => (OWN, 700),
        };
        let name = super::wide(name);
        // SAFETY: the name lives as long as the call.
        let font = unsafe {
            CreateFontW(
                -(style.size.round() as i32).max(1), 0, 0, 0, if style.bold { bold } else { 400 }, u32::from(style.italic), 0, 0,
                u32::from(DEFAULT_CHARSET), u32::from(OUT_TT_PRECIS), u32::from(CLIP_DEFAULT_PRECIS), quality(style), 0,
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

impl Fonts for SystemFonts {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        self.with(&fitting(text, style), |dc| {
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
        let font = self.font(&fitting(text, style));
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
        // Small letters have a share for each of the three colors of a pixel, and are grey here.
        let grey = |pixel: &u32| (pixel.to_le_bytes()[..3].iter().map(|part| u32::from(*part)).sum::<u32>() / 3) as u8;
        Mask { cover: picture.pixels().iter().map(grey).collect(), width, height }
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        let edges = self.edges(line, style);
        edges.first().map(|first| first.0).into_iter().chain(edges.iter().skip(1).map(|edge| edge.0)).chain([edges.last().map_or(0, |last| last.1)]).collect()
    }

    fn edges(&mut self, line: &str, style: &Style) -> Vec<(i32, i32)> {
        if line.is_empty() {
            return Vec::new();
        }
        let wide: Vec<u16> = line.encode_utf16().collect();
        let length = wide.len() as i32;
        // The same as what draws text does with both directions, and with letters that other fonts have.
        let order = if direction(line) == Some(true) { SSA_RTL } else { 0 };
        self.with(&fitting(line, style), |dc| {
            let mut placed = null_mut();
            // SAFETY: the text is as long as said, and what Windows makes for it is freed.
            unsafe {
                let flags = SSA_GLYPHS | SSA_FALLBACK | SSA_LINK | order;
                let made = ScriptStringAnalyse(dc, wide.as_ptr() as _, length, length * 3 / 2 + 16, -1, flags, 0, null(), null(), null(), null(), null(), &mut placed);
                let mut at = 0;
                let edges = line.chars().map(|character| {
                    let (first, last) = (at, at + character.len_utf16() as i32 - 1);
                    at = last + 1;
                    let (mut start, mut end) = (0, 0);
                    if made >= 0 {
                        ScriptStringCPtoX(placed, first, 0, &mut start);
                        ScriptStringCPtoX(placed, last, 1, &mut end);
                    }
                    (start, end)
                });
                let edges = edges.collect();
                if made >= 0 {
                    ScriptStringFree(&mut placed);
                }
                edges
            }
        })
    }

    fn emoji(&mut self, emoji: &str, size: i32) -> Option<Image> {
        // SAFETY: the calls are those of Windows with the types it wants.
        let emojis = self.emojis.get_or_insert_with(|| unsafe { Emojis::load() }.ok()).as_ref()?;
        // SAFETY: as above.
        unsafe { emojis.draw(emoji, size) }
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

/// Draws emojis in their colors, which GDI cannot.
struct Emojis {
    write: IDWriteFactory,
    onto: ID2D1DCRenderTarget,
}

impl Emojis {
    /// Not linked to the program: they would be loaded with every start, also without any emoji.
    unsafe fn load() -> Result<Self> {
        type MakeDraw = unsafe extern "system" fn(D2D1_FACTORY_TYPE, *const GUID, *const D2D1_FACTORY_OPTIONS, *mut *mut c_void) -> HRESULT;
        type MakeWrite = unsafe extern "system" fn(DWRITE_FACTORY_TYPE, *const GUID, *mut *mut c_void) -> HRESULT;
        type Any = unsafe extern "system" fn() -> isize;
        let find = |library: windows::core::PCWSTR, name: windows::core::PCSTR| {
            let library = LoadLibraryExW(library.0, null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if library.is_null() { None } else { GetProcAddress(library, name.0) }.ok_or_else(windows::core::Error::from_thread)
        };
        let make_draw = std::mem::transmute::<Any, MakeDraw>(find(w!("d2d1.dll"), s!("D2D1CreateFactory"))?);
        let make_write = std::mem::transmute::<Any, MakeWrite>(find(w!("dwrite.dll"), s!("DWriteCreateFactory"))?);
        let (mut draw, mut write) = (null_mut(), null_mut());
        make_draw(D2D1_FACTORY_TYPE_SINGLE_THREADED, &ID2D1Factory::IID, null(), &mut draw).ok()?;
        let draw = ID2D1Factory::from_raw(draw);
        make_write(DWRITE_FACTORY_TYPE_SHARED, &IDWriteFactory::IID, &mut write).ok()?;
        let write = IDWriteFactory::from_raw(write);
        let onto = draw.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            // Without the graphics card: these are small, and its driver takes long to load.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        })?;
        Ok(Self { write, onto })
    }

    /// The font is `size` high, with some room around it, as in the C# app.
    unsafe fn draw(&self, emoji: &str, size: i32) -> Option<Image> {
        let side = (size as f32 * 1.4) as i32 + 4;
        let picture = Picture::new(side, side)?;
        let format = self.write.CreateTextFormat(
            w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(1) as f32, w!("en-US"),
        ).ok()?;
        let all = windows::Win32::Foundation::RECT { left: 0, top: 0, right: side, bottom: side };
        self.onto.BindDC(windows::Win32::Graphics::Gdi::HDC(picture.dc), &all).ok()?;
        let white = self.onto.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None).ok()?;
        let text: Vec<u16> = emoji.encode_utf16().collect();
        self.onto.BeginDraw();
        self.onto.Clear(Some(&D2D1_COLOR_F::default()));
        let room = D2D_RECT_F { left: 0.0, top: 0.0, right: side as f32, bottom: side as f32 };
        self.onto.DrawText(&text, &format, &room, &white, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
        self.onto.EndDraw(None, None).ok()?;
        // The colors are multiplied by how solid they are.
        let divided = |pixel: &u32| {
            let alpha = pixel >> 24;
            let part = |shift: u32| (((pixel >> shift & 255) * 255 + alpha / 2).checked_div(alpha).unwrap_or(0)).min(255) << shift;
            alpha << 24 | part(16) | part(8) | part(0)
        };
        Some(Image { pixels: picture.pixels().iter().map(divided).collect(), width: side, height: side })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_script_has_a_font_that_is_not_made_of_dots() {
        let font = |text, is_japanese| font_of_script(text, is_japanese);
        assert_eq!(font("Größe مرحبا", false), None);
        assert_eq!([font("截图", false), font("画面", true), font("スクリーン", false), font("캡처", false)], ["Microsoft YaHei UI", "Yu Gothic UI", "Yu Gothic UI", "Malgun Gothic"].map(Some));
        let own = Style { family: Some("Consolas".into()), ..Style::plain(14.0) };
        assert_eq!(*fitting("截图", &own), own);
    }

    /// Thin lines that are twice as thick look bold.
    #[test]
    fn small_letters_are_as_light_as_those_of_windows() {
        let ink = |style| {
            let mask = SystemFonts::default().draw("Rectangle select", &style);
            mask.cover.iter().map(|cover| u32::from(*cover)).sum::<u32>() as f32
        };
        for size in [12.0, 14.0, 17.0, 21.0] {
            let share = ink(Style::plain(size)) / ink(Style::bold(size));
            assert!(share < 0.9, "{size}: {share}");
        }
    }

    #[test]
    fn measures_and_draws_the_same_size() {
        let mut fonts = SystemFonts::default();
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

    /// Where the pixels of one letter are when it is alone in a line of the same words.
    fn ink(fonts: &mut SystemFonts, text: &str, style: &Style) -> (i32, i32) {
        let mask = fonts.draw(text, style);
        let columns: Vec<i32> = (0..mask.width).filter(|x| (0..mask.height).any(|y| mask.cover[(y * mask.width + x) as usize] > 60)).collect();
        (columns[0], *columns.last().unwrap())
    }

    #[test]
    fn carets_are_where_letters_are_drawn() {
        let (mut fonts, style) = (SystemFonts::default(), Style::plain(40.0));
        // The first letter of Hebrew is on the right, and the last one on the left.
        let carets = fonts.carets("שלום", &style);
        let wide = fonts.measure("שלום", &style).0;
        assert_eq!((carets[0], carets[4]), (wide, 0));
        assert!(carets.is_sorted_by(|a, b| a > b), "{carets:?}");
        // A hidden I shows where it is between the letters around it.
        for (text, at) in [("abc |שלום", 4), ("שלום |abc", 5), ("שלום| 12", 4), ("مرحبا |ab", 6), ("שלום abc |שלום", 9)] {
            let edge = fonts.edges(text, &style)[at];
            let (left, right) = ink(&mut fonts, text, &style);
            let bar = fonts.edges(text, &style);
            assert_eq!(bar.len(), text.chars().count());
            assert!(edge.0.min(edge.1) >= 0 && edge.0.max(edge.1) <= fonts.measure(text, &style).0, "{text}");
            assert!(left <= right);
            // Only the column of the | is dark from the top to the bottom.
            let mask = fonts.draw(text, &style);
            let height = |x: i32| (0..mask.height).filter(|y| mask.cover[(y * mask.width + x) as usize] > 60).count();
            let bar = (0..mask.width).max_by_key(|x| height(*x)).unwrap();
            assert!((edge.0.min(edge.1)..=edge.0.max(edge.1)).contains(&bar), "{text}: {bar} is not in {edge:?}");
        }
        assert_eq!(fonts.carets("", &style), [0]);
    }

    #[test]
    fn emojis_have_colors() {
        let mut fonts = SystemFonts::default();
        for (emoji, size) in [("😀", 24), ("👨\u{200D}👩\u{200D}👧", 24), ("❤️", 64)] {
            let picture = fonts.emoji(emoji, size).expect("Windows has them");
            assert_eq!((picture.width, picture.height), ((size as f32 * 1.4) as i32 + 4, (size as f32 * 1.4) as i32 + 4));
            let is_colorful = |pixel: &&u32| {
                let [b, g, r, a] = pixel.to_le_bytes();
                a > 200 && r.max(g).max(b) - r.min(g).min(b) > 80
            };
            let colorful = picture.pixels.iter().filter(is_colorful).count();
            assert!(colorful > (size * size / 10) as usize, "{emoji}: {colorful}");
            assert_eq!(picture.pixels[0], 0);
        }
    }
}
