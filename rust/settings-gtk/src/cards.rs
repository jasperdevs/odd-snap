//! Makes the cards of the History page. `history.rs` listens to them.

use crate::glyphs;
use crate::look::{describe, glyph, heading, label, texture, tip, Scale};
use crate::sizes::filling;
use gtk4::prelude::*;
use oddsnap_core::image::Image;
use oddsnap_gallery::{ago, code_name, code_shape, color_of, color_text, link_in, long_text, Code, Dates, Info};
use oddsnap_history::{Entry, Kind, Note};
use oddsnap_languages::Texts;
use oddsnap_pages::Picture;

/// A card with the parts that change.
pub struct Card {
    pub whole: gtk4::Overlay,
    /// What is pressed, dragged and has the keyboard. A heading has none. Not a box: Tab goes past a box to what is in it.
    pub card: Option<gtk4::Overlay>,
    /// The round sign of a card that can be selected.
    mark: Option<gtk4::Box>,
    /// The buttons over the card. A screen reader would not find them inside of it.
    beside: Option<gtk4::Box>,
    pub more: Option<gtk4::Button>,
    pub open: Option<gtk4::Button>,
    pub copy: Option<gtk4::Button>,
    picture: Option<gtk4::Picture>,
    waits: Option<gtk4::Widget>,
    /// The size of a picture that fills its place.
    fills: Option<(f64, f64)>,
}

/// The parts of a card that can have the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Card,
    More,
    Open,
    Copy,
}

impl Card {
    pub fn part(&self, part: Part) -> Option<&gtk4::Widget> {
        match part {
            Part::Card => self.card.as_ref().map(|card| card.upcast_ref()),
            Part::More => self.more.as_ref().map(|button| button.upcast_ref()),
            Part::Open => self.open.as_ref().map(|button| button.upcast_ref()),
            Part::Copy => self.copy.as_ref().map(|button| button.upcast_ref()),
        }
    }

    /// Which part has the keyboard.
    pub fn focused(&self) -> Option<Part> {
        [Part::Card, Part::More, Part::Open, Part::Copy].into_iter().find(|part| self.part(*part).is_some_and(|one| one.has_focus()))
    }

    pub fn show_picture(&self, image: &Image) {
        let Some(picture) = &self.picture else { return };
        let shown = match self.fills {
            Some((width, height)) if image.width > 0 && image.height > 0 => texture(&filling(image, width, height)),
            _ => texture(image),
        };
        picture.set_paintable(Some(&shown));
        if let Some(waits) = &self.waits {
            waits.set_visible(false);
        }
    }

    pub fn mark(&self, is_selecting: bool, is_selected: bool) {
        if let (Some(mark), Some(card)) = (&self.mark, &self.card) {
            mark.set_visible(is_selecting);
            for (widget, class) in [(mark.upcast_ref::<gtk4::Widget>(), "oddsnap-on"), (card.upcast_ref(), "oddsnap-chosen")] {
                if is_selected {
                    widget.add_css_class(class);
                } else {
                    widget.remove_css_class(class);
                }
            }
            card.update_state(&[gtk4::accessible::State::Selected(is_selecting.then_some(is_selected))]);
        }
        if let Some(beside) = &self.beside {
            beside.set_visible(!is_selecting);
        }
    }
}

/// How a card is said: what appears when the pointer is on it, its name and what it does.
struct Said {
    tip: String,
    name: String,
    help: String,
}

struct Maker<'a> {
    texts: &'a Texts,
    scale: Scale,
}

