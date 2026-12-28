//! Draws what the editor and the board look like into files, with the real letters of Windows. It opens no window.
//! `cargo run -p oddsnap-editor --example pictures -- <folder>`

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
#[path = "../../windows/src/text.rs"]
#[allow(dead_code)]
mod text;

/// The part of the Windows app that its letters need.
#[cfg(windows)]
mod screen {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::*;

    pub struct Picture {
        pub dc: HDC,
        bitmap: HBITMAP,
        before: HGDIOBJ,
        data: *const u32,
        size: usize,
    }

    impl Picture {
        pub fn new(width: i32, height: i32) -> Option<Self> {
            if width <= 0 || height <= 0 {
                return None;
            }
            // SAFETY: all of it is freed in drop.
            unsafe {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (width, -height);
                (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
                let (dc, mut data) = (CreateCompatibleDC(null_mut()), null_mut());
                let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
                assert!(!dc.is_null() && !bitmap.is_null());
                Some(Self { dc, bitmap, before: SelectObject(dc, bitmap), data: data as *const u32, size: width as usize * height as usize })
            }
        }

        pub fn pixels(&self) -> &[u32] {
            // SAFETY: Windows made this many pixels.
            unsafe {
                GdiFlush();
                std::slice::from_raw_parts(self.data, self.size)
            }
        }
    }

    impl Drop for Picture {
        fn drop(&mut self) {
            // SAFETY: made in new.
            unsafe {
                SelectObject(self.dc, self.before);
                DeleteObject(self.bitmap);
                DeleteDC(self.dc);
            }
        }
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
fn main() {
    let folder = std::env::args().nth(1).expect("a folder for the pictures");
    pictures::all(std::path::Path::new(&folder));
}

#[cfg(windows)]
mod pictures {
    use oddsnap_core::geometry::{Point, Rect};
    use oddsnap_core::image::Image;
    use oddsnap_core::look::{Color, Look};
    use oddsnap_core::tools::ALL;
    use oddsnap_drawing::{Document, Modifiers};
    use oddsnap_editor::editor::{opening_size, Settings};
    use oddsnap_editor::{keys, toolset, Button, Choices, Editor, Mouse, MouseButton, Options, What};
    use serde_json::json;
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };

    struct Try {
        editor: Editor,
        size: (i32, i32),
        window: Vec<u32>,
        now: u64,
        folder: std::path::PathBuf,
    }

    fn picture(width: i32, height: i32) -> Image {
        let pixel = |x: i32, y: i32| {
            let (r, g, b) = (90 + x * 110 / width, 130 + y * 90 / height, 200 - x * 60 / width);
            let is_line = y % 40 > 26 && x % 260 < 180 && x > 30;
            if is_line { 0xFF33_3A44 } else { 0xFF00_0000 | (r << 16 | g << 8 | b) as u32 }
        };
        Image { pixels: (0..height).flat_map(|y| (0..width).map(move |x| pixel(x, y))).collect(), width, height }
    }

    impl Try {
        fn new(folder: &Path, dark: bool, scale: f32, picture: Image) -> Self {
            let look = Look::new(dark, if dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 103, 192) }, scale);
            let fonts: oddsnap_editor::board::SharedFonts = Rc::new(RefCell::new(super::text::WindowsFonts::default()));
            let words: oddsnap_editor::board::Words = Rc::new(str::to_owned);
            let families = fonts.borrow_mut().families();
            let choices = Choices::read(&json!({ "Annotation": { "FavoriteFonts": ["Georgia"], "SavedColors": [-65536, -16776961, -16711936] } }), &families);
            let options = Options { tools: ALL.to_vec(), shortcuts: toolset::shortcuts(&json!({})), choices, in_editor: true, ui_scale: 1.0, fonts: fonts.clone(), words: words.clone() };
            let size = opening_size((picture.width, picture.height), (1500, 950), 30, &look, &fonts, &words);
            let settings = Settings { options, look, has_contrast: false, can_save_as_new: true, can_restore: true };
            let editor = Editor::new(Document::new(picture, Vec::new()), size, settings, 5);
            Self { editor, size, window: vec![0; size.0 as usize * size.1 as usize], now: 1000, folder: folder.to_owned() }
        }

        fn mouse(&mut self, what: What, x: i32, y: i32) {
            self.now += 500;
            let mouse = Mouse { what, at: Point { x, y }, held: NONE, pen: false, now: self.now };
            self.editor.mouse(mouse);
        }

        fn click(&mut self, x: i32, y: i32) {
            self.drag((x, y), (x, y));
        }

        fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
            self.mouse(What::Move, from.0, from.1);
            self.mouse(What::Press(MouseButton::Left, 1), from.0, from.1);
            if from != to {
                self.mouse(What::Move, (from.0 + to.0) / 2, (from.1 + to.1) / 2 + 20);
                self.mouse(What::Move, to.0, to.1);
            }
            self.mouse(What::Release(MouseButton::Left), to.0, to.1);
        }

        fn key(&mut self, code: u32) {
            self.now += 500;
            self.editor.key(code, NONE, self.now);
        }

        fn letter(&mut self, letter: char) {
            self.key(u32::from(letter));
        }

        /// The middle of a button with this name.
        fn button(&self, name: &str) -> (i32, i32) {
            let place = self.editor.readable().into_iter().find(|(label, ..)| label == name).expect(name).1;
            (place.x + place.w / 2, place.y + place.h / 2)
        }

        fn click_button(&mut self, name: &str) {
            let (x, y) = self.button(name);
            self.click(x, y);
        }

        fn show(&mut self, name: &str) {
            self.now += 200;
            self.editor.tick(self.now);
            self.editor.draw(&mut self.window, Rect::new(0, 0, self.size.0, self.size.1));
            let bytes: Vec<u8> = self.window.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]).collect();
            let file = std::fs::File::create(self.folder.join(format!("{name}.png"))).expect("a file");
            let mut png = png::Encoder::new(file, self.size.0 as u32, self.size.1 as u32);
            png.set_color(png::ColorType::Rgb);
            png.write_header().and_then(|mut to| to.write_image_data(&bytes)).expect("a picture");
        }
    }

    pub fn all(folder: &Path) {
        for (dark, theme) in [(true, "dark"), (false, "light")] {
            let mut on = Try::new(folder, dark, 1.0, picture(900, 560));
            on.drag((300, 300), (500, 220));
            on.letter('R');
            on.drag((600, 200), (800, 320));
            on.letter('N');
            on.click(320, 420);
            on.click(380, 420);
            on.letter('U');
            on.drag((250, 500), (480, 500));
            on.letter('H');
            on.drag((600, 420), (760, 470));
            on.letter('J');
            on.drag((820, 420), (900, 520));
            let (x, y) = on.button("Curved arrow");
            on.mouse(What::Move, x, y);
            on.show(&format!("{theme} 1 drawings and tip"));
            on.click_button("Color");
            on.show(&format!("{theme} 2 colors"));
            on.key(keys::ESCAPE);
            on.letter('T');
            on.click(420, 330);
            on.editor.text("Some words שלום");
            on.show(&format!("{theme} 3 typing"));
            on.click_button("Outline and background options");
            on.show(&format!("{theme} 4 outline and background"));
            // The first click only closes what is open.
            on.click_button("Font");
            on.click_button("Font");
            on.editor.text("seg ui");
            on.mouse(What::Move, 700, 480);
            on.show(&format!("{theme} 5 fonts"));
            on.key(keys::ESCAPE);
            on.letter('M');
            on.mouse(What::Move, 520, 200);
            on.show(&format!("{theme} 6 emojis"));
            on.key(keys::ESCAPE);
            on.letter('C');
            on.mouse(What::Move, 300, 200);
            on.mouse(What::Press(MouseButton::Left, 1), 300, 200);
            on.mouse(What::Move, 700, 450);
            on.show(&format!("{theme} 7 crop"));
            on.mouse(What::Release(MouseButton::Left), 700, 450);
            on.show(&format!("{theme} 8 cropped"));
            on.editor.press_button(Button::Turn);
            on.editor.menu_chosen("turn-right");
            on.key(keys::TAB);
            on.show(&format!("{theme} 9 turned"));
        }
        let mut on = Try::new(folder, true, 1.5, picture(3000, 1400));
        on.drag((300, 300), (700, 420));
        on.editor.zoom(true, Some(Point { x: 700, y: 420 }));
        on.editor.zoom(true, Some(Point { x: 700, y: 420 }));
        on.editor.set_crop_stays(true);
        on.letter('C');
        on.drag((400, 300), (900, 600));
        on.show("larger 1 crop with handles");
        on.letter('T');
        on.click(500, 500);
        on.editor.text("Zoomed in");
        on.show("larger 2 typing");
        let mut on = Try::new(folder, true, 1.0, picture(700, 400));
        on.letter('T');
        on.click(300, 250);
        on.editor.text("שלום לך");
        on.editor.key(keys::LEFT, Modifiers { shift: true, ctrl: true, alt: false }, 6000);
        on.now = 6600;
        on.show("right to left");
        let mut on = Try::new(folder, false, 1.0, picture(300, 200));
        for _ in 0..14 {
            on.editor.zoom(true, None);
        }
        on.letter('V');
        on.show("small 1 zoomed in");
    }
}
