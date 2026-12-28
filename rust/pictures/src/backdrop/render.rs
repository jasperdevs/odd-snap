use super::style::{Frame, Placement, Shape, Style};
use super::{balance, colors, frames, waves};
use crate::paint::{area, blank, channel, circle, fill, fill_with, grow, line_width, moved, put_over, rectangle, rounded, rounded_line, Figure, Inside};
use crate::scale::{resized, stretched};
use oddsnap_core::geometry::Rect;
use oddsnap_core::image::Image;

/// Several colors are blended into each other, one is solid.
#[rustfmt::skip]
pub const PRESETS: [(&str, &[u32]); 19] = [
    ("sunset", &[0xFFFF_B27A, 0xFFFF_7A93, 0xFFFF_9A76, 0xFF8E_62E8, 0xFFE5_6BB8]),
    ("peach", &[0xFFFF_E7CF, 0xFFFF_C7A6, 0xFFFF_B3B0, 0xFFF7_A3C4, 0xFFFF_D9C0]),
    ("candy", &[0xFFFF_D3EC, 0xFFA9_C9FF, 0xFFFF_A6D6, 0xFFB7_9CFF, 0xFFF3_C6FF]),
    ("lavender", &[0xFFEF_E4FF, 0xFFC6_B4FF, 0xFFB9_D3FF, 0xFF9C_8CF5, 0xFFD9_C8FF]),
    ("aurora", &[0xFFB9_F7D8, 0xFF5E_C8F2, 0xFF4F_E0C0, 0xFF6A_6CF0, 0xFF7F_D9E8]),
    ("ocean", &[0xFF86_E6F5, 0xFF3F_9DFF, 0xFF58_C4FA, 0xFF27_46C7, 0xFF3B_7BF0]),
    ("mint", &[0xFFE6_FBF0, 0xFFA5_E8D8, 0xFFC9_F2DD, 0xFF6C_C6CF, 0xFFB8_ECE4]),
    ("meadow", &[0xFFF3_F6A0, 0xFF9B_DD6B, 0xFFC9_E86F, 0xFF2C_9C8B, 0xFF6C_C97A]),
    ("ember", &[0xFFFF_D577, 0xFFFF_8744, 0xFFF9_5F52, 0xFF8A_2357, 0xFFFF_9F45]),
    ("rose", &[0xFFFF_E1E6, 0xFFFF_AFC0, 0xFFF5_8BA9, 0xFFB6_4A78, 0xFFFF_C4CE]),
    ("forest", &[0xFFBF_E0AE, 0xFF4E_9A72, 0xFF7D_BB8A, 0xFF12_3F3B, 0xFF2F_7561]),
    ("midnight", &[0xFF4A_63B8, 0xFF25_2E66, 0xFF51_3B96, 0xFF0C_1030, 0xFF33_428C]),
    ("ice", &[0xFFFF_FFFF, 0xFFDC_EBFF, 0xFFF0_F0FF, 0xFFBF_D3F5, 0xFFE9_F3FF]),
    ("graphite", &[0xFF5A_606D, 0xFF34_3841, 0xFF45_4A55, 0xFF15_171B, 0xFF3C_414B]),
    ("white", &[0xFFFF_FFFF]),
    ("cream", &[0xFFF5_EFE3]),
    ("gray", &[0xFFB4_BAC4]),
    ("blue", &[0xFF1D_55C9]),
    ("black", &[0xFF0F_0F10]),
];