impl Maker<'_> {
    fn text(&self, text: &str) -> String {
        self.texts.translate(text).into_owned()
    }

    fn said(&self, tip: &str, name: &str, help: &str) -> Said {
        Said { tip: self.text(tip), name: self.text(name), help: self.text(help) }
    }

    /// A line that is cut off when it is too long.
    fn line(&self, text: &str, classes: &[&str]) -> gtk4::Label {
        let line = gtk4::Label::builder().label(text).xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::End).build();
        for class in classes {
            line.add_css_class(class);
        }
        line
    }

    fn button(&self, name: &str, says: &Said) -> gtk4::Button {
        let button = gtk4::Button::with_label(&self.text(name));
        tip(&button, &says.tip);
        describe(&button, &says.name, &says.help);
        button
    }

    /// `inside` as something that can be pressed, with what is over it.
    fn card(&self, inside: gtk4::Box, says: &Said, buttons: &[&gtk4::Button]) -> Card {
        let card = gtk4::Overlay::builder().child(&inside).build();
        card.add_css_class("oddsnap-capture");
        card.set_overflow(gtk4::Overflow::Hidden);
        card.set_focusable(true);
        tip(&card, &says.tip);
        // Without a role it has no name for a screen reader.
        card.set_accessible_role(gtk4::AccessibleRole::Button);
        describe(&card, &says.name, &says.help);
        let whole = gtk4::Overlay::builder().child(&card).build();
        let mark = gtk4::Box::builder().halign(gtk4::Align::Start).valign(gtk4::Align::Start).can_target(false).visible(false).build();
        mark.add_css_class("oddsnap-mark");
        for set in [gtk4::Box::set_margin_start, gtk4::Box::set_margin_top] {
            set(&mark, self.scale.of(8));
        }
        let sign = glyph(glyphs::ACCEPTED, 12);
        sign.set_hexpand(true);
        mark.append(&sign);
        let beside = gtk4::Box::builder().spacing(self.scale.of(8)).halign(gtk4::Align::End).build();
        for button in buttons {
            beside.append(*button);
        }
        whole.add_overlay(&beside);
        whole.add_overlay(&mark);
        Card {
            whole,
            card: Some(card),
            mark: Some(mark),
            beside: Some(beside),
            more: None,
            open: None,
            copy: None,
            picture: None,
            waits: None,
            fills: None,
        }
    }

    /// A card with its own buttons.
    fn note(&self, inside: gtk4::Box, says: &Said, open: Option<gtk4::Button>, copy: gtk4::Button, at: gtk4::Align) -> Card {
        for (set, room) in [
            (gtk4::Box::set_margin_start as fn(&gtk4::Box, i32), 12),
            (gtk4::Box::set_margin_end, 12),
            (gtk4::Box::set_margin_top, 8),
            (gtk4::Box::set_margin_bottom, 8),
        ] {
            set(&inside, self.scale.of(room));
        }
        let around = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        inside.set_vexpand(true);
        around.append(&inside);
        let buttons: Vec<_> = open.iter().chain([&copy]).collect();
        let mut card = self.card(around, says, &buttons);
        if let Some(beside) = &card.beside {
            beside.set_valign(at);
            for set in [gtk4::Box::set_margin_end, gtk4::Box::set_margin_top, gtk4::Box::set_margin_bottom] {
                set(beside, self.scale.of(8));
            }
        }
        (card.open, card.copy) = (open, Some(copy));
        card
    }
}

pub fn day(title: &str) -> Card {
    let title = heading(title, "title-4");
    title.set_valign(gtk4::Align::Center);
    let whole = gtk4::Overlay::builder().child(&title).build();
    Card { whole, card: None, mark: None, beside: None, more: None, open: None, copy: None, picture: None, waits: None, fills: None }
}

