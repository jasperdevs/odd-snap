//! Text as macOS draws it.

use super::kit::{draw_in, srgb};
use super::rules::drawn::{carets, divided, edges};
use objc2::runtime::Bool;
use objc2_core_foundation::{CFArray, CFAttributedString, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CGAffineTransform};
use objc2_core_graphics::{CGBitmapContextCreate, CGContext};
use objc2_core_text::*;
use oddsnap_core::image::Image;
use oddsnap_core::read_text::direction;
use oddsnap_core::text::{Fonts, Mask, Style};
use std::cell::RefCell;
use std::ptr::{null, null_mut, NonNull};
use std::rc::Rc;

#[link(name = "CoreText", kind = "framework")]
extern "C-unwind" {
    /// The package has it with a kind of `bool` that no block can have.
    fn CTLineEnumerateCaretOffsets(line: &CTLine, tell: &block2::DynBlock<dyn Fn(f64, isize, Bool, *mut Bool)>);
}

struct Font {
    font: CFRetained<CTFont>,
    /// Above and below the line that letters stand on.
    above: i32,
    below: i32,
}

impl Font {
    fn height(&self) -> i32 {
        self.above + self.below
    }
}

#[derive(Default)]
pub struct SystemFonts {
    /// Made once, because it is asked for with every move of the mouse.
    made: Vec<(Style, Rc<Font>)>,
    families: Option<Vec<String>>,
}

/// How far letters lean when a font has no version that does.
const LEAN: f64 = 0.21;

impl SystemFonts {
    fn font(&mut self, style: &Style) -> Rc<Font> {
        if let Some((_, font)) = self.made.iter().find(|(made, _)| made == style) {
            return font.clone();
        }
        let font = Rc::new(self.make(style));
        self.made.push((style.clone(), font.clone()));
        font
    }

    fn make(&mut self, style: &Style) -> Font {
        let size = f64::from(style.size.max(1.0));
        let family = match style.family.as_deref() {
            // Settings from Windows have these.
            Some(name) if name.starts_with("Consolas") || name.starts_with("Cascadia") => Some("Menlo"),
            Some(name) if name.starts_with("Segoe UI") => None,
            // Asked for one that is not there, macOS gives any other.
            name => name.filter(|name| self.known().iter().any(|known| known == name)),
        };
        let mut wanted = CTFontSymbolicTraits::empty();
        // SAFETY: names and numbers, and no transform where there is none.
        let font = unsafe {
            let base = match family {
                Some(name) => {
                    if style.bold {
                        wanted |= CTFontSymbolicTraits::TraitBold;
                    }
                    CTFont::with_name(&CFString::from_str(name), size, null())
                }
                None => {
                    let kind = if style.bold { CTFontUIFontType::EmphasizedSystem } else { CTFontUIFontType::System };
                    CTFont::new_ui_font_for_language(kind, size, None).unwrap_or_else(|| CTFont::with_name(&CFString::from_static_str("Helvetica"), size, null()))
                }
            };
            if style.italic {
                wanted |= CTFontSymbolicTraits::TraitItalic;
            }
            let with = |wanted: CTFontSymbolicTraits| (!wanted.is_empty()).then(|| base.copy_with_symbolic_traits(size, null(), wanted, wanted)).flatten();
            with(wanted).unwrap_or_else(|| {
                let bold = with(wanted & CTFontSymbolicTraits::TraitBold).unwrap_or_else(|| base.clone());
                let lean = CGAffineTransform { a: 1.0, b: 0.0, c: LEAN, d: 1.0, tx: 0.0, ty: 0.0 };
                if style.italic { bold.copy_with_attributes(size, &lean, None) } else { bold }
            })
        };
        // The room between lines is below each of them.
        // SAFETY: plain questions.
        let (above, below, between) = unsafe { (font.ascent(), font.descent(), font.leading()) };
        Font { font, above: above.ceil() as i32, below: (below + between).ceil() as i32 }
    }

    fn known(&mut self) -> &[String] {
        self.families.get_or_insert_with(|| {
            // SAFETY: Apple says it is a list of texts.
            let names: CFRetained<CFArray<CFString>> = unsafe { CFRetained::cast_unchecked(CTFontManagerCopyAvailableFontFamilyNames()) };
            // Those with a dot are for macOS itself.
            let mut names: Vec<String> = names.iter().map(|name| name.to_string()).filter(|name| !name.starts_with('.')).collect();
            names.sort();
            names.dedup();
            names
        })
    }
}

