//! What every window here needs: the start of GTK, icons, pictures and texts.

use crate::{glyphs, sizes, styles};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use libadwaita::prelude::ActionRowExt;
use libadwaita as adw;
use oddsnap_core::image::Image;
use oddsnap_pages::{Icon, Picture};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

/// The first part inside of it, also of what GTK made, that is right.
fn part_of(widget: &gtk4::Widget, is_right: &dyn Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    let mut next = widget.first_child();
    while let Some(child) = next {
        if is_right(&child) {
            return Some(child);
        }
        if let Some(found) = part_of(&child, is_right) {
            return Some(found);
        }
        next = child.next_sibling();
    }
    None
}

/// The place of its arrow is black where nothing puts the windows together.
pub fn without_arrow(popover: &gtk4::Popover) {
    if !popover.display().is_composited() {
        popover.set_has_arrow(false);
    }
}

/// GTK looks for the smallest width at which the words of a row still fit into its height, and for Arabic it can find the one
/// at which they are all on one line. Then the row is wider than the window. Words with a most of lines can always be smaller.
/// None has this many.
pub fn keep_inside(row: &impl IsA<adw::ActionRow>) {
    const MANY: i32 = 40;
    row.set_title_lines(MANY);
    row.set_subtitle_lines(MANY);
}

/// What is dragged, under the pointer at this place in it. GTK has the same pointer whether it can be dropped or not, so a sign
/// beside the pointer says where that is not possible.
pub fn show_dragged(source: &gtk4::DragSource, drag: &gdk::Drag, (x, y): (i32, i32)) {
    const SIGN: i32 = 20;
    let Some(widget) = source.widget() else { return };
    let picture = gtk4::Picture::for_paintable(&gtk4::WidgetPaintable::new(Some(&widget)));
    picture.set_can_shrink(false);
    let sign = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    let cross = glyph(glyphs::CLEAR, 12);
    cross.set_hexpand(true);
    sign.append(&cross);
    sign.add_css_class("oddsnap-no-drop");
    sign.set_size_request(SIGN, SIGN);
    sign.set_halign(gtk4::Align::Start);
    sign.set_valign(gtk4::Align::Start);
    // Right of the pointer, and never outside of what is dragged.
    sign.set_margin_start((x + 14).min(widget.width() - SIGN).max(0));
    sign.set_margin_top((y + 4).min(widget.height() - SIGN).max(0));
    sign.set_visible(false);
    let whole = gtk4::Overlay::new();
    // The place is counted from the left in every language.
    whole.set_direction(gtk4::TextDirection::Ltr);
    whole.set_child(Some(&picture));
    whole.add_overlay(&sign);
    drag.set_hotspot(x, y);
    gtk4::DragIcon::for_drag(drag).set_child(Some(&whole));
    let over = sign.downgrade();
    let show = move |drag: &gdk::Drag| {
        if let Some(sign) = over.upgrade() {
            sign.set_visible(drag.selected_action().is_empty());
        }
    };
    drag.connect_selected_action_notify(show.clone());
    // Nothing changes when it starts where nothing takes it. Whether that is so is not known at once.
    let drag = drag.downgrade();
    glib::timeout_add_local_once(Duration::from_millis(200), move || {
        if let Some(drag) = drag.upgrade() {
            show(&drag);
        }
    });
}

/// Esc ends a drag. On X11 GTK does not listen to the keyboard while something is dragged.
pub fn stop_with_escape(source: &gtk4::DragSource) {
    let listening: Rc<RefCell<Option<(gtk4::Root, gtk4::EventControllerKey)>>> = Rc::default();
    let ends = listening.clone();
    source.connect_drag_begin(move |source, drag| {
        let Some(root) = source.widget().and_then(|widget| widget.root()) else { return };
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let drag = drag.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            if let Some(drag) = drag.upgrade() {
                // What GTK does itself when it is let go where nothing takes it.
                drag.emit_by_name::<()>("cancel", &[&gdk::DragCancelReason::UserCancelled]);
            }
            glib::Propagation::Stop
        });
        root.add_controller(keys.clone());
        listening.replace(Some((root, keys)));
    });
    source.connect_drag_end(move |_, _, _| {
        let ended = ends.take();
        if let Some((root, keys)) = ended {
            root.remove_controller(&keys);
        }
    });
}