/// `details` is what the search index knows, for those who want to see it. `size` is that of the picture.
pub fn file(entry: &Entry, info: &Info, details: &str, size: (f64, f64), texts: &Texts, scale: Scale) -> Card {
    let maker = Maker { texts, scale };
    let is_sticker = entry.kind == Kind::Sticker;
    let is_video = matches!(entry.kind, Kind::Video | Kind::Gif);
    let high = (size.1 * scale.times()).round() as i32;

    let shown = gtk4::Box::builder().height_request(high).build();
    shown.add_css_class("oddsnap-shown");
    let top = gtk4::Overlay::builder().child(&shown).build();
    let waits = glyph(if is_video { glyphs::VIDEO } else { glyphs::PICTURE }, scale.of(20));
    waits.set_opacity(0.6);
    top.add_overlay(&waits);
    let picture = gtk4::Picture::builder().can_shrink(true).build();
    if is_sticker {
        for set in [gtk4::Picture::set_margin_start, gtk4::Picture::set_margin_end, gtk4::Picture::set_margin_top, gtk4::Picture::set_margin_bottom] {
            set(&picture, scale.of(8));
        }
    }
    top.add_overlay(&picture);
    if let Some(name) = &info.plays {
        let play = gtk4::Box::builder().halign(gtk4::Align::Center).valign(gtk4::Align::Center).build();
        play.add_css_class("oddsnap-play");
        let sign = glyph(glyphs::PLAY, 16);
        sign.set_hexpand(true);
        play.append(&sign);
        tip(&play, name);
        top.add_overlay(&play);
    }
    for (sign, side) in [(info.mark.as_ref().map(|(text, says)| (*text, says)), gtk4::Align::Start), (info.provider.as_ref().map(|(text, says)| (text.as_str(), says)), gtk4::Align::End)] {
        let Some((text, says)) = sign else { continue };
        let logo = info.logo.filter(|_| side == gtk4::Align::End).and_then(|logo| crate::look::picture(Picture::Logo(logo), scale.of(16)));
        let sign: gtk4::Widget = match logo {
            Some(logo) => {
                let around = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                around.set_accessible_role(gtk4::AccessibleRole::Img);
                around.add_css_class("oddsnap-sign");
                around.append(&logo);
                around.upcast()
            }
            None => maker.line(text, &["oddsnap-sign", "oddsnap-line"]).upcast(),
        };
        sign.set_halign(side);
        sign.set_valign(gtk4::Align::End);
        for set in [gtk4::Widget::set_margin_start, gtk4::Widget::set_margin_end, gtk4::Widget::set_margin_bottom] {
            set(&sign, scale.of(8));
        }
        tip(&sign, says);
        describe(&sign, says, "");
        top.add_overlay(&sign);
    }

    let below = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    below.set_margin_top(scale.of(6));
    below.set_margin_start(scale.of(12));
    // Room for the button with more.
    below.set_margin_end(scale.of(36));
    let title = maker.line(&info.title, &[]);
    title.set_height_request(scale.of(20));
    below.append(&title);
    for line in &info.lines {
        let one = maker.line(&line.text, &["oddsnap-line", if line.is_error { "error" } else { "dim-label" }]);
        one.set_height_request(scale.of(16));
        describe(&one, &format!("{}: {}", line.name, line.text), "");
        below.append(&one);
    }
    let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    inside.append(&top);
    inside.append(&below);

    let more = gtk4::Button::builder().child(&glyph(glyphs::MORE, scale.of(16))).build();
    more.add_css_class("flat");
    more.add_css_class("circular");
    tip(&more, &info.more_name);
    describe(&more, &info.more_name, &maker.text("Press Enter or Space to open this history item's actions."));
    let tip = if details.is_empty() { info.tip.clone() } else { format!("{}\n\n{details}", info.tip) };
    // A screen reader has to tell one card from the other.
    let says = Said { tip, name: format!("{}, {}", info.name, info.title), help: info.help.clone() };
    let mut card = maker.card(inside, &says, &[&more]);
    if let Some(beside) = &card.beside {
        beside.set_valign(gtk4::Align::Start);
        beside.set_margin_top(high + scale.of(4));
        beside.set_margin_end(scale.of(4));
    }
    card.more = Some(more);
    card.picture = Some(picture);
    card.waits = Some(waits.upcast());
    card.fills = (!is_sticker).then_some(size);
    card
}

/// The first lines, for a label that has only so many. Pango would allow that many for each paragraph of the text, so a new
/// line is one inside of a paragraph here. The space is seen when a part of the text is behind it on the last line.
fn first_lines(text: &str, most: usize) -> String {
    let mut lines = text.lines();
    let first: Vec<_> = lines.by_ref().take(most).collect();
    first.join(" \u{2028}") + if lines.next().is_some() { "\u{2026}" } else { "" }
}

pub fn text(one: &Note, is_opened: bool, dates: &dyn Dates, texts: &Texts, scale: Scale) -> Card {
    let maker = Maker { texts, scale };
    let long = long_text(&one.text, texts);
    let is_opened = is_opened && long.is_long;
    let most = if long.is_long { 4 } else { 8 };
    let shown = label(&if is_opened { one.text.clone() } else { first_lines(&long.start, most) }, &["oddsnap-line"]);
    shown.set_vexpand(true);
    shown.set_valign(gtk4::Align::Start);
    if !is_opened {
        shown.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        shown.set_lines(most as i32);
    }
    if oddsnap_core::read_text::direction(shown.text().as_str()) != Some(true) {
        shown.set_direction(gtk4::TextDirection::Ltr);
    }
    describe(&shown, &maker.text("Recognized text"), &long.help);
    let when = ago(one.captured_at, dates, texts);
    let time = maker.line(&when, &["oddsnap-line", "dim-label"]);
    time.set_height_request(scale.of(32));
    describe(&time, &texts.format("Captured {0}", &[(&*when).into()]), "");
    let inside = gtk4::Box::new(gtk4::Orientation::Vertical, scale.of(4));
    inside.append(&shown);
    inside.append(&time);

    let open = long.is_long.then(|| {
        let (name, says) = if is_opened { ("Show less", "Show less text") } else { ("Show more", "Show more text") };
        maker.button(name, &maker.said(says, says, ""))
    });
    let copy = maker.button("Copy all", &maker.said("Copy all text", "Copy text history item", "Copy all text from this history item."));
    let help = "Press Enter or Space to copy this text item. In select mode, press Enter or Space to select it.";
    let about = Said { tip: long.tip, ..maker.said("", "Text history item", help) };
    maker.note(inside, &about, open, copy, gtk4::Align::End)
}

