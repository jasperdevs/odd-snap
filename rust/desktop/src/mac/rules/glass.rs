//! A picture that was drawn on a plain surface, with glass in place of that surface.

use oddsnap_core::geometry::Rect;
use oddsnap_core::look::Color;

/// How much of the surface stays on Liquid Glass, or what is written on it could not be read over some windows. The glass
/// that macOS had before is quiet enough by itself.
pub const VEIL: u32 = 135;

pub struct Glass {
    /// Where it is in the window.
    pub area: Rect,
    /// Parts of it that stay as they are: pictures.
    pub solid: Vec<Rect>,
    pub surface: Color,
    pub veil: u32,
}

impl Glass {
    /// A part of a picture that is `width` wide, whose colors are multiplied by how solid they are. The answer is as large
    /// as the part.
    pub fn seen_through(&self, pixels: &[u32], width: i32, part: Rect) -> Vec<u32> {
        // The edge of the glass shines, so nothing is over that.
        let inside = Rect::new(self.area.x + 1, self.area.y + 1, self.area.w - 2, self.area.h - 2);
        let mut seen = Vec::with_capacity(part.w as usize * part.h as usize);
        for y in part.y..part.bottom() {
            for x in part.x..part.right() {
                let (pixel, at) = (pixels[(y * width + x) as usize], oddsnap_core::geometry::Point { x, y });
                let is_glass = self.area.contains(at) && !self.solid.iter().any(|solid| solid.contains(at));
                let veil = if inside.contains(at) { self.veil } else { 0 };
                seen.push(if is_glass { without(pixel, self.surface, veil) } else { pixel });
            }
        }
        seen
    }
}

/// Takes the surface out of a pixel, and leaves `veil` of 255 of it. What was drawn on it stays, as see-through as it can
/// be to look the same on that surface.
fn without(pixel: u32, surface: Color, veil: u32) -> u32 {
    let cover = pixel >> 24;
    if cover == 0 {
        return 0;
    }
    let whole = f64::from(cover);
    let part = |shift: u32| f64::from(pixel >> shift & 255);
    let channels = [(16, surface.r), (8, surface.g), (0, surface.b)].map(|(shift, back)| (shift, part(shift), f64::from(back) / 255.0));
    let mut ink: f64 = 0.0;
    for (_, color, back) in channels {
        let more = color - whole * back;
        // Rounding is not something that was drawn.
        if more.abs() > 1.0 {
            ink = ink.max(if more > 0.0 { more / (1.0 - back) } else { -more / back });
        }
    }
    let ink = ink.min(whole);
    let left = (whole - ink) * f64::from(veil) / 255.0;
    let alpha = (ink + left).round() as u32;
    channels.iter().fold(alpha << 24, |all, (shift, color, back)| {
        let drawn = (color - (whole - ink) * back).clamp(0.0, ink);
        all | ((drawn + left * back).round() as u32).min(alpha) << shift
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: Color = Color::rgb(42, 42, 44);

    fn over(pixel: u32, below: Color) -> [i32; 3] {
        let rest = 255 - (pixel >> 24);
        [(16, below.r), (8, below.g), (0, below.b)].map(|(shift, back)| ((pixel >> shift & 255) + (u32::from(back) * rest + 127) / 255) as i32)
    }

    #[test]
    fn on_the_old_surface_nothing_changes() {
        for (surface, colors) in [
            (DARK, [0xFF2A_2A2C, 0xFFFF_FFFF, 0xFF37_3739, 0xFF00_7AFF, 0xFF00_0000]),
            (Color::rgb(246, 246, 246), [0xFFF6_F6F6, 0xFF18_1818, 0xFFED_EDED, 0xFFFF_CC00, 0xFFFF_FFFF]),
        ] {
            for color in colors {
                for veil in [0, VEIL] {
                    let (now, before) = (over(without(color, surface, veil), surface), over(color, surface));
                    assert!(now.iter().zip(before).all(|(a, b)| (a - b).abs() <= 1), "{color:X} {veil}: {now:?}, not {before:?}");
                }
            }
        }
    }

    #[test]
    fn the_surface_goes_and_what_is_on_it_stays() {
        assert_eq!(without(0xFF2A_2A2C, DARK, 0), 0);
        assert_eq!(without(0xFF2B_292C, DARK, 0), 0);
        assert_eq!(without(0xFF2A_2A2C, DARK, VEIL), 0x8716_1617);
        assert_eq!(without(0xFFFF_FFFF, DARK, VEIL), 0xFFFF_FFFF);
        // White that lets most of the surface through.
        let hover = without(0xFF37_3739, DARK, 0);
        assert!((14..=17).contains(&(hover >> 24)) && hover & 255 == hover >> 24, "{hover:X}");
        // The round corner of the surface.
        assert_eq!(without(0x8015_1516, DARK, 0), 0);
        assert_eq!(without(0, DARK, VEIL), 0);
    }

    #[test]
    fn no_color_is_stronger_than_it_is_solid() {
        for i in 0..20_000_u32 {
            let random = i.wrapping_mul(2_654_435_761);
            let alpha = random >> 24;
            let pixel = [16, 8, 0].iter().fold(alpha << 24, |all, shift| all | ((random >> shift & 255) * alpha / 255) << shift);
            for (surface, veil) in [(DARK, 0), (DARK, VEIL), (Color::rgb(0, 128, 255), VEIL)] {
                let seen = without(pixel, surface, veil);
                assert!([16, 8, 0].iter().all(|shift| seen >> shift & 255 <= seen >> 24) && seen >> 24 <= alpha, "{pixel:X} {seen:X}");
            }
        }
    }

    #[test]
    fn pictures_edges_and_other_parts_stay() {
        let glass = Glass { area: Rect::new(1, 0, 5, 5), solid: vec![Rect::new(3, 2, 1, 1)], surface: DARK, veil: VEIL };
        let pixels = vec![0xFF2A_2A2C; 8 * 5];
        let seen = glass.seen_through(&pixels, 8, Rect::new(0, 0, 8, 5));
        let at = |x: usize, y: usize| seen[y * 8 + x];
        assert_eq!([at(0, 2), at(6, 2), at(3, 2)], [0xFF2A_2A2C; 3]);
        assert_eq!([at(1, 2), at(5, 2), at(3, 0), at(3, 4)], [0; 4]);
        assert_eq!([at(2, 2), at(4, 3)], [0x8716_1617; 2]);
        assert_eq!(glass.seen_through(&pixels, 8, Rect::new(2, 2, 2, 1)), [at(2, 2), at(3, 2)]);
    }
}
