//! Text as the desktop draws it, with Pango. It chooses other fonts for letters that the usual one does not have, and puts
//! both directions of writing in order.

use super::{config_folder, is_desktop, programs};
use crate::plain::read_files;
use gtk4::cairo::{self, ffi::cairo_t};
use gtk4::glib::translate::{from_glib_full, ToGlibPtr};
use gtk4::pango::{self, ffi::PangoFontMap, ffi::PangoLayout, prelude::*};
use oddsnap_core::image::Image;
use oddsnap_core::text::{Fonts, Mask, Style};
use std::sync::OnceLock;

// Pango without this part cannot draw. GTK needs it too, so it is always there.
#[link(name = "pangocairo-1.0")]
extern "C" {
    fn pango_cairo_font_map_new() -> *mut PangoFontMap;
    fn pango_cairo_show_layout(to: *mut cairo_t, layout: *mut PangoLayout);
}

/// The font that the user chose for the desktop.
fn own() -> &'static str {
    static OWN: OnceLock<String> = OnceLock::new();
    OWN.get_or_init(|| {
        let of_kde = || read_files::kde_font(&std::fs::read_to_string(config_folder().join("kdeglobals")).ok()?).map(str::to_owned);
        let of_gnome = || read_files::gnome_font(&programs::ask("gsettings", &["get", "org.gnome.desktop.interface", "font-name"])?).map(str::to_owned);
        let found = if is_desktop("KDE") { of_kde() } else { of_gnome() };
        found.unwrap_or_else(|| "sans-serif".into())
    })
}

/// Everything Pango has here belongs to one thread, and each thread makes its own.
#[derive(Default)]
pub struct SystemFonts {
    context: Option<pango::Context>,
    /// Made once, because it is asked for with every move of the mouse.
    made: Vec<(Style, Font)>,
}

#[derive(Clone)]
struct Font {
    about: pango::FontDescription,
    height: i32,
    /// From the top to where the letters stand, in the units of Pango.
    baseline: i32,
}

/// One line, and how far down it goes so that all of them stand at the same height. Other fonts can be higher.
struct Line {
    layout: pango::Layout,
    lower: f64,
}

const UNIT: f64 = pango::SCALE as f64;

fn draw_layout(on: &cairo::Context, layout: &pango::Layout) {
    // SAFETY: both are alive, and this is what the call wants.
    unsafe { pango_cairo_show_layout(on.to_raw_none(), layout.to_glib_none().0) };
}

impl SystemFonts {
    fn context(&mut self) -> &pango::Context {
        self.context.get_or_insert_with(|| {
            // SAFETY: it gives a new one, which is ours.
            let map: pango::FontMap = unsafe { from_glib_full(pango_cairo_font_map_new()) };
            map.create_context()
        })
    }

    fn font(&mut self, style: &Style) -> Font {
        if let Some((_, font)) = self.made.iter().find(|(made, _)| made == style) {
            return font.clone();
        }
        let mut about = pango::FontDescription::new();
        about.set_family(style.family.as_deref().unwrap_or(own()));
        about.set_absolute_size(f64::from(style.size.round().max(1.0)) * UNIT);
        about.set_weight(if style.bold { pango::Weight::Bold } else { pango::Weight::Normal });
        about.set_style(if style.italic { pango::Style::Italic } else { pango::Style::Normal });
        let layout = pango::Layout::new(self.context());
        layout.set_font_description(Some(&about));
        let font = Font { about, height: layout.pixel_size().1, baseline: layout.baseline() };
        self.made.push((style.clone(), font.clone()));
        font
    }

    fn line(&mut self, text: &str, style: &Style) -> Line {
        let font = self.font(style);
        let layout = pango::Layout::new(self.context());
        layout.set_font_description(Some(&font.about));
        // A line that ends with \r would be two.
        layout.set_single_paragraph_mode(true);
        layout.set_text(text);
        let lower = f64::from(font.baseline - layout.baseline()) / UNIT;
        Line { layout, lower }
    }
}

