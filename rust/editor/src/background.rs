//! Chooses a background, frame and shape for a screenshot, with what it will look like. As in `BackdropWindow.cs`.

use crate::editor::Background;
use crate::form::{Control, Event, Form, Id, Paint, Skin, ABOVE, EDGE, HEIGHT};
use crate::ink::is_dark;
use crate::line::Line;
use crate::menu::{Entry, Menu};
use crate::pane::{Dialog, Reaction, Want};
use crate::show::{checkerboard, put};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_pictures::backdrop::{self, Style, FRAMES, OWN_COLORS_AT_FIRST, PLACEMENTS, SHAPES};
use oddsnap_pictures::scale::{resized, stretched};
use oddsnap_pictures::smaller::with_longest_side;

const PREVIEW: i32 = 900;
/// A slider changes a lot of times in a row.
const REDRAW_DELAY: u64 = 25;
const SIDE: i32 = 312;

const BACKGROUND: &str = "background";
const FRAME: &str = "frame";
const OWN_COLORS: Id = ("own colors", 0);
const SHAPE: Id = ("shape", 0);
const PLACEMENT: Id = ("placement", 0);
const EVEN: Id = ("even", 0);
const SPACE: Id = ("space", 0);
const CORNERS: Id = ("corners", 0);
const SHADOW: Id = ("shadow", 0);
const ACCEPT: Id = ("accept", 0);
const CANCEL: Id = ("cancel", 0);
const REMOVE: Id = ("remove", 0);
const EVERY: Id = ("every", 0);

const SWATCH: (i32, i32) = (40, 40);
const TILE: (i32, i32) = (60, 48);

#[derive(Clone, Debug, PartialEq)]
pub enum Chosen {
    /// The user picks a file. Give it to `picture_chosen`.
    PickPicture,
    /// The system asks whether OddSnap may see the wallpaper. Give it to `wallpaper_chosen`.
    AskWallpaper,
    /// `for_every` is for `backdrop::remember`, together with what `BackgroundWindow::was_for_every` says.
    Look { look: Box<Style>, for_every: bool },
    Remove,
    Cancel,
}

pub struct Setup {
    /// The screenshot with its drawings. Only a small copy of it is kept.
    pub screenshot: Image,
    pub look: Style,
    /// What the button says that accepts it: "Apply" or "Save".
    pub action: &'static str,
    /// The picture has one already.
    pub can_remove: bool,
    /// None when there is nothing to choose, because it always is.
    pub for_every: Option<bool>,
    pub wallpaper: Option<Image>,
    /// There is one, but the system asks the user before OddSnap can see it.
    pub asks_for_wallpaper: bool,
    /// The picture at the `image_path` of the look.
    pub own_picture: Option<Image>,
}

pub struct BackgroundWindow {
    form: Form,
    look: Style,
    was_for_every: bool,
    sample: Image,
    wallpaper: Option<Image>,
    own_picture: Option<Image>,
    backgrounds: Vec<&'static str>,
    /// What is on the tiles, larger than they are.
    swatches: Vec<Option<Image>>,
    frames: Vec<Option<Image>>,
    preview: Option<Image>,
    /// When the preview is made again.
    redraw_at: Option<u64>,
    now: u64,
    stage: Rect,
}

/// The background for the real picture. None when there is not enough memory.
pub fn around(plain: &Image, look: &Style, picture: Option<&Image>) -> Option<Background> {
    let whole = backdrop::render(plain, look, picture)?;
    Some(Background { picture: whole, look: look.to_json(), placement: backdrop::place(plain, look) })
}

fn squares(look: &Look) -> [Color; 2] {
    let (even, odd) = if is_dark(look) { (38, 24) } else { (222, 240) };
    [Color::rgb(even, even, even), Color::rgb(odd, odd, odd)]
}

/// Covers a tile, also when it has another shape.
fn covering(picture: &Image, (width, height): (i32, i32)) -> Image {
    let scale = (width as f32 / picture.width as f32).max(height as f32 / picture.height as f32);
    let (w, h) = (picture.width as f32 * scale, picture.height as f32 * scale);
    stretched(picture, ((width as f32 - w) / 2.0, (height as f32 - h) / 2.0, w, h), width, height)
}

