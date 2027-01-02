//! Text comes from the system, so it looks as it does in other apps and has every script. The shared code only says
//! what it wants and draws the masks it gets.

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// None is the font that the system uses for its own windows.
    pub family: Option<String>,
    /// Height of the font in pixels.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    pub fn plain(size: f32) -> Self {
        Self { family: None, size, bold: false, italic: false }
    }

    pub fn bold(size: f32) -> Self {
        Self { bold: true, ..Self::plain(size) }
    }
}

/// How much of each pixel text covers, from 0 to 255. Rows from the top, `width` long.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mask {
    pub cover: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

pub trait Fonts {
    /// Width and height in pixels. `\n` starts a new line. Empty text is as high as a line.
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32);

    /// As large as `measure` says.
    fn draw(&mut self, text: &str, style: &Style) -> Mask;

    /// Where the caret is before each character and after the last one, in pixels from the left of its line.
    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32>;

    /// Where each character starts and ends. In a text with both directions of writing the next one can be elsewhere.
    fn edges(&mut self, line: &str, style: &Style) -> Vec<(i32, i32)> {
        self.carets(line, style).windows(2).map(|two| (two[0], two[1])).collect()
    }

    /// One emoji in its own colors, as pixels with see-through parts not multiplied. None if the system has no picture.
    fn emoji(&mut self, emoji: &str, size: i32) -> Option<crate::image::Image>;

    /// The names of all fonts, sorted.
    fn families(&mut self) -> Vec<String>;
}

/// For tests: every character is a box of half the height.
#[derive(Default)]
pub struct Boxes;

impl Fonts for Boxes {
    fn measure(&mut self, text: &str, style: &Style) -> (i32, i32) {
        let size = style.size.round() as i32;
        let longest = text.split('\n').map(|line| line.chars().count()).max().unwrap_or(0) as i32;
        (longest * (size / 2), text.split('\n').count() as i32 * size)
    }

    fn draw(&mut self, text: &str, style: &Style) -> Mask {
        let (width, height) = self.measure(text, style);
        Mask { cover: vec![255; (width * height) as usize], width, height }
    }

    fn carets(&mut self, line: &str, style: &Style) -> Vec<i32> {
        (0..=line.chars().count() as i32).map(|i| i * (style.size.round() as i32 / 2)).collect()
    }

    fn emoji(&mut self, _: &str, size: i32) -> Option<crate::image::Image> {
        Some(crate::image::Image { pixels: vec![0xFFFF_C83D; (size * size) as usize], width: size, height: size })
    }

    fn families(&mut self) -> Vec<String> {
        vec!["Boxes".into()]
    }
}
