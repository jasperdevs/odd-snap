//! The controls at the end of a row, or under it.

use crate::cards::Said;
use crate::finder::LongList;
use crate::look::{list_size, say, set_text, set_title, solid, Ink, Look};
use crate::page::{At, Maker};
use crate::places::{grid, Area};
use crate::views::{on_act, on_writing, put, size_of, Typing};
use crate::window::with;
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::{NSSize, NSString};
use oddsnap_pages::{Choice, Control, Kind, Setting, Value};
use serde_json::json;
use std::rc::Rc;

const GAP: f64 = 8.0;

pub enum Piece {
    Switch(Retained<NSSwitch>),
    Choice { list: Retained<NSPopUpButton>, long: Option<Retained<LongList>>, values: Vec<Value>, look: Look },
    Number { field: Retained<NSTextField>, steps: Retained<NSStepper>, least: i64, most: i64 },
    /// `wide` is the room for the longest text next to it.
    Slider { slider: Retained<NSSlider>, text: Retained<NSTextField>, wide: f64, least: i64, step: i64, unit: &'static str },
    Text { field: Retained<NSTextField>, tags: Vec<(Retained<NSButton>, &'static str)> },
    Lines { scroll: Retained<NSScrollView>, text: Retained<NSTextView> },
    Secret(Retained<NSSecureTextField>),
    Shortcut(Retained<NSButton>),
    Button(Retained<NSButton>),
    Colour(Retained<NSColorWell>),
    /// The row itself is the button. It lies over it, and cannot be seen.
    Whole(Retained<NSButton>),
    /// A list has a place of its own.
    Nothing,
}

/// A list of choices at the end of a row has no frame until the pointer is on it, as in System Settings.
pub fn quiet_list(look: Look, list: &NSPopUpButton) {
    look.fit(list);
    const WITHOUT_SHADOW: NSBezelStyle = NSBezelStyle(6);
    list.setBezelStyle(WITHOUT_SHADOW);
    list.setShowsBorderOnlyWhileMouseInside(true);
    list.setAlignment(if look.turn { NSTextAlignment::Left } else { NSTextAlignment::Right });
}

pub fn switch(look: Look) -> Retained<NSSwitch> {
    let switch = NSSwitch::new(look.here);
    // The size of those in System Settings.
    switch.setControlSize(if look.scale > 1.15 { NSControlSize::Small } else { NSControlSize::Mini });
    look.direct(&switch);
    switch
}

pub fn set_on(switch: &NSSwitch, on: bool) {
    let state = if on { NSControlStateValueOn } else { NSControlStateValueOff };
    if switch.state() != state {
        switch.setState(state);
    }
}

/// Tells when the keyboard leaves it, and not only after Enter.
fn write_at_end(field: &NSTextField) {
    if let Some(cell) = field.cell() {
        cell.setSendsActionOnEndEditing(true);
    }
}

fn text_field(look: Look, field: &NSTextField, code: bool) {
    // Code is always from left to right.
    let look = Look { turn: look.turn && !code, ..look };
    look.fit(field);
    look.align(field);
    if let Some(cell) = field.cell() {
        cell.setScrollable(true);
        cell.setWraps(false);
    }
    write_at_end(field);
}

/// Text over more than one line, as plain as it was typed.
pub fn text_view(look: Look, code: bool) -> (Retained<NSScrollView>, Retained<NSTextView>) {
    let scroll = NSTextView::scrollableTextView(look.here);
    let text = scroll.documentView().and_then(|view| view.downcast::<NSTextView>().ok()).unwrap_or_else(|| NSTextView::new(look.here));
    scroll.setBorderType(NSBorderType::BezelBorder);
    scroll.setAutohidesScrollers(true);
    text.setRichText(false);
    text.setAllowsUndo(true);
    text.setFont(Some(&look.font(13.0, false)));
    text.setTextContainerInset(NSSize::new(2.0, 4.0));
    text.setAutomaticQuoteSubstitutionEnabled(false);
    text.setAutomaticDashSubstitutionEnabled(false);
    text.setAutomaticTextReplacementEnabled(false);
    text.setAutomaticSpellingCorrectionEnabled(false);
    if code {
        text.setBaseWritingDirection(NSWritingDirection::LeftToRight);
        text.setAlignment(NSTextAlignment::Left);
    }
    (scroll, text)
}

fn color_of(number: i64) -> Retained<NSColor> {
    solid(number as u32)
}

/// ARGB in one number.
fn number_of(color: &NSColor) -> Option<i64> {
    let color = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let part = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as i64;
    Some(part(color.alphaComponent()) << 24 | part(color.redComponent()) << 16 | part(color.greenComponent()) << 8 | part(color.blueComponent()))
}

impl Piece {
    pub fn whole_row(look: Look) -> Self {
        let button = look.button("");
        button.setTransparent(true);
        Self::Whole(button)
    }

    pub fn new(maker: &Maker, control: &'static Control) -> Self {
        let (look, texts) = (maker.look, maker.texts);
        let translated = |text: &str| NSString::from_str(&texts.translate(text));
        match &control.kind {
            Kind::Switch => Self::Switch(switch(look)),
            Kind::Choice { choices, more, filter, .. } => {
                let more = more.map(|more| (maker.more)(more)).unwrap_or_default();
                let choices: Vec<&Choice> = choices.iter().chain(&more).collect();
                let long = filter.then(|| LongList::new(look.here));
                let list = long.clone().map_or_else(|| NSPopUpButton::new(look.here), Retained::into_super);
                let titles: Vec<_> = choices.iter().map(|choice| if choice.is_name { (&*choice.label).into() } else { texts.translate(&choice.label) }).collect();
                look.choices(&list, titles.iter().map(|title| &**title));
                quiet_list(look, &list);
                Self::Choice { list, long, values: choices.iter().map(|choice| choice.value.clone()).collect(), look }
            }
            Kind::Number { min, max } => {
                let field = NSTextField::new(look.here);
                text_field(look, &field, false);
                field.setAlignment(if look.turn { NSTextAlignment::Left } else { NSTextAlignment::Right });
                let steps = NSStepper::new(look.here);
                steps.setControlSize(field.controlSize());
                steps.setMinValue(*min as f64);
                steps.setMaxValue(*max as f64);
                steps.setIncrement(1.0);
                steps.setValueWraps(false);
                Self::Number { field, steps, least: *min, most: *max }
            }
            Kind::Slider { min, max, step, unit } => {
                let slider = NSSlider::new(look.here);
                look.fit(&slider);
                slider.setMinValue(*min as f64);
                slider.setMaxValue(*max as f64);
                slider.setAltIncrementValue(*step as f64);
                slider.setContinuous(true);
                let text = look.line("", 13.0, false, Ink::Second);
                text.setAlignment(if look.turn { NSTextAlignment::Left } else { NSTextAlignment::Right });
                let wide = [min, max].map(|number| {
                    set_text(&text, &format!("{number}{unit}"));
                    size_of(&text).0
                });
                Self::Slider { slider, text, wide: wide[0].max(wide[1]), least: *min, step: (*step).max(1), unit }
            }
            Kind::Text { lines: true, code, .. } => {
                let (scroll, text) = text_view(look, *code);
                Self::Lines { scroll, text }
            }
            Kind::Text { placeholder, code, tags, .. } => {
                let field = NSTextField::new(look.here);
                text_field(look, &field, *code);
                if !placeholder.is_empty() {
                    field.setPlaceholderString(Some(&translated(placeholder)));
                }
                let tags = tags.iter().map(|(tag, label)| {
                    let button = look.button(&texts.translate(label));
                    button.setControlSize(NSControlSize::Small);
                    button.setFont(Some(&look.font(11.0, false)));
                    button.setToolTip(Some(&NSString::from_str(tag)));
                    (button, *tag)
                });
                Self::Text { field, tags: tags.collect() }
            }
            Kind::Secret => {
                let field = NSSecureTextField::new(look.here);
                text_field(look, &field, true);
                Self::Secret(field)
            }
            Kind::Shortcut => Self::Shortcut(look.button("")),
            Kind::Folder(label) => Self::Button(look.button(&texts.translate(label))),
            Kind::Button { label, danger, .. } => {
                let button = if label.is_empty() { look.icon_button("play", 13.0, "") } else { look.button(&texts.translate(label)) };
                if *danger {
                    button.setHasDestructiveAction(true);
                    button.setContentTintColor(Some(&NSColor::systemRedColor()));
                }
                Self::Button(button)
            }
            Kind::Colour => {
                let well = NSColorWell::new(look.here);
                NSColorPanel::sharedColorPanel(look.here).setShowsAlpha(true);
                Self::Colour(well)
            }
            Kind::Link(_) => Self::whole_row(look),
            Kind::List(_) => Self::Nothing,
        }
    }

    pub fn views(&self) -> Vec<&NSView> {
        match self {
            Self::Switch(view) => vec![view],
            Self::Choice { list, .. } => vec![list],
            Self::Number { field, steps, .. } => vec![field, steps],
            Self::Slider { slider, text, .. } => vec![slider, text],
            Self::Text { field, tags } => std::iter::once(&***field as &NSView).chain(tags.iter().map(|(tag, _)| &***tag as &NSView)).collect(),
            Self::Lines { scroll, .. } => vec![scroll],
            Self::Secret(view) => vec![view],
            Self::Shortcut(view) | Self::Button(view) | Self::Whole(view) => vec![view],
            Self::Colour(view) => vec![view],
            Self::Nothing => Vec::new(),
        }
    }

    /// The one that gets the keyboard and has the name.
    pub fn first(&self) -> Option<&NSView> {
        if let Self::Lines { text, .. } = self { Some(text) } else { self.views().first().copied() }
    }

    pub fn say(&self, said: &Said) {
        if let Some(view) = self.first() {
            say(view, said);
        }
    }

    pub fn set_help(&self, text: &str) {
        if let Some(view) = self.first() {
            view.setAccessibilityHelp(Some(&NSString::from_str(text)));
        }
    }

    /// `p` is the number of the page.
    pub fn listen(&self, p: usize, at: At) {
        let changed = move || with(|window| window.changed(p, at));
        match self {
            Self::Switch(control) => on_act(control, changed),
            Self::Choice { long: Some(long), look, .. } => long.listen(*look, changed),
            Self::Choice { list, .. } => on_act(list, changed),
            Self::Slider { slider, .. } => on_act(slider, changed),
            Self::Secret(field) => on_act(field, changed),
            Self::Colour(well) => on_act(well, changed),
            Self::Number { field, steps, .. } => {
                on_act(field, changed);
                let (field, steps) = (field.clone(), steps.clone());
                let of = steps.clone();
                on_act(&of, move || {
                    set_text(&field, &(steps.doubleValue().round() as i64).to_string());
                    changed();
                });
            }
            Self::Text { field, tags } => {
                on_act(field, changed);
                for (button, tag) in tags {
                    let tag = *tag;
                    on_act(button, move || with(|window| window.add_tag(p, at, tag)));
                }
            }
            Self::Lines { text, .. } => {
                on_writing(text, Typing { ended: Some(Rc::new(changed)), tab_leaves: true, ..Typing::default() });
            }
            Self::Shortcut(button) | Self::Button(button) | Self::Whole(button) => {
                on_act(button, move || with(|window| window.pressed(p, at)));
            }
            Self::Nothing => {}
        }
    }

    /// At the end of a row.
    pub fn size(&self, look: Look) -> (f64, f64) {
        let scale = look.scale;
        match self {
            Self::Choice { list, .. } => list_size(list, 280.0 * scale),
            Self::Number { field, steps, .. } => {
                let (w, h) = size_of(steps);
                (64.0 * scale + 4.0 + w, size_of(field).1.max(h))
            }
            Self::Slider { slider, wide, .. } => (160.0 * scale + GAP + wide, size_of(slider).1.max(18.0 * scale)),
            Self::Text { field, .. } => (240.0 * scale, size_of(field).1),
            Self::Secret(field) => (240.0 * scale, size_of(field).1),
            Self::Shortcut(button) => {
                let (w, h) = size_of(button);
                (w.max(120.0 * scale), h)
            }
            Self::Colour(_) => (44.0 * scale, 24.0 * scale),
            _ => self.first().map_or((0.0, 0.0), size_of),
        }
    }

    fn tags(&self, look: Look, width: f64) -> (Vec<Area>, f64) {
        let Self::Text { tags, .. } = self else { return (Vec::new(), 0.0) };
        let size = tags.iter().map(|(tag, _)| size_of(tag)).fold((0.0f64, 0.0f64), |all, one| (all.0.max(one.0), all.1.max(one.1)));
        grid(tags.len(), width, size.0.min(width), size.1, 6.0 * look.scale, look.turn)
    }

    /// Under a row, where it is as wide as that.
    pub fn height(&self, look: Look, width: f64) -> f64 {
        match self {
            Self::Lines { .. } => 96.0 * look.scale,
            Self::Text { field, tags } if !tags.is_empty() => size_of(field).1 + GAP + self.tags(look, width).1,
            _ => self.size(look).1,
        }
    }

    pub fn place(&self, look: Look, area: Area) {
        let within = |x: f64, w: f64, h: f64| {
            let one = Area::new(x, ((area.h - h) / 2.0).round(), w, h).turned(look.turn, area.w);
            Area { x: one.x + area.x, y: one.y + area.y, ..one }
        };
        match self {
            Self::Number { field, steps, .. } => {
                let (w, h) = size_of(steps);
                let high = size_of(field).1;
                put(field, within(0.0, area.w - w - 4.0, high));
                put(steps, within(area.w - w, w, h));
            }
            Self::Slider { slider, text, wide, .. } => {
                put(slider, within(0.0, area.w - wide - GAP, size_of(slider).1));
                put(text, within(area.w - wide, *wide, size_of(text).1));
            }
            Self::Text { field, tags } => {
                let high = size_of(field).1;
                put(field, Area { h: high, ..area });
                for ((tag, _), place) in tags.iter().zip(self.tags(look, area.w).0) {
                    put(tag, Area { x: area.x + place.x, y: area.y + high + GAP + place.y, ..place });
                }
            }
            _ => {
                if let Some(view) = self.views().first() {
                    put(view, area);
                }
            }
        }
    }

    pub fn is_writing(&self) -> bool {
        match self {
            Self::Number { field, .. } | Self::Text { field, .. } => field.currentEditor().is_some(),
            Self::Secret(field) => field.currentEditor().is_some(),
            Self::Lines { text, .. } => {
                let first = text.window().and_then(|window| window.firstResponder());
                first.is_some_and(|first| std::ptr::addr_eq(&*first, &**text))
            }
            _ => false,
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Self::Number { .. } | Self::Text { .. } | Self::Lines { .. } | Self::Secret(_))
    }

    /// What it says now. `None` when that is no value. `old` is what is set.
    pub fn value(&self, old: &Value) -> Option<Value> {
        Some(match self {
            Self::Switch(switch) => json!(switch.state() == NSControlStateValueOn),
            Self::Choice { list, values, .. } => values.get(usize::try_from(list.indexOfSelectedItem()).ok()?)?.clone(),
            // With letters in it, it stays what it was.
            Self::Number { field, least, most, .. } => {
                field.stringValue().to_string().trim().parse::<i64>().map_or_else(|_| old.clone(), |number| json!(number.clamp(*least, *most)))
            }
            Self::Slider { slider, least, step, .. } => {
                let steps = ((slider.doubleValue() - *least as f64) / *step as f64).round() as i64;
                json!(least + steps * step)
            }
            Self::Text { field, .. } => json!(field.stringValue().to_string()),
            Self::Lines { text, .. } => json!(text.string().to_string()),
            Self::Secret(field) => json!(field.stringValue().to_string()),
            Self::Colour(well) => json!(number_of(&well.color())?),
            Self::Shortcut(_) | Self::Button(_) | Self::Whole(_) | Self::Nothing => return None,
        })
    }

    pub fn show(&self, kind: &Kind, value: &Value) {
        let text = || value.as_str().map_or_else(|| value.to_string(), str::to_owned);
        match self {
            Self::Switch(switch) => set_on(switch, *value == true),
            Self::Choice { list, values, .. } => {
                let known = kind.chosen(value).or_else(|| values.iter().position(|one| one == value));
                let index = known.unwrap_or(0).min(values.len().saturating_sub(1)) as isize;
                if list.indexOfSelectedItem() != index && !values.is_empty() {
                    list.selectItemAtIndex(index);
                }
            }
            Self::Slider { slider, text, unit, .. } => {
                let number = value.as_f64().unwrap_or(0.0);
                if self.value(value).and_then(|now| now.as_f64()) != Some(number) {
                    slider.setDoubleValue(number);
                }
                let says = format!("{number}{unit}");
                set_text(text, &says);
                slider.setAccessibilityValueDescription(Some(&NSString::from_str(&says)));
            }
            Self::Number { field, steps, .. } => {
                steps.setDoubleValue(value.as_f64().unwrap_or(0.0));
                if !self.is_writing() {
                    set_text(field, &text());
                }
            }
            Self::Colour(well) => well.setColor(&color_of(value.as_i64().unwrap_or(0))),
            // Not while someone writes in it.
            _ if self.is_writing() => {}
            Self::Text { field, .. } => set_text(field, &text()),
            Self::Secret(field) => set_text(field, &text()),
            Self::Lines { text: view, .. } => {
                let new = NSString::from_str(&text());
                if *view.string() != *new {
                    view.setString(&new);
                }
            }
            Self::Shortcut(_) | Self::Button(_) | Self::Whole(_) | Self::Nothing => {}
        }
    }

    pub fn set_title(&self, title: &str) {
        if let Self::Button(button) | Self::Shortcut(button) = self {
            set_title(button, title);
        }
    }

    pub fn set_enabled(&self, is_enabled: bool) {
        match self {
            Self::Lines { text, .. } => text.setEditable(is_enabled),
            _ => {
                for view in self.views() {
                    if let Some(control) = view.downcast_ref::<NSControl>().filter(|control| control.isEnabled() != is_enabled) {
                        control.setEnabled(is_enabled);
                    }
                }
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.first().and_then(|view| view.downcast_ref::<NSControl>()).is_none_or(NSControl::isEnabled)
    }

    pub fn set_shown(&self, is_shown: bool) {
        for view in self.views() {
            view.setHidden(!is_shown);
        }
    }

    /// Where the cursor is, or at the end.
    pub fn insert(&self, text: &str) {
        let Self::Text { field, .. } = self else { return };
        let text = NSString::from_str(text);
        match field.currentEditor().and_then(|editor| editor.downcast::<NSTextView>().ok()) {
            // SAFETY: it takes a string.
            Some(editor) => unsafe { editor.insertText_replacementRange(&text, NSText::selectedRange(&editor)) },
            None => field.setStringValue(&field.stringValue().stringByAppendingString(&text)),
        }
    }
}

/// A setting without a control for its value has nothing to compare.
pub fn has_value(control: &Control) -> bool {
    control.setting != Setting::None && !matches!(control.kind, Kind::Shortcut | Kind::Button { .. } | Kind::Folder(_) | Kind::Link(_) | Kind::List(_))
}