impl BackgroundWindow {
    pub fn new(skin: Skin, setup: Setup) -> Self {
        let Setup { screenshot, look, action, can_remove, for_every, wallpaper, asks_for_wallpaper, own_picture } = setup;
        let sample = with_longest_side(&screenshot, PREVIEW).unwrap_or(screenshot);
        let mut form = Form::new(skin);

        let (mut backgrounds, mut swatches) = (Vec::new(), Vec::new());
        for (name, text) in backdrop::backgrounds() {
            if name == Style::WALLPAPER && wallpaper.is_none() && !asks_for_wallpaper {
                continue;
            }
            let icon = match name {
                Style::MATCH => Some("picker"),
                Style::OWN_COLORS => Some("edit"),
                Style::OWN_IMAGE => Some("plus"),
                Style::WALLPAPER if wallpaper.is_none() => Some("fullscreen"),
                _ => None,
            };
            let picture = match name {
                Style::OWN_COLORS | Style::OWN_IMAGE | Style::TRANSPARENT => None,
                Style::WALLPAPER if wallpaper.is_none() => None,
                _ => backdrop::render_background(&sample, &Style::of(name), wallpaper.as_ref(), 96, 96),
            };
            let item = form.add((BACKGROUND, backgrounds.len()), &text, Control::Tile { picture: None, icon, is_on: look.background == name });
            (item.scrolls, item.tip) = (true, Some(item.name.clone()));
            backgrounds.push(name);
            swatches.push(picture);
        }
        let own = look.own_color_list.clone().unwrap_or_else(|| OWN_COLORS_AT_FIRST.to_owned());
        let tip = form.skin.word("One to five colors, separated by commas");
        let item = form.add(OWN_COLORS, "Your own colors", Control::Field { line: Line::limited(&own, 60), always_left: true });
        (item.scrolls, item.tip) = (true, Some(tip));

        // Plain, and small enough that a frame around it is still seen on a tile.
        let plain = Image { pixels: vec![0xFFCB_D6E8; 190 * 118], width: 190, height: 118 };
        let mut frames = Vec::new();
        for (i, (frame, text)) in FRAMES.iter().enumerate() {
            let tile = Style { frame: *frame, padding: 16.0, corners: 30.0, shadow: 30.0, ..Style::of(Style::BLUE) };
            frames.push(backdrop::render(&plain, &tile, None));
            let item = form.add((FRAME, i), text, Control::Tile { picture: None, icon: None, is_on: look.frame == *frame });
            (item.scrolls, item.tip) = (true, Some(item.name.clone()));
        }
        form.add(SHAPE, "Shape", Control::Choice { chosen: String::new() }).scrolls = true;
        form.add(PLACEMENT, "Placement", Control::Choice { chosen: String::new() }).scrolls = true;
        form.add(EVEN, "Even margins", Control::Check { is_on: look.even_margins }).scrolls = true;
        for (id, name, most, value) in [(SPACE, "Space around it", 20.0, look.padding), (CORNERS, "Round corners", 40.0, look.corners), (SHADOW, "Shadow", 100.0, look.shadow)] {
            form.add(id, name, Control::Slider { value: value.clamp(0.0, most), from: 0.0, to: most }).scrolls = true;
        }

        form.button(REMOVE, "Remove background", Paint::Plain).is_shown = can_remove;
        form.add(EVERY, "Use for every screenshot", Control::Check { is_on: for_every == Some(true) }).is_shown = for_every.is_some();
        form.button(ACCEPT, action, Paint::Accent);
        form.button(CANCEL, "Cancel", Paint::Plain);

        let mut window = Self {
            form,
            look,
            was_for_every: for_every == Some(true),
            sample,
            wallpaper,
            own_picture,
            backgrounds,
            swatches,
            frames,
            preview: None,
            redraw_at: None,
            now: 0,
            stage: Rect::EMPTY,
        };
        window.use_own_colors();
        window.name_choices();
        window.make_tiles();
        window.make_preview();
        window
    }

