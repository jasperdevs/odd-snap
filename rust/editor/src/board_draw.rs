//! How everything that floats over the picture looks.

use crate::board::{Board, Hovered, Part, Popup};
use crate::colors::Layout as Colors;
use crate::ink::{canvas_back, faded, Ink};
use crate::lists::{EmojiList, FontList, Layout};
use crate::text_bar::StylePopup;
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::labels;
use oddsnap_core::region::{Region, Rows};
use oddsnap_drawing::Surface;

impl Board {
    /// Draws what floats over the picture onto the window. The picture is already there: `picture`, shown as `sight` says.
    pub(crate) fn draw(&mut self, to: &mut [u32], width: i32, height: i32, rows: &Rows) {
        let clip = rows.bounds();
        let pieces = std::mem::take(&mut self.pieces);
        let over = pieces.iter().filter(|piece| piece.part == Part::Over).fold(Rect::EMPTY, |all, piece| all.union(piece.area)).intersect(clip);
        let mut is_over_drawn = over.is_empty();
        for piece in &pieces {
            if !rows.meets(piece.area) {
                continue;
            }
            if piece.part == Part::Over {
                if !std::mem::replace(&mut is_over_drawn, true) {
                    self.draw_over(to, width, over, rows);
                }
                continue;
            }
            self.draw_piece(&mut Canvas::with_rows(to, width, height, rows), piece.part, piece.area);
        }
        self.pieces = pieces;
    }

    fn draw_over(&self, to: &mut [u32], width: i32, area: Rect, rows: &Rows) {
        let mut part = Image { pixels: vec![0; area.w as usize * area.h as usize], width: area.w, height: area.h };
        let mut region = Region::default();
        rows.parts().map(|part| part.intersect(area)).for_each(|part| region.add(part));
        let rows = region.rows();
        let each = |to: &mut [u32], part: &mut Image, copy: &mut dyn FnMut(&mut [u32], &mut [u32])| {
            for here in rows.parts() {
                for y in here.y..here.bottom() {
                    let (start, own) = ((y * width + here.x) as usize, ((y - area.y) * area.w + here.x - area.x) as usize);
                    copy(&mut to[start..start + here.w as usize], &mut part.pixels[own..own + here.w as usize]);
                }
            }
        };
        each(to, &mut part, &mut |window, own| own.copy_from_slice(window));
        self.with_fonts(|fonts| self.drawings.paint_over(&mut Surface::within(&mut part, (area.x, area.y), &rows), self.sight, &self.view, fonts));
        each(to, &mut part, &mut |window, own| window.copy_from_slice(own));
    }

    fn draw_piece(&mut self, to: &mut Canvas, part: Part, area: Rect) {
        let look = self.look;
        let caret = self.typed().zip(self.typing_line().cloned()).map(|(typed, line)| self.caret(&typed, &line));
        let (text_bar, lines, open, tip) = (self.text_bar(), self.lines(), self.open_button(), self.shown_tip());
        let (at, real, shows_lines) = (self.lens_at(), self.real(), self.shows_lines());
        let around = at.map(|at| self.real_point(at));
        let fonts = self.options.fonts.clone();
        let mut fonts = fonts.borrow_mut();
        let mut ink = Ink { to, look: &look, fonts: &mut *fonts, icons: &mut self.icons };
        let words = self.options.words.clone();
        match part {
            Part::Over => {}
            Part::Caret => caret.unwrap_or_default().into_iter().for_each(|(area, alpha)| ink.to.fill(area, faded(look.text, alpha))),
            Part::TextBar => {
                if let (Some(bar), Some(text)) = (text_bar, self.drawings.typing()) {
                    let hovered = if let Hovered::Text(button) = self.hovered { Some(button) } else { None };
                    bar.draw(&mut ink, text, hovered, open);
                }
            }
            Part::Tip => {
                if let Some(text) = tip {
                    labels::draw_tip(ink.to, &look, ink.fonts, &text, area);
                }
            }
            Part::Lens => {
                if let Some(around) = around {
                    let whole = Rect::new(0, 0, real.width, real.height);
                    let beside = self.options.in_editor.then(|| u32::from_le_bytes([canvas_back(&look), canvas_back(&look), canvas_back(&look), 255]));
                    let pixel = |p: Point| if whole.contains(p) { Some(real.pixels[(p.y * real.width + p.x) as usize]) } else { beside };
                    labels::draw_lens(ink.to, &look, ink.fonts, area, around, false, pixel);
                }
            }
            Part::Popup => match &self.popup {
                Popup::None => {}
                Popup::Colors(shade) => {
                    let hovered = if let Hovered::Color(part) = self.hovered { Some(part) } else { None };
                    let (color, saved) = (self.drawings.color(), &self.options.choices.colors);
                    Colors::new(&look, area).draw(&mut ink, *shade, color, saved, shows_lines.then_some(lines), hovered);
                }
                Popup::Style => {
                    if let Some(text) = self.drawings.typing() {
                        StylePopup::new(&look, area).draw(&mut ink, text, &*words);
                    }
                }
                Popup::Fonts { search, first, found } => {
                    let hovered = if let Hovered::Item(index) = self.hovered { Some(index) } else { None };
                    let chosen = self.drawings.typing().map_or("", |text| &text.family);
                    let choices = &self.options.choices;
                    let list = FontList { found, first: *first, hovered, chosen, is_favorite: &|name| choices.is_favorite(name) };
                    Layout::new(&look, area, false).draw_fonts(&mut ink, &list, search, &words("Search fonts..."));
                }
                Popup::Emojis { search, first, found } => {
                    let hovered = if let Hovered::Item(index) = self.hovered { Some(index) } else { None };
                    Layout::new(&look, area, true).draw_emojis(&mut ink, &EmojiList { found, first: *first, hovered }, search, &words("Search emoji..."), &mut self.emojis);
                }
            },
        }
    }
}