/// The size of the result for a framed screenshot of the given size, and where the screenshot goes.
fn measure(width: i32, height: i32, style: &Style) -> (i32, i32, Rect) {
    let padding = (f64::from(width.max(height)) * style.padding.clamp(0.0, 30.0) / 100.0).round_ties_even();
    let (mut wide, mut tall) = (f64::from(width) + padding * 2.0, f64::from(height) + padding * 2.0);
    let ratio = match style.shape {
        Shape::Auto => wide / tall,
        Shape::Square => 1.0,
        Shape::Landscape4x3 => 4.0 / 3.0,
        Shape::Widescreen16x9 => 16.0 / 9.0,
        Shape::Portrait4x5 => 4.0 / 5.0,
        Shape::Portrait9x16 => 9.0 / 16.0,
    };
    // The background grows to the shape; the screenshot never shrinks.
    if wide / tall < ratio {
        wide = tall * ratio;
    } else {
        tall = wide / ratio;
    }
    let (wide, tall) = (wide.round_ties_even() as i32, tall.round_ties_even() as i32);
    let (right, bottom) = (wide - width, tall - height);
    let (x, y) = match style.placement {
        Placement::Center => (right / 2, bottom / 2),
        Placement::Top => (right / 2, 0),
        Placement::Bottom => (right / 2, bottom),
        Placement::Left => (0, bottom / 2),
        Placement::Right => (right, bottom / 2),
    };
    (wide, tall, Rect::new(x, y, width, height))
}

/// Where the screenshot itself ends up, inside its frame.
pub fn place(source: &Image, style: &Style) -> Rect {
    let (part, margin) = balance::measure(source, style);
    let (width, height) = (part.w + margin * 2, part.h + margin * 2);
    let (left, top, right, bottom) = frames::measure(width, height, style.frame);
    let (_, _, picture) = measure(width + left + right, height + top + bottom, style);
    Rect::new(picture.x + left + margin - part.x, picture.y + top + margin - part.y, source.width, source.height)
}

/// `picture` is what [`Style::needs_picture`] asks for, or none when it could not be opened. No result means that there
/// is not enough memory.
pub fn render(source: &Image, style: &Style, picture: Option<&Image>) -> Option<Image> {
    let balanced = balance::apply(source, style);
    let shown = balanced.as_ref().unwrap_or(source);
    let framed = frames::add(shown, style.frame);
    let framed = framed.as_ref().unwrap_or(shown);
    let (width, height, at) = measure(framed.width, framed.height, style);
    let mut result = render_background(source, style, picture, width, height)?;

    let unit = framed.width.max(framed.height) as f32 / 1000.0;
    let radius = (style.corners.clamp(0.0, 60.0) as f32 * unit).min(framed.width.min(framed.height) as f32 / 2.0);
    // Against an edge, the corners there are outside the picture.
    let body = reach(at, style.placement, (radius + 60.0 * unit).ceil() as i32);
    let area = area(body);
    if style.shadow > 0.0 {
        let strength = (style.shadow / 100.0).clamp(0.0, 1.0) as f32;
        paint_shadow(&mut result, &rounded(area, radius.max(1.0)), unit, strength);
    }
    frames::paint_around(&mut result, style.frame, body, radius, unit);

    let pixel = |x: i32, y: i32| framed.pixels[((y - at.y) * framed.width + x - at.x) as usize];
    let shape = if radius < 0.5 { rectangle(area) } else { rounded(area, radius) };
    fill_with(&mut result, &[shape], Inside::Odd, at, pixel);

    if style.background != Style::TRANSPARENT && style.frame != Frame::Edge && is_dark(source) {
        // A faint light edge, like Windows draws, or a dark screenshot melts into a dark background.
        let line = unit.max(1.0);
        fill(&mut result, &rounded_line(grow(area, line / 2.0), radius + line / 2.0, line), Inside::Odd, 0x2EFF_FFFF);
    }
    Some(result)
}

fn reach(picture: Rect, placement: Placement, by: i32) -> Rect {
    let Rect { x, y, w, h } = picture;
    match placement {
        Placement::Center => picture,
        Placement::Top => Rect::new(x, y - by, w, h + by),
        Placement::Bottom => Rect::new(x, y, w, h + by),
        Placement::Left => Rect::new(x - by, y, w + by, h),
        Placement::Right => Rect::new(x, y, w + by, h),
    }
}