    /// The one that `Chosen::Look` had, to be put around the real picture.
    pub fn picture(&self) -> Option<&Image> {
        match self.look.background.as_str() {
            Style::WALLPAPER => self.wallpaper.as_ref(),
            Style::OWN_IMAGE => self.own_picture.as_ref(),
            _ => None,
        }
    }

    pub fn was_for_every(&self) -> bool {
        self.was_for_every
    }

    /// None when no file was picked.
    pub fn picture_chosen(&mut self, picture: Option<(String, Image)>) -> Reaction<Chosen> {
        if let Some((path, picture)) = picture {
            (self.look.image_path, self.own_picture) = (Some(path), Some(picture));
            self.set_background(Style::OWN_IMAGE);
        }
        Reaction::redraw(self.form.all())
    }

    /// None when the user said no.
    pub fn wallpaper_chosen(&mut self, picture: Option<Image>) -> Reaction<Chosen> {
        if let Some(picture) = picture {
            self.wallpaper = Some(picture);
            self.set_background(Style::WALLPAPER);
        }
        Reaction::redraw(self.form.all())
    }

    fn set_background(&mut self, name: &str) {
        self.look.background = name.to_owned();
        if let Some(index) = self.backgrounds.iter().position(|one| *one == name) {
            self.form.choose_tile((BACKGROUND, index));
        }
        self.use_own_colors();
        let size = self.form.all();
        self.layout((size.w, size.h));
        self.change();
    }

    /// Colors that were typed for another one are kept, but not used.
    fn use_own_colors(&mut self) {
        let is_chosen = self.look.background == Style::OWN_COLORS;
        self.form.item_mut(OWN_COLORS).is_shown = is_chosen;
        if is_chosen {
            self.look.own_color_list = Some(self.form.field_text(OWN_COLORS));
        }
    }

    fn choices(&self, id: Id) -> (Vec<&'static str>, usize) {
        if id == SHAPE {
            (SHAPES.iter().map(|(_, text)| *text).collect(), SHAPES.iter().position(|(shape, _)| *shape == self.look.shape).unwrap_or(0))
        } else {
            (PLACEMENTS.iter().map(|(_, text)| *text).collect(), PLACEMENTS.iter().position(|(place, _)| *place == self.look.placement).unwrap_or(0))
        }
    }

    fn name_choices(&mut self) {
        for id in [SHAPE, PLACEMENT] {
            let (texts, index) = self.choices(id);
            let text = self.form.skin.word(texts[index]);
            self.form.item_mut(id).control = Control::Choice { chosen: text };
        }
    }

    fn choose(&mut self, id: Id, index: usize) {
        if id == SHAPE {
            self.look.shape = SHAPES[index.min(SHAPES.len() - 1)].0;
        } else {
            self.look.placement = PLACEMENTS[index.min(PLACEMENTS.len() - 1)].0;
        }
        self.name_choices();
        self.change();
    }

    fn change(&mut self) {
        self.now = self.now.max(self.form.now());
        self.redraw_at.get_or_insert(self.now + REDRAW_DELAY);
    }

    fn make_preview(&mut self) {
        self.redraw_at = None;
        self.preview = backdrop::render(&self.sample, &self.look, self.picture());
    }

    fn make_tiles(&mut self) {
        let look = self.form.skin.look;
        let inside = |(w, h): (i32, i32)| (look.px(w) - look.px(4) * 2, look.px(h) - look.px(4) * 2);
        for (index, picture) in self.swatches.iter().enumerate() {
            let (w, h) = inside(SWATCH);
            let made = if self.backgrounds[index] == Style::TRANSPARENT {
                let mut tile = Image { pixels: vec![0; (w * h) as usize], width: w, height: h };
                checkerboard(&mut Canvas::new(&mut tile.pixels, w, h, Rect::new(0, 0, w, h)), Rect::new(0, 0, w, h), look.px(8), squares(&look));
                Some(tile)
            } else {
                picture.as_ref().map(|picture| resized(picture, w, h))
            };
            if let Control::Tile { picture, .. } = &mut self.form.item_mut((BACKGROUND, index)).control {
                *picture = made;
            }
        }
        for (index, picture) in self.frames.iter().enumerate() {
            let made = picture.as_ref().map(|picture| covering(picture, inside(TILE)));
            if let Control::Tile { picture, .. } = &mut self.form.item_mut((FRAME, index)).control {
                *picture = made;
            }
        }
    }