impl Fonts for SystemFonts {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        let width = text.split('\n').map(|line| self.line(line, style).layout.pixel_size().0).max().unwrap_or(0);
        (width, self.font(style).height * text.split('\n').count() as i32)
    }

    fn draw(&mut self, text: &str, style: &Style) -> Mask {
        let (width, height) = self.measure(text, style);
        let nothing = || Mask { cover: vec![0; width as usize * height as usize], width, height };
        if width == 0 || height == 0 {
            return nothing();
        }
        let Ok(mut surface) = cairo::ImageSurface::create(cairo::Format::A8, width, height) else { return nothing() };
        let line_height = f64::from(self.font(style).height);
        if let Ok(on) = cairo::Context::new(&surface) {
            for (i, text) in text.split('\n').enumerate() {
                let line = self.line(text, style);
                on.move_to(0.0, i as f64 * line_height + line.lower);
                draw_layout(&on, &line.layout);
            }
        }
        let stride = surface.stride() as usize;
        let Ok(data) = surface.data() else { return nothing() };
        Mask { cover: data.chunks(stride).take(height as usize).flat_map(|row| &row[..width as usize]).copied().collect(), width, height }
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        let edges = self.edges(line, style);
        edges.iter().map(|edge| edge.0).chain([edges.last().map_or(0, |last| last.1)]).collect()
    }

    fn edges(&mut self, line: &str, style: &Style) -> Vec<(i32, i32)> {
        let layout = self.line(line, style).layout;
        let pixels = |units: i32| (f64::from(units) / UNIT).round() as i32;
        line.char_indices()
            .map(|(at, _)| {
                // The width is negative where the text goes to the left.
                let place = layout.index_to_pos(at as i32);
                (pixels(place.x()), pixels(place.x() + place.width()))
            })
            .collect()
    }

    fn emoji(&mut self, emoji: &str, size: i32) -> Option<Image> {
        // The font is `size` high, with some room around it, as on the other systems.
        let side = (size as f32 * 1.4) as i32 + 4;
        let widest = f64::from(size) * 1.37;
        let layout = pango::Layout::new(self.context());
        layout.set_text(emoji);
        let mut about = pango::FontDescription::new();
        about.set_family("emoji");
        let mut set_size = |size: f64| {
            about.set_absolute_size(size.max(1.0) * UNIT);
            layout.set_font_description(Some(&about));
            f64::from(layout.size().0) / UNIT
        };
        let width = set_size(size.into());
        // Those of Noto are wider than the letters of the same size.
        if width > widest {
            set_size(f64::from(size) * widest / width);
        }
        if layout.unknown_glyphs_count() > 0 {
            return None;
        }
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, side, side).ok()?;
        {
            let on = cairo::Context::new(&surface).ok()?;
            on.set_source_rgb(1.0, 1.0, 1.0);
            let (width, height) = layout.size();
            on.move_to((f64::from(side) - f64::from(width) / UNIT) / 2.0, (f64::from(side) - f64::from(height) / UNIT) / 2.0);
            draw_layout(&on, &layout);
        }
        // The colors are multiplied by how solid they are.
        let divided = |bytes: &[u8]| {
            let pixel = u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let alpha = pixel >> 24;
            let part = |shift: u32| ((pixel >> shift & 255) * 255 + alpha / 2).checked_div(alpha).unwrap_or(0).min(255) << shift;
            alpha << 24 | part(16) | part(8) | part(0)
        };
        let stride = surface.stride() as usize;
        let data = surface.data().ok()?;
        let pixels = data.chunks(stride).flat_map(|row| row[..side as usize * 4].chunks_exact(4)).map(divided).collect();
        Some(Image { pixels, width: side, height: side })
    }

    fn families(&mut self) -> Vec<String> {
        let mut names: Vec<String> = self.context().list_families().iter().map(|family| family.name().to_string()).collect();
        names.sort();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_and_draws_the_same_size() {
        let (mut fonts, style) = (SystemFonts::default(), Style::bold(15.0));
        for text in ["800 × 600", "A & B\nlonger line", ""] {
            let mask = fonts.draw(text, &style);
            assert_eq!((mask.width, mask.height), fonts.measure(text, &style), "{text}");
            assert_eq!(mask.cover.iter().any(|cover| *cover > 200), !text.is_empty(), "{text}");
        }
        assert_eq!(fonts.measure("a\nb", &style).1, fonts.measure("", &style).1 * 2);
        let carets = fonts.carets("abc", &style);
        assert!(carets.len() == 4 && carets.is_sorted() && carets[3] > 0);
        assert_eq!(fonts.carets("", &style), [0]);
    }
}