/// Just the background, also for showing what can be chosen.
pub fn render_background(source: &Image, style: &Style, picture: Option<&Image>, width: i32, height: i32) -> Option<Image> {
    let mut result = blank(width, height, 0)?;
    match style.background.as_str() {
        Style::TRANSPARENT => {}
        Style::BLUR => result = blurred(source, width, height),
        Style::BLUE => paint_selection(&mut result, 0xFF08_228A, 0xFF0B_2FB8),
        Style::SUNSET => paint_selection(&mut result, 0xFFB5_432F, 0xFFEC_6C45),
        Style::NIGHT => paint_selection(&mut result, 0xFF06_0A20, 0xFF10_183F),
        Style::MATCH => colors::paint(&mut result, &colors::matching(source), 0),
        name => {
            let own = parse_colors(style.own_color_list.as_deref().unwrap_or(""));
            if let Some(picture) = picture.filter(|_| style.needs_picture()) {
                result = covering(picture, width, height);
            } else if let Some((_, look)) = waves::ALL.iter().find(|look| look.0 == name) {
                colors::fill(&mut result, &waves::paint(look, width, height));
            } else if name == Style::OWN_COLORS && !own.is_empty() {
                colors::paint(&mut result, &own, 0);
            } else {
                // The first one also when a picture can no longer be opened.
                let layout = PRESETS.iter().position(|preset| preset.0 == name).unwrap_or(0);
                colors::paint(&mut result, PRESETS[layout].1, layout);
            }
        }
    }
    Some(result)
}

/// Reads colors like "#FF8800, 2266CC". Anything that is not a color is skipped.
fn parse_colors(text: &str) -> Vec<u32> {
    text.split([',', ' ', ';'])
        .map(|part| part.trim_start_matches('#'))
        .filter(|part| part.len() == 6 && part.bytes().all(|c| c.is_ascii_hexdigit()))
        .filter_map(|part| u32::from_str_radix(part, 16).ok())
        .map(|color| 0xFF00_0000 | color)
        .take(5)
        .collect()
}

/// Fills the whole size, so some of the picture may be outside.
fn covering(picture: &Image, width: i32, height: i32) -> Image {
    let scale = (width as f32 / picture.width as f32).max(height as f32 / picture.height as f32);
    let (w, h) = (picture.width as f32 * scale, picture.height as f32 * scale);
    stretched(picture, ((width as f32 - w) / 2.0, (height as f32 - h) / 2.0, w, h), width, height)
}

fn blurred(source: &Image, width: i32, height: i32) -> Image {
    // Shrinking to a handful of pixels and blurring those is fast at any size, and no text survives it.
    let scale = 48.0 / f64::from(source.width.max(source.height));
    let small = |size: i32| ((f64::from(size) * scale) as i32).max(4);
    let mut tiny = resized(source, small(source.width), small(source.height));
    blur(&mut tiny, 4);
    colors::enliven(&mut tiny);
    covering(&tiny, width, height)
}

fn paint_shadow(to: &mut Image, shape: &[(f32, f32)], unit: f32, strength: f32) {
    // Drawn small and scaled up: a soft shadow has no detail to lose.
    let shrink = (to.width.max(to.height) as f32 / 400.0).max(1.0);
    let size = |size: i32| (size as f32 / shrink).ceil() as i32;
    let mut small = Image { pixels: vec![0; size(to.width) as usize * size(to.height) as usize], width: size(to.width), height: size(to.height) };
    // Half a pixel down and to the right, as GDI+ does by itself.
    let shape: Figure = moved(shape, 1.0 / shrink, 0.5, 14.0 * unit / shrink + 0.5);
    fill(&mut small, &[shape], Inside::Odd, ((190.0 * strength) as u32) << 24);
    blur(&mut small, ((15.0 * unit / shrink).round_ties_even() as usize).max(1));
    let (width, height) = ((small.width as f32 * shrink).round_ties_even(), (small.height as f32 * shrink).round_ties_even());
    put_over(to, &stretched(&small, (0.0, 0.0, width, height), to.width, to.height));
}