    /// Tiles in rows from here down. Returns where they end.
    fn place_tiles(&mut self, kind: &'static str, count: usize, size: (i32, i32), x: i32, y: i32, width: i32) -> i32 {
        let look = self.form.skin.look;
        let (w, h, gap) = (look.px(size.0), look.px(size.1), look.px(4));
        let columns = ((width + gap) / (w + gap)).max(1);
        for i in 0..count {
            let (column, row) = (i as i32 % columns, i as i32 / columns);
            self.form.place((kind, i), Rect::new(x + column * (w + gap), y + row * (h + gap), w, h));
        }
        y + (count as i32 + columns - 1) / columns * (h + gap)
    }

    /// Where the preview is. It is never shown larger than it is.
    fn shown(&self, preview: &Image) -> Rect {
        let look = &self.form.skin.look;
        let room = self.stage.grow(-look.px(24));
        let (w, h) = (preview.width as f32, preview.height as f32);
        let scale = (room.w as f32 / w).min(room.h as f32 / h).min(look.scale).max(0.0);
        let (w, h) = (((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1));
        Rect::new(self.stage.x + (self.stage.w - w) / 2, self.stage.y + (self.stage.h - h) / 2, w, h)
    }
}

impl Dialog for BackgroundWindow {
    type Ask = Chosen;

    fn form(&self) -> &Form {
        &self.form
    }

    fn form_mut(&mut self) -> &mut Form {
        &mut self.form
    }

    fn title(&self) -> &'static str {
        "Background"
    }

    fn smallest(&self) -> Option<(i32, i32)> {
        let form = &self.form;
        let part = |id| if form.item(id).is_shown { form.needed(id) + form.skin.px(16) } else { 0 };
        let footer = form.skin.px(EDGE) * 2 + part(REMOVE) + part(EVERY) + form.answers_width(&[ACCEPT, CANCEL]);
        Some((form.skin.px(760).max(footer), form.skin.px(560)))
    }

    fn opening_size(&self) -> (i32, i32) {
        let smallest = Dialog::smallest(self).map_or(0, |size| size.0);
        (self.form.skin.px(980).max(smallest), self.form.skin.px(740))
    }

    fn layout(&mut self, size: (i32, i32)) {
        self.form.start_layout(size);
        let look = self.form.skin.look;
        let (edge, high) = (look.px(EDGE), look.px(HEIGHT));
        let below = size.1 - self.form.footer();
        let side = Rect::new(size.0 - look.px(SIDE), 0, look.px(SIDE), below);
        self.stage = self.form.mirrored(Rect::new(0, 0, side.x, below));

        let (x, width) = (side.x + edge, side.w - edge * 2);
        let mut y = self.form.heading("Background", x, look.px(ABOVE), width, true);
        y = self.place_tiles(BACKGROUND, self.backgrounds.len(), SWATCH, x, y, width);
        if self.form.item(OWN_COLORS).is_shown {
            self.form.place(OWN_COLORS, Rect::new(x, y + look.px(4), width, high));
            y += look.px(4) + high;
        }
        y = self.form.heading("Frame", x, y, width, false);
        y = self.place_tiles(FRAME, FRAMES.len(), TILE, x, y, width);
        for (id, name) in [(SHAPE, "Shape"), (PLACEMENT, "Placement")] {
            y = self.form.heading(name, x, y, width, false);
            self.form.place(id, Rect::new(x, y, width, high));
            y += high;
        }
        y += look.px(12);
        let even = self.form.needed(EVEN).min(width);
        self.form.place(EVEN, Rect::new(x, y, even, high));
        y += high;
        for (id, name) in [(SPACE, "Space around it"), (CORNERS, "Round corners"), (SHADOW, "Shadow")] {
            y = self.form.heading(name, x, y, width, false);
            self.form.place(id, Rect::new(x, y, width, high));
            y += high;
        }
        self.form.set_scroller(side, y + look.px(ABOVE));

        self.form.place_answers(&[ACCEPT, CANCEL]);
        let (mut x, y) = (edge, below + look.px(ABOVE));
        for id in [REMOVE, EVERY] {
            if self.form.item(id).is_shown {
                let wide = self.form.needed(id);
                self.form.place(id, Rect::new(x, y, wide, high));
                x += wide + look.px(16);
            }
        }
    }

