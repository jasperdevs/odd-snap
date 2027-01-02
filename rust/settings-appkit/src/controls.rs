//! The controls at the end of a row, or under it.

use crate::cards::Said;
use crate::finder::LongList;
use crate::look::{color_danger, list_size, say, set_text, set_title, solid, Ink, Look};
use crate::page::{At, Maker};
use crate::places::{grid, Area};
use crate::views::{on_act, on_typing, on_use, on_writing, put, size_of, Typing};
use crate::window::with;
use objc2::rc::{Retained, Weak};
use objc2::sel;
use objc2_app_kit::*;
use objc2_foundation::{NSRange, NSSize, NSString};
use oddsnap_languages::Texts;
use oddsnap_pages::{name_example, picture_of, put_tag, without_tag, words, Choice, Control, Kind, Setting, Value, NO_LANGUAGES};
use serde_json::json;
use std::rc::Rc;

const GAP: f64 = 8.0;

pub enum Piece {
    Switch(Retained<NSSwitch>),
    Choice { list: Retained<NSPopUpButton>, long: Option<Retained<LongList>>, values: Vec<Value>, look: Look },
    Number { field: Retained<NSTextField>, steps: Retained<NSStepper>, least: i64, most: i64 },
    /// `wide` is the room for the longest text next to it.
    Slider { slider: Retained<NSSlider>, text: Retained<NSTextField>, wide: f64, least: i64, step: i64, unit: &'static str },
    /// The example is under the tags.
    Text { field: Retained<NSTextField>, tags: Vec<(Retained<NSButton>, &'static str)>, example: Option<Retained<NSTextField>> },
    Lines { scroll: Retained<NSScrollView>, text: Retained<NSTextView> },
    Secret(Retained<NSSecureTextField>),
    Shortcut { keys: Retained<NSButton>, clear: Retained<NSButton> },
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
        // Line breaks that are pasted become spaces.
        cell.setUsesSingleLineMode(true);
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
                // A Mac gives the sound of all programs together, so there is no output to choose.
                if choices.is_empty() {
                    return Self::Nothing;
                }
                let codes = || choices.iter().map(|choice| choice.value.as_str().unwrap_or("").to_owned()).collect();
                let long = filter.then(|| LongList::new(look.here, codes(), texts.translate(NO_LANGUAGES).into_owned()));
                let list = long.clone().map_or_else(|| NSPopUpButton::new(look.here), Retained::into_super);
                let titles: Vec<_> = choices.iter().map(|choice| if choice.is_name { (&*choice.label).into() } else { texts.translate(&choice.label) }).collect();
                look.choices(&list, titles.iter().map(|title| &**title));
                for (item, choice) in list.itemArray().iter().zip(&choices) {
                    if let Some(picture) = picture_of(control.setting, &choice.value) {
                        item.setImage(look.before_choice(picture).as_deref());
                    }
                }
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
            // In one line there are paths, names and codes.
            Kind::Text { placeholder, tags, .. } => {
                let field = NSTextField::new(look.here);
                text_field(look, &field, true);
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
                let tags: Vec<_> = tags.collect();
                let example = (!tags.is_empty()).then(|| look.line("", 11.0, false, Ink::Second));
                Self::Text { field, tags, example }
            }
            Kind::Secret => {
                let field = NSSecureTextField::new(look.here);
                text_field(look, &field, true);
                Self::Secret(field)
            }
            Kind::Shortcut => Self::Shortcut { keys: look.button(""), clear: look.icon_button("xmark.circle.fill", 12.0, &texts.translate(words::CLEAR_SHORTCUT)) },
            Kind::Folder(label) => Self::Button(look.button(&texts.translate(label))),
            Kind::Button { label, danger, later, .. } => {
                let button = if label.is_empty() { look.icon_button("play", 13.0, "") } else { look.button(&texts.translate(label)) };
                // One that also installs is not red.
                if *danger && later.is_empty() {
                    button.setHasDestructiveAction(true);
                    button.setContentTintColor(Some(&NSColor::systemRedColor()));
                    color_danger(&button);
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
            Self::Text { field, tags, example } => {
                let mut all: Vec<&NSView> = vec![field];
                all.extend(tags.iter().map(|(tag, _)| -> &NSView { tag }));
                all.extend(example.iter().map(|example| -> &NSView { example }));
                all
            }
            Self::Lines { scroll, .. } => vec![scroll],
            Self::Secret(view) => vec![view],
            Self::Shortcut { keys, clear } => vec![keys, clear],
            Self::Button(view) | Self::Whole(view) => vec![view],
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
        let written = || -> Option<Rc<dyn Fn()>> { Some(Rc::new(move || with(|window| window.written(p, at)))) };
        match self {
            Self::Switch(control) => on_act(control, changed),
            Self::Choice { long: Some(long), look, .. } => long.listen(*look, changed),
            Self::Choice { list, .. } => on_act(list, changed),
            Self::Slider { slider, .. } => on_act(slider, move || with(|window| window.moved_slider(p, at))),
            Self::Secret(field) => {
                on_act(field, changed);
                on_typing(field, Typing { changed: written(), ..Typing::default() });
            }
            Self::Colour(well) => on_act(well, changed),
            Self::Number { field, steps, .. } => {
                on_act(field, changed);
                let field = field.clone();
                on_use(steps, move |steps| {
                    set_text(&field, &(steps.doubleValue().round() as i64).to_string());
                    changed();
                });
            }
            Self::Text { field, tags, .. } => {
                on_act(field, changed);
                let (of, has_tags) = (Weak::from(&**field), !tags.is_empty());
                let command = move |command| {
                    let is_before = command == sel!(deleteBackward:);
                    let deletes = has_tags && (is_before || command == sel!(deleteForward:));
                    deletes && of.load().is_some_and(|field| delete_tag(&field, is_before))
                };
                on_typing(field, Typing { changed: written(), command: Some(Box::new(command)), ..Typing::default() });
                for (button, tag) in tags {
                    let tag = *tag;
                    on_act(button, move || with(|window| window.add_tag(p, at, tag)));
                }
            }
            Self::Lines { text, .. } => {
                on_writing(text, Typing { changed: written(), ended: Some(Rc::new(changed)), tab_leaves: true, ..Typing::default() });
            }
            Self::Shortcut { keys: button, .. } | Self::Button(button) | Self::Whole(button) => {
                on_act(button, move || with(|window| window.pressed(p, at)));
                if let Self::Shortcut { clear, .. } = self {
                    on_act(clear, move || with(|window| window.cleared(p, at)));
                }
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
            Self::Shortcut { keys, clear } => {
                let (w, h) = size_of(keys);
                (w.max(120.0 * scale) + if clear.isHidden() { 0.0 } else { size_of(clear).0 + 4.0 }, h)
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
            Self::Text { field, tags, example } if !tags.is_empty() => {
                size_of(field).1 + GAP + self.tags(look, width).1 + example.as_ref().map_or(0.0, |example| GAP + size_of(example).1)
            }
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
            Self::Shortcut { keys, clear } => {
                let (w, h) = if clear.isHidden() { (0.0, 0.0) } else { size_of(clear) };
                put(clear, within(area.w - w, w, h));
                put(keys, within(0.0, area.w - if w > 0.0 { w + 4.0 } else { 0.0 }, area.h));
            }
            Self::Text { field, tags, example } => {
                let high = size_of(field).1;
                put(field, Area { h: high, ..area });
                let (places, all) = self.tags(look, area.w);
                if let Some(example) = example {
                    put(example, Area { y: area.y + high + 2.0 * GAP + all, h: size_of(example).1, ..area });
                }
                for ((tag, _), place) in tags.iter().zip(places) {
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
            Self::Shortcut { .. } | Self::Button(_) | Self::Whole(_) | Self::Nothing => return None,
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
            Self::Shortcut { .. } | Self::Button(_) | Self::Whole(_) | Self::Nothing => {}
        }
    }

    pub fn set_title(&self, title: &str) {
        if let Self::Button(button) = self {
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
                if let Self::Button(button) = self {
                    color_danger(button);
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

    /// Under the text, as it would be with what is in it now.
    pub fn show_example(&self, texts: &Texts) {
        if let Self::Text { field, example: Some(example), .. } = self {
            set_text(example, &name_example(&field.stringValue().to_string(), texts));
        }
    }

    /// In the place of what is selected, or at the end when nobody writes there. The keyboard goes there too.
    pub fn put_tag(&self, tag: &str) {
        let Self::Text { field, .. } = self else { return };
        let text = field.stringValue().to_string();
        if let Some(editor) = editor_of(field) {
            let selected = NSText::selectedRange(&editor);
            let (new, cursor) = put_tag(&text, selected.location..selected.location + selected.length, tag);
            let added: Vec<u16> = new.encode_utf16().take(cursor).skip(selected.location).collect();
            // SAFETY: it takes a string, and the range is what is selected.
            unsafe { editor.insertText_replacementRange(&NSString::from_str(&String::from_utf16_lossy(&added)), selected) };
            return;
        }
        let end = text.encode_utf16().count();
        let (new, cursor) = put_tag(&text, end..end, tag);
        field.setStringValue(&NSString::from_str(&new));
        if let Some(window) = field.window() {
            window.makeFirstResponder(Some(field));
        }
        if let Some(editor) = editor_of(field) {
            NSText::setSelectedRange(&editor, NSRange::new(cursor, 0));
        }
    }
}

fn editor_of(field: &NSTextField) -> Option<Retained<NSTextView>> {
    field.currentEditor()?.downcast().ok()
}

/// A tag goes as a whole. False when there is none next to the cursor.
fn delete_tag(field: &NSTextField, is_before: bool) -> bool {
    let Some(editor) = editor_of(field) else { return false };
    let (selected, text) = (NSText::selectedRange(&editor), editor.string().to_string());
    let Some((new, start)) = without_tag(&text, selected.location, is_before).filter(|_| selected.length == 0) else { return false };
    let gone = NSRange::new(start, text.encode_utf16().count() - new.encode_utf16().count());
    // SAFETY: it takes a string, and the range is in the text.
    unsafe { editor.insertText_replacementRange(&NSString::new(), gone) };
    true
}

/// A setting without a control for its value has nothing to compare.
pub fn has_value(control: &Control) -> bool {
    control.setting != Setting::None && !matches!(control.kind, Kind::Shortcut | Kind::Button { .. } | Kind::Folder(_) | Kind::Link(_) | Kind::List(_))
}