/// The title bar follows what is right below it.
pub fn is_dark(source: &Image) -> bool {
    let rows = source.height.min(24) as usize;
    let (mut sum, mut count) = (0, 0);
    for y in (0..rows).step_by((rows / 4).max(1)) {
        for x in (0..source.width as usize).step_by((source.width as usize / 40).max(1)) {
            let pixel = source.pixels[y * source.width as usize + x];
            sum += (channel(pixel, 16) * 299 + channel(pixel, 8) * 587 + channel(pixel, 0) * 114) / 1000;
            count += 1;
        }
    }
    count > 0 && sum / count < 110
}

/// A selected area that follows the edge of the picture, dark on the outside, like while capturing.
fn paint_selection(to: &mut Image, around: u32, inside: u32) {
    let shorter = to.width.min(to.height) as f32;
    // Smaller than this, a line around the area would only look like a mistake.
    let with_line = shorter >= 200.0;
    let inset = shorter * if with_line { 0.035 } else { 0.1 };
    let (line, handle) = (line_width(shorter * 0.0025), shorter * 0.0075);
    let area = (inset, inset, to.width as f32 - inset * 2.0, to.height as f32 - inset * 2.0);
    to.pixels.fill(around);
    fill(to, &[rectangle(area)], Inside::Odd, inside);
    if with_line {
        fill(to, &[rectangle(grow(area, line / 2.0)), rectangle(grow(area, -line / 2.0))], Inside::Odd, 0xFFFF_FFFF);
        for corner in rectangle(area) {
            fill(to, &[circle(corner, handle)], Inside::Odd, 0xFFFF_FFFF);
        }
    }
}

/// Every pixel becomes the average of those around it, three times.
fn blur(image: &mut Image, radius: usize) {
    let (width, height) = (image.width as usize, image.height as usize);
    // Colors multiplied by their alpha, so hidden ones do not show.
    let mut values: Vec<[u32; 4]> = image
        .pixels
        .iter()
        .map(|p| [0, 8, 16, 24].map(|shift| if shift == 24 { p >> 24 } else { (channel(*p, shift) * (p >> 24) + 127) / 255 }))
        .collect();
    let mut line = vec![[0; 4]; width.max(height)];
    for _ in 0..3 {
        for y in 0..height {
            blur_line(&mut values, y * width, 1, &mut line[..width], radius);
        }
        for x in 0..width {
            blur_line(&mut values, x, width, &mut line[..height], radius);
        }
    }
    for (pixel, value) in image.pixels.iter_mut().zip(&values) {
        let alpha = value[3];
        let part = |i: usize| (value[i] * 255 + alpha / 2).checked_div(alpha).unwrap_or(0).min(255) << (i * 8);
        *pixel = alpha << 24 | part(2) | part(1) | part(0);
    }
}