    fn look_changed(&mut self) {
        self.make_tiles();
    }

    fn paint(&mut self, to: &mut [u32], clip: Rect) {
        let (all, back, look) = (self.form.all(), self.form.skin.back(), self.form.skin.look);
        let mut canvas = Canvas::new(to, all.w, all.h, clip);
        canvas.fill(clip, back);
        checkerboard(&mut canvas, self.stage, look.px(8), squares(&look));
        if let Some(preview) = &self.preview {
            put(&mut canvas, preview, false, self.shown(preview), clip.intersect(self.stage), 1.0);
        }
    }

    fn happened(&mut self, event: Event) -> Reaction<Chosen> {
        match event {
            Event::Clicked((BACKGROUND, index)) => {
                let name = self.backgrounds[index];
                if name == Style::OWN_IMAGE {
                    return Reaction::own(Chosen::PickPicture);
                }
                if name == Style::WALLPAPER && self.wallpaper.is_none() {
                    return Reaction::own(Chosen::AskWallpaper);
                }
                self.set_background(name);
            }
            Event::Clicked((FRAME, index)) => {
                self.form.choose_tile((FRAME, index));
                self.look.frame = FRAMES[index].0;
                self.change();
            }
            Event::Changed(id) => {
                match id {
                    SPACE => self.look.padding = self.form.value(SPACE),
                    CORNERS => self.look.corners = self.form.value(CORNERS),
                    SHADOW => self.look.shadow = self.form.value(SHADOW),
                    EVEN => self.look.even_margins = self.form.is_on(EVEN),
                    EVERY => return Reaction::default(),
                    _ => self.use_own_colors(),
                }
                self.change();
                // What was changed looks different, and the preview follows.
                return Reaction::default();
            }
            Event::Stepped(id, by) => {
                let (texts, index) = self.choices(id);
                self.choose(id, (index as i32 + by).clamp(0, texts.len() as i32 - 1) as usize);
            }
            Event::Opened(id, at) => {
                let (texts, chosen) = self.choices(id);
                let entry = |(i, text): (usize, &&'static str)| Entry { is_chosen: i == chosen, ..Entry::new(text, self.form.skin.word(text), "") };
                let menu = Menu { at: Point { x: at.x, y: at.y }, is_above: false, entries: texts.iter().enumerate().map(entry).collect() };
                return Reaction { want: Some(Want::Menu(menu)), ..Reaction::default() };
            }
            Event::Clicked(ACCEPT) | Event::Accepted => {
                return Reaction::own(Chosen::Look { look: Box::new(self.look.clone()), for_every: self.form.is_on(EVERY) });
            }
            Event::Clicked(REMOVE) => return Reaction::own(Chosen::Remove),
            Event::Clicked(CANCEL) | Event::Cancelled => return Reaction::own(Chosen::Cancel),
            _ => return Reaction::default(),
        }
        Reaction::redraw(self.form.all())
    }

    fn own_menu_chosen(&mut self, id: &str) -> Reaction<Chosen> {
        for choice in [SHAPE, PLACEMENT] {
            if let Some(index) = self.choices(choice).0.iter().position(|text| *text == id) {
                self.choose(choice, index);
            }
        }
        Reaction::redraw(self.form.all())
    }

    fn own_next_tick(&self) -> Option<u64> {
        self.redraw_at.map(|at| at.saturating_sub(self.now).max(1))
    }

    fn own_tick(&mut self, now: u64) -> Rect {
        self.now = now;
        if self.redraw_at.is_none_or(|at| now < at) {
            return Rect::EMPTY;
        }
        self.make_preview();
        self.stage
    }

    fn closed(&mut self) -> Reaction<Chosen> {
        Reaction::own(Chosen::Cancel)
    }
}
