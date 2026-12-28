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
    use oddsnap_editor::background::{BackgroundWindow, Setup};
    use oddsnap_editor::form::Skin;
    use oddsnap_editor::pane::Pane;
    use oddsnap_editor::pin::Pin;
    use oddsnap_editor::questions::{Question, SizeQuestion, SmallerQuestion};
    use oddsnap_editor::recording::{Film, RecordingEditor, RecordingSetup};
    use oddsnap_editor::sticker::StickerWindow;
    use oddsnap_editor::{keys, toolset, Button, Choices, Editor, Mouse, MouseButton, Options, What};
    use oddsnap_pictures::backdrop::Style;
    use oddsnap_recording::captions::Caption;
    use oddsnap_recording::export::RecordingInfo;
    use oddsnap_recording::player::Frame;
    use oddsnap_recording::Size;
    use serde_json::json;
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::Duration;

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

    fn skin(dark: bool, scale: f32, right_to_left: bool) -> Skin {
        let look = Look::new(dark, if dark { Color::rgb(76, 194, 255) } else { Color::rgb(0, 103, 192) }, scale);
        let fonts = Rc::new(RefCell::new(super::text::WindowsFonts::default()));
        Skin { look, has_contrast: false, fonts, words: Rc::new(str::to_owned), right_to_left }
    }

    /// A window as it opens, after some input.
    fn window<P: Pane>(folder: &Path, name: &str, mut pane: P, input: impl FnOnce(&mut P)) {
        let (width, height) = pane.opening_size();
        pane.resize(width, height);
        input(&mut pane);
        let mut pixels = vec![0; (width * height) as usize];
        pane.draw(&mut pixels, Rect::new(0, 0, width, height));
        save(folder, name, &pixels, width, height);
    }

    fn save(folder: &Path, name: &str, pixels: &[u32], width: i32, height: i32) {
        let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]).collect();
        let file = std::fs::File::create(folder.join(format!("{name}.png"))).expect("a file");
        let mut png = png::Encoder::new(file, width as u32, height as u32);
        png.set_color(png::ColorType::Rgb);
        png.write_header().and_then(|mut to| to.write_image_data(&bytes)).expect("a picture");
    }

    fn at(what: What, x: i32, y: i32, now: u64) -> Mouse {
        Mouse { what, at: Point { x, y }, held: NONE, pen: false, now }
    }

    fn sticker(with_source: bool) -> oddsnap_stickers::Document {
        let picture = picture(500, 360);
        let is_in = |i: usize| ((i % 500) as f32 - 230.0).hypot((i / 500) as f32 - 180.0) < 130.0;
        let cut = Image { pixels: picture.pixels.iter().enumerate().map(|(i, pixel)| if is_in(i) { *pixel } else { 0 }).collect(), ..picture };
        if with_source { oddsnap_stickers::Document::new(&picture, &cut, true, true).expect("the same shape") } else { oddsnap_stickers::Document::from_sticker(cut) }
    }

    /// Nothing moves in it.
    struct Still;

    impl Film for Still {
        fn play(&mut self, _: Duration, _: f64, _: Size) {}
        fn read_until(&self) -> Duration {
            Duration::MAX
        }
        fn ended_at(&self) -> Option<Duration> {
            None
        }
        fn take(&mut self, _: Duration) -> Option<Frame> {
            None
        }
        fn give_back(&mut self, _: Frame) {}
        fn stop(&mut self) {}
        fn follow_sound(&mut self, _: Duration, _: bool) {}
        fn stop_sound(&mut self) {}
        fn look(&mut self, _: u64, _: Duration) {}
        fn sharpen(&mut self, _: u64, _: Duration, _: Size) {}
        fn stop_sharpening(&mut self) {}
    }

    fn recordings(folder: &Path, theme: &str, skin: &dyn Fn() -> Skin) {
        let duration = Duration::from_secs(75);
        let pane = || {
            let info = RecordingInfo { duration, size: Size::new(1280, 720), fps: 30.0, has_sound: true };
            let setup = RecordingSetup { info, bytes: 8_400_000, is_new: true, max_bytes: Some(5_000_000), model_megabytes: 57, decimal: '.', screen_width: 1920, film: Box::new(Still) };
            let mut pane = RecordingEditor::new(skin(), setup);
            pane.small(1_000_000, picture(960, 540));
            (0..600).filter(|i| oddsnap_editor::recording::strip_wants(*i, 600)).for_each(|i| drop(pane.strip_picture(i, picture(160, 90 + (i % 7) as i32))));
            pane
        };
        const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
        let go = |pane: &mut RecordingEditor, seconds: u32| (0..seconds).for_each(|_| drop(pane.key(keys::RIGHT, SHIFT, 5000)));
        let cut = |pane: &mut RecordingEditor| {
            go(pane, 6);
            pane.key(u32::from('I'), NONE, 5000);
            go(pane, 12);
            pane.key(keys::S, NONE, 5000);
            go(pane, 14);
            pane.key(keys::S, NONE, 5000);
            pane.menu_chosen("speed 3");
            go(pane, 20);
            pane.key(keys::S, NONE, 5000);
            pane.key(keys::LEFT, SHIFT, 5000);
            pane.key(keys::DELETE, NONE, 5000);
        };
        let text = if theme == "rtl" { "שלום, זה סרטון על התוכנה החדשה שלנו ומה שהיא יודעת לעשות" } else { "This is a caption that is long enough for two lines in its box." };
        let captions = || (0..12).map(|i| Caption { from: Duration::from_secs(i * 6), to: Duration::from_secs(i * 6 + 5), text: if i % 3 == 1 { text.into() } else { "Hello there.".into() } }).collect::<Vec<_>>();
        window(folder, &format!("recording {theme} new"), pane(), |_| ());
        window(folder, &format!("recording {theme} cut"), pane(), cut);
        // The rest has captions beside it, so the window is wider.
        let open = |name: &str, act: &dyn Fn(&mut RecordingEditor)| {
            let mut pane = pane();
            cut(&mut pane);
            pane.mouse(at(What::Move, 1, 1, 6000));
            (0..5).for_each(|_| drop(pane.key(keys::TAB, NONE, 6000)));
            pane.key(keys::SPACE, NONE, 6000);
            window(folder, &format!("recording {theme} {name}"), pane, act);
        };
        open("captions question", &|pane| drop(pane.start_captions(false)));
        open("captions listening", &|pane| {
            pane.start_captions(true);
            pane.captions_progress(false, 0.4);
        });
        open("captions failed", &|pane| drop(pane.captions_failed("The disk is full, so the model could not be saved.")));
        open("captions", &|pane| {
            pane.captions_written(captions());
            pane.key(keys::TAB, NONE, 7000);
            if pane.caret_area().is_none() {
                pane.key(keys::TAB, NONE, 7000);
            }
            pane.key(keys::ENTER, NONE, 7000);
            pane.key(keys::RIGHT, Modifiers { ctrl: true, ..SHIFT }, 7000);
        });
        open("saving", &|pane| {
            pane.captions_written(captions());
            pane.key(keys::S, Modifiers { ctrl: true, ..NONE }, 7000);
            pane.progress(0.42);
        });
        open("failed", &|pane| {
            pane.key(keys::S, Modifiers { ctrl: true, ..NONE }, 7000);
            pane.failed(&oddsnap_recording::Error::TooLong);
        });
    }

    fn windows(folder: &Path) {
        for (theme, dark, scale, right_to_left) in [("dark", true, 1.0, false), ("light", false, 1.0, false), ("rtl", true, 1.5, true)] {
            let skin = || skin(dark, scale, right_to_left);
            let name = |name: &str| format!("window {theme} {name}");
            recordings(folder, theme, &skin);
            window(folder, &name("discard"), Question::discard(skin()), |_| ());
            window(folder, &name("resize"), SizeQuestion::new(skin(), (1920, 1080)), |_| ());
            window(folder, &name("smaller"), SmallerQuestion::new(skin(), 63_400_000, false, '.'), |pane| {
                let (x, y) = ((100.0 * scale) as i32, (70.0 * scale) as i32);
                pane.mouse(at(What::Move, x, y, 1000));
            });
            window(folder, &name("smaller saving"), SmallerQuestion::new(skin(), 63_400_000, true, ','), |pane| {
                pane.key(keys::ENTER, NONE, 5);
                pane.progress(0.42);
            });
            let setup = |look: Style| Setup { screenshot: picture(900, 560), look, action: "Apply", can_remove: true, for_every: Some(false), wallpaper: None, own_picture: None };
            window(folder, &name("background"), BackgroundWindow::new(skin(), setup(Style::default())), |_| ());
            let own = Style { own_color_list: Some("#FF8A5C, #7A5CFF".into()), ..Style::of(Style::OWN_COLORS) };
            window(folder, &name("background colors"), BackgroundWindow::new(skin(), setup(own)), |pane| {
                let (x, y) = (pane.opening_size().0 / 2, (300.0 * scale) as i32);
                let x = if right_to_left { x / 4 } else { x + x / 2 };
                pane.mouse(at(What::Move, x, y, 1000));
                (0..5).for_each(|_| drop(pane.mouse(at(What::Wheel(false), x, y, 1000))));
                pane.key(keys::TAB, NONE, 1000);
            });
            window(folder, &name("background none"), BackgroundWindow::new(skin(), setup(Style::of(Style::TRANSPARENT))), |pane| {
                let x = if right_to_left { 60 } else { 700 };
                pane.mouse(at(What::Move, x, (90.0 * scale) as i32, 1000));
                pane.tick(2000);
            });
            window(folder, &name("sticker"), StickerWindow::new(skin(), sticker(true)), |pane| {
                pane.mouse(at(What::Move, 600, 300, 1000));
                pane.mouse(at(What::Press(MouseButton::Left, 1), 600, 300, 1000));
                pane.mouse(at(What::Move, 700, 420, 1000));
                pane.mouse(at(What::Release(MouseButton::Left), 700, 420, 1000));
            });
            window(folder, &name("sticker alone"), StickerWindow::new(skin(), sticker(false)), |pane| {
                pane.mouse(at(What::Move, 420, 300, 1000));
                pane.mouse(at(What::Press(MouseButton::Left, 1), 420, 300, 1000));
                pane.mouse(at(What::Move, 520, 300, 1000));
            });
        }
        let look = skin(true, 1.0, false).look;
        let mut pin = Pin::new(picture(500, 300), look, Rect::new(0, 0, 800, 500), Rect::new(0, 0, 800, 500));
        pin.moved(Point { x: 400, y: 250 });
        let place = pin.place();
        let mut pixels = vec![0; (place.w * place.h) as usize];
        pin.draw(&mut pixels);
        save(folder, "window pin", &pixels, place.w, place.h);
    }

    pub fn all(folder: &Path) {
        windows(folder);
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