fn blur_line(values: &mut [[u32; 4]], start: usize, step: usize, line: &mut [[u32; 4]], radius: usize) {
    for (i, value) in line.iter_mut().enumerate() {
        *value = values[start + i * step];
    }
    let last = line.len() - 1;
    let window = radius as u32 * 2 + 1;
    let mut sum: [u32; 4] = std::array::from_fn(|c| line[0][c] * radius as u32 + (0..=radius).map(|i| line[i.min(last)][c]).sum::<u32>());
    for i in 0..=last {
        for c in 0..4 {
            values[start + i * step][c] = sum[c] / window;
            sum[c] = sum[c] + line[(i + radius + 1).min(last)][c] - line[i.saturating_sub(radius)][c];
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const STEEL_BLUE: u32 = 0xFF46_82B4;

    pub fn sloppy() -> Image {
        let mut picture = blank(900, 600, 0xFFFF_FFFF).unwrap();
        fill(&mut picture, &[rectangle((20.0, 60.0, 500.0, 300.0))], Inside::Odd, STEEL_BLUE);
        picture
    }

    fn at(image: &Image, x: i32, y: i32) -> u32 {
        image.pixels[(y * image.width + x) as usize]
    }

    #[test]
    fn place_finds_the_screenshot_in_the_result() {
        let source = sloppy();
        for frame in 0..8 {
            for placement in 0..5 {
                for even_margins in [false, true] {
                    let style = Style {
                        frame: Frame::from_number(frame),
                        placement: Placement::from_number(placement),
                        even_margins,
                        shadow: 0.0,
                        ..Style::of("black")
                    };
                    let result = render(&source, &style, None).unwrap();
                    let place = place(&source, &style);
                    let pixel = |x: i32, y: i32| at(&result, place.x + x, place.y + y);
                    assert_eq!([pixel(20, 60), pixel(19, 59), pixel(519, 359)], [STEEL_BLUE, 0xFFFF_FFFF, STEEL_BLUE], "{style:?}");
                }
            }
        }
    }

    #[test]
    fn the_background_grows_to_the_shape_and_the_screenshot_keeps_its_size() {
        for (shape, ratio) in [(Shape::Square, 1.0), (Shape::Widescreen16x9, 16.0 / 9.0), (Shape::Portrait9x16, 9.0 / 16.0)] {
            let (width, height, picture) = measure(800, 500, &Style { shape, padding: 5.0, ..Style::default() });
            assert_eq!((picture.w, picture.h), (800, 500));
            assert!((f64::from(width) / f64::from(height) - ratio).abs() < 0.005);
            assert!(picture.x >= 40 && picture.y >= 40 && (picture.x - (width - picture.right())).abs() <= 1);
        }
    }

    #[test]
    fn every_pixel_of_the_screenshot_stays() {
        let pixels = (0..60 * 40).map(|i| 0xFF00_0000 | (i * 0x01_0305)).collect();
        let source = Image { pixels, width: 60, height: 40 };
        for corners in [0.0, 20.0] {
            let style = Style { corners, ..Style::default() };
            let result = render(&source, &style, None).unwrap();
            let place = place(&source, &style);
            for y in 4..36 {
                for x in 4..56 {
                    assert_eq!(at(&source, x, y), at(&result, place.x + x, place.y + y));
                }
            }
        }
    }

    #[test]
    fn backgrounds_fill_the_whole_picture_but_for_none() {
        let source = blank(60, 40, 0).unwrap();
        let names = ["a look from a newer version", Style::OWN_IMAGE, Style::OWN_COLORS, Style::WALLPAPER, Style::MATCH, Style::BLUE];
        for name in names.into_iter().chain(waves::ALL.iter().map(|w| w.0)) {
            let result = render_background(&source, &Style::of(name), None, 90, 160).unwrap();
            assert!(result.pixels.iter().all(|p| p >> 24 == 255), "{name}");
        }
        let none = Style { shadow: 0.0, padding: 10.0, ..Style::of(Style::TRANSPARENT) };
        assert_eq!(render(&source, &none, None).unwrap().pixels[0], 0);
    }

    #[test]
    fn a_chosen_picture_fills_the_space() {
        let picture = Image { pixels: vec![0xFF11_2233; 12], width: 4, height: 3 };
        let result = render_background(&sloppy(), &Style::of(Style::OWN_IMAGE), Some(&picture), 50, 90).unwrap();
        assert!(result.pixels.iter().all(|p| *p == 0xFF11_2233));
    }

    #[test]
    fn what_is_not_a_color_is_skipped() {
        assert_eq!(parse_colors("#FF8800, zz;2266cc é12345"), [0xFFFF_8800, 0xFF22_66CC]);
        assert_eq!(parse_colors("111111 222222 333333 444444 555555 666666").len(), 5);
    }
}