/// GTK opens a list with the keyboard at its top, so an arrow key went from there and not from what is chosen.
pub fn begin_at_chosen(list: &impl IsA<gtk4::Widget>) {
    let Some(popover) = part_of(list.upcast_ref(), &|part| part.is::<gtk4::Popover>()) else { return };
    if let Some(popover) = popover.downcast_ref() {
        without_arrow(popover);
    }
    popover.connect_map(|popover| {
        let popover = popover.clone();
        // After GTK gave the keyboard to the top.
        glib::idle_add_local_once(move || {
            let rows = part_of(&popover, &|part| part.is::<gtk4::ListView>());
            let chosen = rows.and_then(|rows| part_of(&rows, &|part| part.state_flags().contains(gtk4::StateFlags::SELECTED)));
            if let Some(chosen) = chosen.filter(|_| popover.is_mapped()) {
                chosen.grab_focus();
            }
        });
    });
}

/// Why a window could not be opened, in English.
#[derive(Clone, Debug)]
pub struct Error(String);

impl Error {
    pub fn new(why: impl fmt::Display) -> Self {
        Self(why.to_string())
    }

    pub fn message(&self) -> String {
        self.0.clone()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// On the thread of the windows, before anything else of GTK. The app can have started it already.
pub fn start(dark: Option<bool>, right_to_left: bool) -> Result<()> {
    thread_local! {
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }
    if !STARTED.get() {
        gtk4::init().map_err(Error::new)?;
        adw::init().map_err(Error::new)?;
        let display = gdk::Display::default().ok_or_else(|| Error::new("There is no display."))?;
        let css = gtk4::CssProvider::new();
        // See-through corners and shadows are black where nothing puts the windows together.
        let flat = if display.is_composited() { "" } else { styles::FLAT };
        css.load_from_data(&(styles::css() + flat));
        gtk4::style_context_add_provider_for_display(&display, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        STARTED.set(true);
    }
    adw::StyleManager::default().set_color_scheme(match dark {
        Some(true) => adw::ColorScheme::ForceDark,
        Some(false) => adw::ColorScheme::ForceLight,
        None => adw::ColorScheme::Default,
    });
    // Widgets do not ask what they are in for this.
    gtk4::Widget::set_default_direction(if right_to_left { gtk4::TextDirection::Rtl } else { gtk4::TextDirection::Ltr });
    Ok(())
}

/// The size of everything in a window, 1 is normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale(pub i32);

impl Scale {
    pub fn new(scale: f64) -> Self {
        Self(sizes::percent(scale))
    }

    pub fn of(self, normal: i32) -> i32 {
        (normal * self.0 + 50) / 100
    }

    pub fn times(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    pub fn put_on(self, window: &impl IsA<gtk4::Widget>) {
        for class in window.css_classes().iter().filter(|class| class.starts_with("oddsnap-size-")) {
            window.remove_css_class(class);
        }
        window.add_css_class(&styles::size_class(self.0));
    }
}

type Outlines = Vec<(Option<u32>, &'static str)>;

mod drawing {
    use super::*;
    use gtk4::subclass::prelude::*;
    use gtk4::{cairo, graphene};
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct Drawing {
        pub outlines: RefCell<Outlines>,
        /// How many units of the outlines there are from side to side.
        pub grid: Cell<f32>,
        pub size: Cell<i32>,
        /// White on dark and blue on light, instead of the color of text.
        pub is_logo: Cell<bool>,
        masks: RefCell<Option<(i32, Vec<cairo::ImageSurface>)>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Drawing {
        const NAME: &'static str = "OddSnapDrawing";
        type Type = super::Drawing;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for Drawing {}

    impl WidgetImpl for Drawing {
        fn measure(&self, _: gtk4::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (self.size.get(), self.size.get(), -1, -1)
        }

        fn snapshot(&self, to: &gtk4::Snapshot) {
            let widget = self.obj();
            let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
            let dots = widget.scale_factor();
            if self.masks.borrow().as_ref().is_none_or(|(of, _)| *of != dots) {
                self.masks.replace(Some((dots, self.render(dots))));
            }
            let picture = to.append_cairo(&graphene::Rect::new(0.0, 0.0, width as f32, height as f32));
            let size = f64::from(self.size.get());
            let (x, y) = (((width - size) / 2.0).round(), ((height - size) / 2.0).round());
            let ink = match (self.is_logo.get(), adw::StyleManager::default().is_dark()) {
                (true, true) => gdk::RGBA::WHITE,
                (true, false) => gdk::RGBA::new(11.0 / 255.0, 47.0 / 255.0, 184.0 / 255.0, 1.0),
                _ => widget.style_context().color(),
            };
            let masks = self.masks.borrow();
            let masks = masks.iter().flat_map(|(_, masks)| masks);
            for ((color, _), mask) in self.outlines.borrow().iter().zip(masks) {
                let part = |shift: u32| color.map(|color| f64::from(color >> shift & 255) / 255.0);
                picture.set_source_rgba(
                    part(16).unwrap_or(ink.red().into()),
                    part(8).unwrap_or(ink.green().into()),
                    part(0).unwrap_or(ink.blue().into()),
                    part(24).unwrap_or(ink.alpha().into()),
                );
                // A picture that cannot be drawn leaves its place empty.
                let _ = picture.mask_surface(mask, x, y);
            }
        }
    }

    impl Drawing {
        fn render(&self, dots: i32) -> Vec<cairo::ImageSurface> {
            let size = self.size.get() * dots;
            let mask = |(_, path): &(Option<u32>, &'static str)| {
                let ink = oddsnap_core::icons::render_on(path, self.grid.get(), size as usize);
                let line = cairo::Format::A8.stride_for_width(size as u32).ok()?;
                let mut lines = vec![0; (line * size) as usize];
                for (to, from) in lines.chunks_exact_mut(line as usize).zip(ink.chunks_exact(size as usize)) {
                    to[..from.len()].copy_from_slice(from);
                }
                let mask = cairo::ImageSurface::create_for_data(lines, cairo::Format::A8, size, size, line).ok()?;
                mask.set_device_scale(dots.into(), dots.into());
                Some(mask)
            };
            self.outlines.borrow().iter().filter_map(mask).collect()
        }
    }
}

glib::wrapper! {
    /// Outlines in the color of the text around them, sharp on every screen.
    pub struct Drawing(ObjectSubclass<drawing::Drawing>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl Drawing {
    fn new(outlines: Outlines, grid: f32, size: i32) -> Self {
        let made: Self = glib::Object::builder().property("accessible-role", gtk4::AccessibleRole::Presentation).build();
        let inside = glib::subclass::prelude::ObjectSubclassIsExt::imp(&made);
        inside.outlines.replace(outlines);
        inside.grid.set(grid);
        inside.size.set(size);
        made.set_halign(gtk4::Align::Center);
        made.set_valign(gtk4::Align::Center);
        made
    }
}

pub fn glyph(glyph: char, size: i32) -> Drawing {
    Drawing::new(glyphs::outline(glyph).map(|path| (None, path)).into_iter().collect(), 20.0, size)
}

/// One of the icons of the tools.
pub fn own_icon(id: &str, size: i32) -> Drawing {
    Drawing::new(oddsnap_core::icons::outline(id, false).map(|path| (None, path)).into_iter().collect(), 20.0, size)
}

pub fn icon(icon: Icon, size: i32) -> Drawing {
    match icon {
        Icon::Glyph(one) => glyph(one, size),
        Icon::Drawing(outlines) => Drawing::new(outlines.to_vec(), 16.0, size),
    }
}

pub fn logo(width: i32) -> Drawing {
    let logo = Drawing::new(vec![(None, oddsnap_pages::LOGO)], 40.0, width);
    glib::subclass::prelude::ObjectSubclassIsExt::imp(&logo).is_logo.set(true);
    logo
}

/// The logo of a service, or one of our icons. The logo is the one for dark or light now.
pub fn picture(one: Picture, size: i32) -> Option<gtk4::Widget> {
    /// Sharp enough for every screen.
    const LONGEST: i32 = 64;
    let name = match one {
        Picture::Icon(id) => return Some(own_icon(id, size).upcast()),
        Picture::Logo(name) => name,
    };
    let image = oddsnap_pictures::open::read(oddsnap_pages::logo(name, adw::StyleManager::default().is_dark())?).ok()?;
    let small = oddsnap_pictures::smaller::with_longest_side(&image, LONGEST).unwrap_or(image);
    let shown = gtk4::Image::from_paintable(Some(&texture(&small)));
    shown.set_pixel_size(size);
    shown.set_valign(gtk4::Align::Center);
    Some(shown.upcast())
}

pub fn texture(image: &Image) -> gdk::Texture {
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    let line = image.width as usize * 4;
    gdk::MemoryTexture::new(image.width, image.height, gdk::MemoryFormat::B8g8r8a8, &glib::Bytes::from_owned(bytes), line).upcast()
}

/// A text of more lines, from the start of the line.
pub fn label(text: &str, classes: &[&str]) -> gtk4::Label {
    let label = gtk4::Label::builder().label(text).xalign(0.0).wrap(true).wrap_mode(gtk4::pango::WrapMode::WordChar).build();
    for class in classes {
        label.add_css_class(class);
    }
    label
}

pub fn heading(text: &str, class: &str) -> gtk4::Label {
    let heading = gtk4::Label::builder().label(text).xalign(0.0).wrap(true).accessible_role(gtk4::AccessibleRole::Heading).build();
    heading.add_css_class(class);
    heading
}

/// What a row shows as its title or below it. libadwaita before 1.2 always takes it for markup. Newer ones can leave it
/// alone, and have to: some show the quotes of a text that is set while the row is made.
pub fn quoted(row: &impl IsA<adw::PreferencesRow>, text: &str) -> glib::GString {
    if row.find_property("use-markup").is_none() {
        return glib::markup_escape_text(text);
    }
    row.set_property("use-markup", false);
    text.into()
}

/// What a screen reader says. An empty help is left out.
pub fn describe(widget: &impl IsA<gtk4::Accessible>, name: &str, help: &str) {
    // The text that is shown in it would be said instead of the name.
    widget.reset_relation(gtk4::AccessibleRelation::LabelledBy);
    widget.update_property(&[gtk4::accessible::Property::Label(name)]);
    if !help.is_empty() {
        widget.update_property(&[gtk4::accessible::Property::Description(help)]);
    }
}

/// Another text for a button that has a name from [`describe`]. GTK forgets that name with `set_label`, so only what is
/// inside changes. False when there is no text in it yet.
fn write_in(widget: &gtk4::Widget, text: &str) -> bool {
    if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
        label.set_label(text);
        return true;
    }
    let mut next = widget.first_child();
    while let Some(child) = next {
        if write_in(&child, text) {
            return true;
        }
        next = child.next_sibling();
    }
    false
}

/// A new one gets its text from here too. `name` is what a screen reader says.
pub fn relabel(button: &impl IsA<gtk4::Button>, text: &str) {
    let button: &gtk4::Button = button.upcast_ref();
    if button.child().is_none_or(|child| !write_in(&child, text)) {
        // Before it has a name.
        button.set_label(text);
    }
}

/// Turns a switch. When that is the answer to a click on it, GTK tells screen readers the new state first and the old one
/// last, so they get it once more after that.
pub fn turn(switch: &gtk4::Switch, on: bool) {
    if switch.is_active() == on {
        return;
    }
    switch.set_active(on);
    let switch = switch.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(switch) = switch.upgrade() {
            let state = if switch.is_active() { gtk4::AccessibleTristate::True } else { gtk4::AccessibleTristate::False };
            switch.update_state(&[gtk4::accessible::State::Checked(state)]);
        }
    });
}

pub fn relabel_menu(button: &gtk4::MenuButton, text: &str) {
    if !write_in(button.upcast_ref(), text) {
        button.set_label(text);
    }
}

pub fn tip(widget: &impl IsA<gtk4::Widget>, text: &str) {
    widget.set_tooltip_text(Some(text).filter(|text| !text.is_empty()));
}

/// Someone is in it with the keyboard.
pub fn is_in(widget: &impl IsA<gtk4::Widget>) -> bool {
    widget.state_flags().contains(gtk4::StateFlags::FOCUS_WITHIN)
}

/// The wheel is for the page, and must not change what the pointer happens to be over.
pub fn leave_wheel(widget: &impl IsA<gtk4::Widget>) {
    let all = widget.observe_controllers();
    let all: Vec<_> = (0..all.n_items()).filter_map(|n| all.item(n)?.downcast::<gtk4::EventControllerScroll>().ok()).collect();
    for wheel in all {
        widget.remove_controller(&wheel);
    }
}

pub fn empty(of: &gtk4::Box) {
    while let Some(child) = of.first_child() {
        of.remove(&child);
    }
}

/// Everything in it goes from left to right, also when the language does not.
pub fn turn_left_to_right(widget: &gtk4::Widget) {
    widget.set_direction(gtk4::TextDirection::Ltr);
    let mut next = widget.first_child();
    while let Some(child) = next {
        turn_left_to_right(&child);
        next = child.next_sibling();
    }
}

/// Once the widgets have their places, which new ones do not have yet.
pub fn soon(run: impl FnOnce() + 'static) {
    glib::timeout_add_local_once(std::time::Duration::from_millis(60), run);
}

/// Scrolls so that this is in the middle.
pub fn to_middle(scroll: &gtk4::ScrolledWindow, widget: &impl IsA<gtk4::Widget>) {
    // In what is scrolled, not in what shows it: when something got the keyboard right before, that has moved already, but
    // its place there is still the old one.
    let Some(inside) = scroll.child().and_then(|shows| shows.first_child()) else { return };
    let Some((_, y)) = widget.translate_coordinates(&inside, 0.0, 0.0) else { return };
    let way = scroll.vadjustment();
    way.set_value(y + f64::from(inside.margin_top()) - (way.page_size() - f64::from(widget.height())) / 2.0);
}

/// "Disable animations". Those that the system turned off stay off.
pub fn hold_still(is_still: bool) {
    static OF_THE_SYSTEM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if let Some(settings) = gtk4::Settings::default() {
        let moves = *OF_THE_SYSTEM.get_or_init(|| settings.is_gtk_enable_animations());
        settings.set_gtk_enable_animations(moves && !is_still);
    }
}