/// `is_from_right`: which way the whole line goes, whatever its letters are.
fn line(text: &str, font: &CTFont, is_from_right: bool) -> Option<CFRetained<CTLine>> {
    let direction = if is_from_right { CTWritingDirection::RightToLeft } else { CTWritingDirection::LeftToRight };
    // SAFETY: the setting is read before this returns, and each name has a value of the type that Apple says.
    unsafe {
        let setting = CTParagraphStyleSetting { spec: CTParagraphStyleSpecifier::BaseWritingDirection, valueSize: size_of::<CTWritingDirection>(), value: NonNull::from(&direction).cast() };
        let paragraph = CTParagraphStyle::new(&setting, 1);
        let names = [kCTFontAttributeName, kCTForegroundColorFromContextAttributeName, kCTParagraphStyleAttributeName];
        let values: [&CFType; 3] = [font.as_ref(), CFBoolean::new(true).as_ref(), paragraph.as_ref()];
        let looks = CFDictionary::<CFString, CFType>::from_slices(&names, &values);
        let text = CFAttributedString::new(None, Some(&CFString::from_str(text)), Some(looks.as_opaque()))?;
        Some(CTLine::with_attributed_string(&text))
    }
}

fn width(line: &CTLine) -> f64 {
    // SAFETY: without places for the rest, it only says this.
    unsafe { line.typographic_bounds(null_mut(), null_mut(), null_mut()) }
}

fn lines(text: &str, font: &Font) -> Vec<Option<CFRetained<CTLine>>> {
    let is_from_right = direction(text) == Some(true);
    text.split('\n').map(|part| line(part.trim_end_matches('\r'), &font.font, is_from_right)).collect()
}

fn size(lines: &[Option<CFRetained<CTLine>>], font: &Font) -> (i32, i32) {
    let widest = lines.iter().flatten().map(|line| width(line)).fold(0.0, f64::max);
    (widest.ceil() as i32, lines.len() as i32 * font.height())
}

impl Fonts for SystemFonts {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        let font = self.font(style);
        size(&lines(text, &font), &font)
    }

    fn draw(&mut self, text: &str, style: &Style) -> Mask {
        /// Only how solid it is.
        const ALPHA_ONLY: u32 = 7;
        let font = self.font(style);
        let lines = lines(text, &font);
        let (width, height) = size(&lines, &font);
        let mut cover = vec![0u8; width as usize * height as usize];
        if cover.is_empty() {
            return Mask { cover, width, height };
        }
        // SAFETY: the memory is as large as macOS is told, and stays until the context is gone.
        let context = unsafe { CGBitmapContextCreate(cover.as_mut_ptr().cast(), width as usize, height as usize, 8, width as usize, None, ALPHA_ONLY) };
        if let Some(context) = context {
            CGContext::set_should_smooth_fonts(Some(&context), false);
            for (i, line) in lines.iter().enumerate() {
                let Some(line) = line else { continue };
                let from_top = i as i32 * font.height() + font.above;
                CGContext::set_text_position(Some(&context), 0.0, f64::from(height - from_top));
                // SAFETY: both are there.
                unsafe { line.draw(&context) };
            }
        }
        Mask { cover, width, height }
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        carets(&self.edges(line, style))
    }

    fn edges(&mut self, text: &str, style: &Style) -> Vec<(i32, i32)> {
        let font = self.font(style);
        let Some(line) = line(text, &font.font, direction(text) == Some(true)) else { return Vec::new() };
        let stops = Rc::new(RefCell::new(Vec::new()));
        let found = stops.clone();
        let block = block2::RcBlock::new(move |at: f64, unit: isize, is_start: Bool, _: *mut Bool| {
            found.borrow_mut().push((at, unit.max(0) as usize, is_start.as_bool()));
        });
        // SAFETY: the block takes what macOS gives it, and is not kept.
        unsafe { CTLineEnumerateCaretOffsets(&line, &block) };
        let stops = stops.borrow();
        edges(text, &stops)
    }

    fn emoji(&mut self, emoji: &str, size: i32) -> Option<Image> {
        // As large as on the other systems.
        let side = (size as f32 * 1.4) as i32 + 4;
        // SAFETY: a name and a number.
        let font = unsafe { CTFont::with_name(&CFString::from_static_str("Apple Color Emoji"), size.max(1).into(), null()) };
        let line = line(emoji, &font, false)?;
        let wide = width(&line);
        if wide <= 0.0 {
            return None;
        }
        // It is wider than the font is high, and would leave the picture.
        let fit = (f64::from(size) * 1.37 / wide).min(1.0);
        // SAFETY: plain questions.
        let (above, below) = unsafe { (font.ascent() * fit, font.descent() * fit) };
        let mut pixels = vec![0; (side * side) as usize];
        let done = draw_in(&mut pixels, (side, side), srgb().as_deref(), |context| {
            CGContext::scale_ctm(Some(context), fit, fit);
            let baseline = (f64::from(side) - above - below) / 2.0 + below;
            CGContext::set_text_position(Some(context), 0.0, baseline / fit);
            // SAFETY: both are there.
            unsafe { line.draw(context) };
        });
        let has_any = pixels.iter().any(|pixel| *pixel != 0);
        (done && has_any).then(|| Image { pixels: pixels.into_iter().map(divided).collect(), width: side, height: side })
    }

    fn families(&mut self) -> Vec<String> {
        self.known().to_vec()
    }
}