/// Two lines beside a picture.
fn beside_picture(picture: &impl IsA<gtk4::Widget>, title: &gtk4::Label, below: &gtk4::Label, buttons: i32, scale: Scale) -> gtk4::Box {
    let words = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).valign(gtk4::Align::Center).hexpand(true).build();
    words.append(title);
    words.append(below);
    // Room for the buttons.
    words.set_margin_end(scale.of(buttons));
    let inside = gtk4::Box::new(gtk4::Orientation::Horizontal, scale.of(12));
    inside.append(picture);
    inside.append(&words);
    inside
}

pub fn color(one: &Note, dates: &dyn Dates, texts: &Texts, scale: Scale) -> Card {
    let maker = Maker { texts, scale };
    let (hex, parts) = color_text(&one.text, texts);
    let color = color_of(&one.text);
    let about = match color {
        Some(_) => texts.format("Preview of saved color {0}.", &[(&*hex).into()]),
        None => texts.format("Saved color value {0} could not be parsed.", &[(&*one.text).into()]),
    };
    let round = gtk4::DrawingArea::builder().width_request(scale.of(36)).height_request(scale.of(36)).valign(gtk4::Align::Center).build();
    round.set_draw_func(move |round, to, width, height| {
        let (x, y) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        to.arc(x, y, x.min(y) - 1.0, 0.0, std::f64::consts::TAU);
        if let Some(parts) = color {
            let [r, g, b] = parts.map(|part| f64::from(part) / 255.0);
            to.set_source_rgb(r, g, b);
            // What cannot be drawn is left out.
            let _ = to.fill_preserve();
        }
        let ink = round.style_context().color();
        to.set_source_rgba(ink.red().into(), ink.green().into(), ink.blue().into(), 0.3);
        to.set_line_width(1.0);
        let _ = to.stroke();
    });
    describe(&round, &about, "");
    let title = maker.line(&hex, &["oddsnap-code", "heading"]);
    title.set_direction(gtk4::TextDirection::Ltr);
    title.set_halign(gtk4::Align::Start);
    let below = maker.line(&format!("{parts} \u{b7} {}", ago(one.captured_at, dates, texts)), &["oddsnap-line", "dim-label"]);
    let inside = beside_picture(&round, &title, &below, 80, scale);

    let help = "Press Enter or Space to copy this color. In select mode, press Enter or Space to select it.";
    // In the C# app this name is only there in English.
    let says = Said { name: format!("Color history item {hex}"), ..maker.said("Copy this color value", "", help) };
    let copy = maker.button("Copy", &maker.said("Copy this color value", "Copy color value", "Copy this color value to the clipboard."));
    maker.note(inside, &says, None, copy, gtk4::Align::Center)
}

pub fn code(one: &Note, dates: &dyn Dates, texts: &Texts, scale: Scale) -> Card {
    let maker = Maker { texts, scale };
    let kind = code_name(&one.format);
    let of_kind = |text: &str| texts.format(text, &[kind.into()]);
    let wide = if code_shape(one) == Some(Code::Wide) { 88 } else { 56 };
    let (has_link, long) = (link_in(&one.text).is_some(), long_text(&one.text, texts));
    let picture = gtk4::Picture::builder().can_shrink(true).build();
    // An Aztec code comes with white sides, and would take more room for them than the others have.
    let room = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    room.set_size_request(scale.of(wide), scale.of(56));
    let place = gtk4::Overlay::builder().child(&room).valign(gtk4::Align::Center).hexpand(false).build();
    place.add_overlay(&picture);
    describe(&picture, &of_kind("{0} preview"), &of_kind("Preview image for this {0} history item."));
    let title = label(&first_lines(&long.start, 2), &["oddsnap-line"]);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    title.set_lines(2);
    let below = maker.line(&format!("{kind} \u{b7} {}", ago(one.captured_at, dates, texts)), &["oddsnap-line", "dim-label"]);
    let inside = beside_picture(&place, &title, &below, if has_link { 180 } else { 90 }, scale);

    let open = has_link.then(|| maker.button("Open", &maker.said("Open this code URL", "Open code URL", "Open this QR/barcode URL in your default browser.")));
    let copy = maker.button("Copy", &maker.said("Copy this QR/barcode text", "Copy code text", "Copy this QR/barcode text to the clipboard."));
    let help = "Press Enter or Space to copy this QR/barcode text. In select mode, press Enter or Space to select it.";
    let says = Said { name: of_kind("{0} history item"), ..maker.said("Copy this QR/barcode text", "", help) };
    let mut card = maker.note(inside, &says, open, copy, gtk4::Align::Center);
    card.picture = Some(picture);
    card
}
