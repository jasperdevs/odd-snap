//! Finds a QR code or barcode in a picture, as `BarcodeService.cs` does with the same library.

use oddsnap_core::image::Image;
use rxing::{BarcodeFormat, DecodeHints, EncodeHints, MultiFormatWriter, Writer};
use std::collections::HashSet;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// With their names in history.
const FORMATS: [(BarcodeFormat, &str); 13] = [
    (BarcodeFormat::QR_CODE, "QR_CODE"),
    (BarcodeFormat::AZTEC, "AZTEC"),
    (BarcodeFormat::DATA_MATRIX, "DATA_MATRIX"),
    (BarcodeFormat::PDF_417, "PDF_417"),
    (BarcodeFormat::CODE_128, "CODE_128"),
    (BarcodeFormat::CODE_39, "CODE_39"),
    (BarcodeFormat::CODE_93, "CODE_93"),
    (BarcodeFormat::CODABAR, "CODABAR"),
    (BarcodeFormat::ITF, "ITF"),
    (BarcodeFormat::EAN_13, "EAN_13"),
    (BarcodeFormat::EAN_8, "EAN_8"),
    (BarcodeFormat::UPC_A, "UPC_A"),
    (BarcodeFormat::UPC_E, "UPC_E"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub text: String,
    /// Such as `QR_CODE`.
    pub format: &'static str,
}

#[derive(Clone)]
struct Gray {
    pixels: Vec<u8>,
    w: usize,
    h: usize,
}

impl Gray {
    fn middle_third(&self) -> Self {
        let from = self.h / 3;
        let to = (from + (self.h / 3).max(32)).min(self.h);
        Self { pixels: self.pixels[from * self.w..to * self.w].to_vec(), w: self.w, h: to - from }
    }

    fn turned(&self) -> Self {
        let pixels = (0..self.w).flat_map(|x| (0..self.h).rev().map(move |y| self.pixels[y * self.w + x])).collect();
        Self { pixels, w: self.h, h: self.w }
    }

    fn black_and_white(&self) -> Self {
        Self { pixels: self.pixels.iter().map(|p| if *p >= 150 { 255 } else { 0 }).collect(), ..*self }
    }

    fn doubled(&self) -> Self {
        let pixels = (0..self.h * 2).flat_map(|y| (0..self.w * 2).map(move |x| self.pixels[y / 2 * self.w + x / 2])).collect();
        Self { pixels, w: self.w * 2, h: self.h * 2 }
    }

    fn find(self) -> Option<Code> {
        if self.w == 0 || self.h == 0 {
            return None;
        }
        let mut hints = DecodeHints {
            PossibleFormats: Some(HashSet::from(FORMATS.map(|(format, _)| format))),
            TryHarder: Some(true),
            AlsoInverted: Some(true),
            ..Default::default()
        };
        let found = rxing::helpers::detect_in_luma_with_hints(self.pixels, self.w as u32, self.h as u32, None, &mut hints).ok()?;
        let format = FORMATS.iter().find(|(format, _)| format == found.getBarcodeFormat())?.1;
        Some(found.getText()).filter(|text| !text.trim().is_empty()).map(|text| Code { text: text.to_owned(), format })
    }
}

/// No other way is tried after this, and nobody waits longer than twice as long. What looks like noise can take minutes, and
/// nearly every code is found in the first second.
const LONGEST: Duration = Duration::from_secs(15);

/// Slow for a large picture without a code, so not on the thread of the windows.
pub fn find(image: &Image) -> Option<Code> {
    let (send, found) = mpsc::channel();
    let gray = gray(image);
    std::thread::spawn(move || send.send(find_in(gray, Instant::now() + LONGEST)));
    found.recv_timeout(LONGEST * 2).ok().flatten()
}

fn gray(image: &Image) -> Gray {
    let light = |p: &u32| {
        let [b, g, r, _] = p.to_le_bytes().map(u32::from);
        ((r * 299 + g * 587 + b * 114) / 1000) as u8
    };
    Gray { pixels: image.pixels.iter().map(light).collect(), w: image.width as usize, h: image.height as usize }
}

fn find_in(all: Gray, until: Instant) -> Option<Code> {
    let find = |gray: Gray| if Instant::now() < until { gray.find() } else { None };
    let turned = all.turned();
    // Barcodes are often found better without what is around them, turned, or with only black and white.
    if let Some(code) = [all.clone(), all.middle_third(), turned.clone(), turned.middle_third(), all.black_and_white()].into_iter().find_map(find) {
        return Some(code);
    }
    if all.w * all.h > 2_500_000 {
        return None;
    }
    let large = all.doubled();
    find(large.clone()).or_else(|| find(large.black_and_white()))
}

/// A clean picture of a code, for its message.
pub fn draw(code: &Code) -> Option<Image> {
    let format = FORMATS.iter().find(|(_, name)| *name == code.format)?.0;
    let (w, h, margin) = if code.format == "QR_CODE" { (200, 200, "1") } else { (360, 120, "4") };
    let hints = EncodeHints { Margin: Some(margin.into()), CharacterSet: Some("UTF-8".into()), ..Default::default() };
    let made = MultiFormatWriter.encode_with_hints(&code.text, &format, w, h, &hints).ok()?;
    let (w, h) = (made.getWidth(), made.getHeight());
    let pixels = (0..w * h).map(|i| if made.get(i % w, i / w) { 0xFF00_0000 } else { 0xFFFF_FFFF }).collect();
    Some(Image { pixels, width: w as i32, height: h as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code somewhere on a larger picture in these colors.
    fn on_a_picture(code: &Image, dark: u32, light: u32) -> Image {
        let (w, h) = (code.width + 120, code.height + 90);
        let mut pixels = vec![light; (w * h) as usize];
        for (y, row) in code.pixels.chunks_exact(code.width as usize).enumerate() {
            let start = (y + 40) * w as usize + 70;
            for (to, from) in pixels[start..].iter_mut().zip(row) {
                *to = if from & 1 == 0 { dark } else { light };
            }
        }
        Image { pixels, width: w, height: h }
    }

    #[test]
    fn finds_the_codes_it_draws() {
        let all = [
            ("QR_CODE", "https://example.com/?q=1"), ("QR_CODE", "Grüße, 世界 😀"), ("CODE_128", "OddSnap-128"), ("CODE_39", "ODDSNAP"),
            ("EAN_13", "4006381333931"), ("EAN_8", "96385074"), ("ITF", "12345670"), ("UPC_E", "01234565"),
            ("DATA_MATRIX", "small one"), ("PDF_417", "many lines of text"), ("AZTEC", "aztec"),
        ];
        for (format, text) in all {
            let code = Code { text: text.into(), format };
            let picture = draw(&code).unwrap_or_else(|| panic!("{format} was not drawn"));
            assert_eq!(find(&on_a_picture(&picture, 0xFF10_1020, 0xFFF0_F0E8)), Some(code), "{format}");
        }
    }

    #[test]
    fn it_does_not_go_on_for_ever() {
        let code = draw(&Code { text: "late".into(), format: "QR_CODE" }).unwrap();
        assert_eq!(find_in(gray(&code), Instant::now()), None);
        assert!(find_in(gray(&code), Instant::now() + LONGEST).is_some());
    }

    #[test]
    fn finds_turned_and_light_ones_and_none_where_there_is_none() {
        let code = Code { text: "ODD-12345".into(), format: "CODE_128" };
        let upright = on_a_picture(&draw(&code).unwrap(), 0xFF00_0000, 0xFFFF_FFFF);
        let (w, h) = (upright.width, upright.height);
        let pixels = (0..w).flat_map(|x| (0..h).map(move |y| (x, y))).map(|(x, y)| upright.pixels[(y * w + x) as usize]).collect();
        // Turned and seen from the back, which a barcode does not mind.
        assert_eq!(find(&Image { pixels, width: h, height: w }), Some(code));
        let code = Code { text: "light on dark".into(), format: "QR_CODE" };
        assert_eq!(find(&on_a_picture(&draw(&code).unwrap(), 0xFFFF_FFFF, 0xFF20_2020)), Some(code));
        assert_eq!(find(&Image { pixels: vec![0xFF80_8080; 300 * 200], width: 300, height: 200 }), None);
        assert_eq!(find(&Image { pixels: vec![], width: 0, height: 0 }), None);
    }
}
