//! The monitors, pictures of them, and how the desktop looks.

use super::x::{self, Memory, X};
use super::{bus, config_folder, events, is_desktop, is_wayland, kde, portal, programs, surface};
use crate::events::{post, Event, Handle};
use crate::plain::{places, read_files, uris};
use crate::screen::Monitor;
use crate::surface::Input;
use gtk4::glib::{self, SourceId};
use gtk4::prelude::*;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look, Style};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use x11rb::protocol::composite::ConnectionExt as _;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::*;

const NOT_ALLOWED: &str = "The desktop did not let OddSnap take a picture of the screen. Allow it in the settings of your system and try again.";
const APPEARANCE: &str = "org.freedesktop.appearance";

thread_local! {
    static MEMORY: RefCell<Option<Memory>> = const { RefCell::new(None) };
    static KNOWN: RefCell<Vec<Monitor>> = const { RefCell::new(Vec::new()) };
    static SOON: RefCell<Option<SourceId>> = const { RefCell::new(None) };
    static IS_ASKING: Cell<bool> = const { Cell::new(false) };
}

/// Tells about new looks from now on. Asking the desktop takes a moment, so another thread starts with that.
pub fn follow() {
    KNOWN.set(monitors());
    std::thread::spawn(|| {
        portal::watch_settings(|group, name| {
            if group == APPEARANCE || name == "enable-animations" {
                *LOOKS.lock().unwrap_or_else(PoisonError::into_inner) = None;
                post(surface::looks_changed);
            }
        });
        kde::prepare_pictures();
    });
}

fn read_scale() -> f32 {
    let resources = x::any().and_then(|x| x11rb::resource_manager::new_from_default(&x.c).ok());
    resources.and_then(|all| read_files::scale_of_dpi(all.get_string("Xft.dpi", "")?)).unwrap_or(1.0)
}

static SCALE: AtomicU32 = AtomicU32::new(0);

/// X has one for all monitors.
pub fn scale() -> f32 {
    if SCALE.load(Ordering::Relaxed) == 0 {
        SCALE.store(read_scale().to_bits(), Ordering::Relaxed);
    }
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// The resources of the screen are others. Those have a lot more than the scale.
pub fn scale_changed() {
    let (before, now) = (scale(), read_scale());
    if before != now {
        SCALE.store(now.to_bits(), Ordering::Relaxed);
        surface::send_all(&Input::Scaled(now));
        monitors_changed();
    }
}

/// Several events come for one change, and some for none.
pub fn monitors_changed() {
    let soon = glib::timeout_add_local_once(Duration::from_millis(100), || {
        SOON.set(None);
        let now = monitors();
        let before = KNOWN.replace(now.clone());
        let without_panels = |all: &[Monitor]| all.iter().map(|one| Monitor { work: one.area, ..*one }).collect::<Vec<_>>();
        if without_panels(&before) != without_panels(&now) {
            events::happen(Event::ScreensChanged);
            surface::send_all(&Input::ScreensChanged);
        } else if before != now {
            // Only a panel came or went. That must not end a capture, and what stands beside it finds its new place.
            surface::send_all(&Input::LooksChanged);
        }
    });
    if let Some(before) = SOON.replace(Some(soon)) {
        before.remove();
    }
}

pub fn refresh_rate() -> u32 {
    let rate = x::any().and_then(|x| x.c.randr_get_screen_info(x.root).ok()?.reply().ok()).map_or(0, |reply| reply.rate);
    if rate == 0 { 60 } else { rate.into() }
}

/// The parts that no panel is on. GNOME knows it for each monitor, and the others only for all of them together.
fn work_areas(x: &X) -> Vec<Rect> {
    let desktop = x.number(x.root, "_NET_CURRENT_DESKTOP").unwrap_or(0);
    let areas = |name: &str| -> Vec<Rect> {
        x.numbers(x.root, name).chunks_exact(4).map(|part| Rect::new(part[0] as i32, part[1] as i32, part[2] as i32, part[3] as i32)).collect()
    };
    let each = areas(&format!("_GTK_WORKAREAS_D{desktop}"));
    if each.is_empty() { areas("_NET_WORKAREA").get(desktop as usize).copied().into_iter().collect() } else { each }
}

pub fn monitors() -> Vec<Monitor> {
    let Some(x) = x::any() else { return Vec::new() };
    let (work, scale, refresh_rate) = (work_areas(x), scale(), refresh_rate());
    let mut all: Vec<Monitor> = x
        .monitors()
        .iter()
        .map(|monitor| {
            let area = Rect::new(monitor.x.into(), monitor.y.into(), monitor.width.into(), monitor.height.into());
            let work = work.iter().map(|work| work.intersect(area)).max_by_key(|work| i64::from(work.w) * i64::from(work.h)).filter(|work| !work.is_empty()).unwrap_or(area);
            Monitor { id: monitor.name.into(), area, work, scale, is_main: monitor.primary, refresh_rate }
        })
        .collect();
    if all.is_empty() {
        // Some virtual screens say nothing about monitors.
        let area = x.area(x.root).unwrap_or(Rect::new(0, 0, 1920, 1080));
        all.push(Monitor { id: 0, area, work: area, scale, is_main: true, refresh_rate });
    }
    all.sort_by_key(|monitor| !monitor.is_main);
    all[0].is_main = true;
    all
}

static MAY_CAPTURE: AtomicBool = AtomicBool::new(false);

/// GNOME only asks its user when the program that wants a picture has the window in front, and otherwise says no.
pub fn can_capture() -> bool {
    let may = || !is_wayland() || bus::session().is_none() || kde::gives_pictures() || !is_desktop("GNOME") || portal::has_answer_for_screenshots();
    MAY_CAPTURE.load(Ordering::Relaxed) || {
        let may = may();
        MAY_CAPTURE.store(may, Ordering::Relaxed);
        may
    }
}

fn try_picture() -> bool {
    let Some(path) = portal::take_screenshot() else { return false };
    let _ = std::fs::remove_file(path);
    MAY_CAPTURE.store(true, Ordering::Relaxed);
    true
}

/// So there has to be a window of OddSnap first. It stays there while GNOME asks.
pub fn ask_to_capture() {
    if IS_ASKING.replace(true) {
        return;
    }
    // It may know this program by another name, or a window of ours is in front already.
    if !try_picture() && !can_capture() && gtk4::is_initialized() {
        let text = super::translate("GNOME asks once whether OddSnap may take pictures of the screen.");
        let window = gtk4::Window::builder().title(super::translate("Allow screenshots")).resizable(false).build();
        let all = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(18).margin_top(24).margin_bottom(24).margin_start(24).margin_end(24).build();
        all.append(&gtk4::Label::builder().label(text).wrap(true).max_width_chars(44).build());
        let buttons = gtk4::Box::builder().spacing(12).halign(gtk4::Align::End).build();
        let (cancel, next) = (gtk4::Button::with_label(&super::translate("Cancel")), gtk4::Button::with_label(&super::translate("Next")));
        next.add_css_class("suggested-action");
        buttons.append(&cancel);
        buttons.append(&next);
        all.append(&buttons);
        window.set_child(Some(&all));
        window.set_default_widget(Some(&next));
        let answer: std::rc::Rc<Cell<Option<bool>>> = std::rc::Rc::default();
        for (button, says) in [(&cancel, false), (&next, true)] {
            let answer = answer.clone();
            button.connect_clicked(move |_| answer.set(Some(says)));
        }
        let closed = answer.clone();
        window.connect_close_request(move |_| {
            closed.set(closed.get().or(Some(false)));
            glib::Propagation::Proceed
        });
        window.present();
        events::wait_until(&|| answer.get().is_some());
        if answer.get() == Some(true) {
            buttons.set_sensitive(false);
            try_picture();
            MAY_CAPTURE.store(true, Ordering::Relaxed);
        }
        window.destroy();
        // The capture goes on from here, and GNOME fades the question out first.
        events::wait_for(Duration::from_millis(400), &|| false);
    }
    IS_ASKING.set(false);
}

/// Everything that the monitors show, in one rectangle.
fn everything(x: &X) -> Rect {
    x.monitor_areas().into_iter().reduce(Rect::union).or_else(|| x.area(x.root)).unwrap_or(Rect::EMPTY)
}

pub fn grab(area: Rect, pointer: bool) -> Result<Image, String> {
    if area.is_empty() {
        return Err("The screen could not be read.".into());
    }
    let hidden = surface::hide_in(Some(area));
    let picture = if is_wayland() { grab_wayland(area, pointer) } else { grab_x(area, pointer) };
    surface::show_again(&hidden);
    picture
}

fn grab_x(area: Rect, pointer: bool) -> Result<Image, String> {
    let mut picture = Image { pixels: vec![0xFF00_0000; area.w as usize * area.h as usize], width: area.w, height: area.h };
    read_screen(area, &mut picture.pixels)?;
    if let Some((shape, at)) = pointer_picture().filter(|_| pointer) {
        blend(&mut picture, &shape, Point { x: at.x - area.x, y: at.y - area.y });
    }
    Ok(picture)
}

/// Puts what the monitors show there into `pixels`. What is outside of them stays.
pub fn read_screen(area: Rect, pixels: &mut [u32]) -> Result<(), String> {
    const NOT_READ: &str = "The screen could not be read.";
    let x = x::any().ok_or(NOT_READ)?;
    let visible = area.intersect(x.area(x.root).ok_or(NOT_READ)?);
    if visible.is_empty() {
        return Ok(());
    }
    let setup = x11rb::connection::Connection::setup(&x.c);
    let screen = &setup.roots[x.screen];
    let bits = setup.pixmap_formats.iter().find(|format| format.depth == screen.root_depth).map_or(32, |format| format.bits_per_pixel);
    if bits != 32 {
        return Err(format!("The screen has {bits} bits per pixel, and OddSnap can only read 32."));
    }
    let (mut read, depth) = MEMORY.with_borrow_mut(|memory| x.read(x.root, visible, memory)).ok_or(NOT_READ)?;
    let is_swapped = screen.allowed_depths.iter().flat_map(|depth| &depth.visuals).any(|visual| visual.visual_id == screen.root_visual && visual.red_mask == 0xFF);
    make_usual(&mut read, depth, is_swapped);
    places::put(pixels, area, &read, visible);
    places::black_outside(pixels, area, &x.monitor_areas());
    Ok(())
}

/// Those are nearly always the bytes we want, except on monitors with 10 bits for a color.
fn make_usual(pixels: &mut [u32], depth: u8, is_swapped: bool) {
    for pixel in pixels {
        let p = *pixel;
        *pixel = 0xFF00_0000
            | match (depth, is_swapped) {
                (30, _) => (p >> 22 & 255) << 16 | (p >> 12 & 255) << 8 | p >> 2 & 255,
                (_, true) => (p & 255) << 16 | p & 0xFF00 | p >> 16 & 255,
                _ => p,
            };
    }
}

fn blend(picture: &mut Image, shape: &Image, at: Point) {
    let seen = Rect::new(at.x, at.y, shape.width, shape.height).intersect(Rect::new(0, 0, picture.width, picture.height));
    for y in seen.y..seen.bottom() {
        for x in seen.x..seen.right() {
            let over = shape.pixels[((y - at.y) * shape.width + x - at.x) as usize];
            let under = &mut picture.pixels[(y * picture.width + x) as usize];
            let alpha = over >> 24;
            let mix = |shift: u32| (((over >> shift & 255) * alpha + (*under >> shift & 255) * (255 - alpha) + 127) / 255) << shift;
            *under = 0xFF00_0000 | mix(16) | mix(8) | mix(0);
        }
    }
}

fn grab_wayland(area: Rect, pointer: bool) -> Result<Image, String> {
    if let Some(picture) = kde::gives_pictures().then(|| kde::picture(area, pointer)).flatten() {
        return Ok(picture);
    }
    let path = portal::take_screenshot().ok_or(NOT_ALLOWED)?;
    let all = oddsnap_pictures::open::file(&path);
    let _ = std::fs::remove_file(&path);
    let (all, x) = (all?, x::any().ok_or(NOT_ALLOWED)?);
    let place = everything(x);
    // With scaling, it can have more or fewer pixels than what the windows of X count in.
    let all = if (all.width, all.height) == (place.w, place.h) { all } else { all.scaled(place.w, place.h, Color::rgb(0, 0, 0)) };
    let mut pixels = vec![0xFF00_0000; area.w as usize * area.h as usize];
    places::put(&mut pixels, area, &all.pixels, place);
    Ok(Image { pixels, width: area.w, height: area.h })
}

/// The window around it that the window manager made.
fn frame_of(x: &X, mut window: Window) -> Window {
    for _ in 0..10 {
        match x.c.query_tree(window).ok().and_then(|asked| asked.reply().ok()) {
            Some(tree) if tree.parent != tree.root && tree.parent != 0 => window = tree.parent,
            _ => break,
        }
    }
    window
}

pub fn grab_window(window: Handle) -> Result<Image, String> {
    const NOT_READ: &str = "The window could not be read.";
    let x = x::any().filter(|_| !is_wayland()).ok_or(NOT_READ)?;
    let window = window.0 as Window;
    let frame = frame_of(x, window);
    let area = x.area(frame).ok_or(NOT_READ)?;
    let pixmap = x11rb::connection::Connection::generate_id(&x.c).map_err(|error| error.to_string())?;
    // Only there while a compositor puts the desktop together. Without one a window has nothing behind it.
    let named = x.c.composite_name_window_pixmap(frame, pixmap).ok().is_some_and(|asked| asked.check().is_ok());
    let read = named.then(|| x.read(pixmap, Rect::new(0, 0, area.w, area.h), &mut None)).flatten();
    if named {
        let _ = x.c.free_pixmap(pixmap);
    }
    let (mut pixels, depth) = read.ok_or(NOT_READ)?;
    if depth != 32 {
        make_usual(&mut pixels, depth, false);
    }
    // Its own shadow is part of the window, but not of what one sees as the window.
    let [left, right, top, bottom] = x.numbers(window, "_GTK_FRAME_EXTENTS")[..] else {
        return Ok(Image { pixels, width: area.w, height: area.h });
    };
    let inside = Rect::new(left as i32, top as i32, area.w - (left + right) as i32, area.h - (top + bottom) as i32);
    if inside.is_empty() {
        return Err(NOT_READ.into());
    }
    let mut cut = vec![0; inside.w as usize * inside.h as usize];
    places::put(&mut cut, inside, &pixels, Rect::new(0, 0, area.w, area.h));
    Ok(Image { pixels: cut, width: inside.w, height: inside.h })
}

/// Wayland only shows the one over the windows of X.
pub fn pointer_picture() -> Option<(Image, Point)> {
    let x = x::any().filter(|_| !is_wayland())?;
    let shape = x.c.xfixes_get_cursor_image().ok()?.reply().ok()?;
    // Its colors are already multiplied by how see-through they are.
    let divided = |pixel: &u32| {
        let alpha = pixel >> 24;
        let part = |shift: u32| ((pixel >> shift & 255) * 255).checked_div(alpha).unwrap_or(0).min(255) << shift;
        alpha << 24 | part(16) | part(8) | part(0)
    };
    let picture = Image { pixels: shape.cursor_image.iter().map(divided).collect(), width: shape.width.into(), height: shape.height.into() };
    Some((picture, Point { x: i32::from(shape.x) - i32::from(shape.xhot), y: i32::from(shape.y) - i32::from(shape.yhot) }))
}

#[derive(Clone, Copy)]
struct Looks {
    is_dark: bool,
    accent: Option<Color>,
    has_contrast: bool,
    reduces_motion: bool,
}

static LOOKS: Mutex<Option<(Instant, Looks)>> = Mutex::new(None);

/// Not every desktop tells when it changes, so it is asked again after a while.
fn looks() -> Looks {
    const FRESH: Duration = Duration::from_secs(5);
    let mut known = LOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, looks)) = known.filter(|(at, _)| at.elapsed() < FRESH) {
        return looks;
    }
    let looks = Looks { is_dark: read_dark(), accent: read_accent(), has_contrast: read_contrast(), reduces_motion: read_motion() };
    *known = Some((Instant::now(), looks));
    looks
}

fn read_dark() -> bool {
    let scheme = portal::setting(APPEARANCE, "color-scheme").and_then(|scheme| scheme.downcast_ref::<u32>().ok());
    if let Some(1 | 2) = scheme {
        return scheme == Some(1);
    }
    // XFCE only knows the name of its theme.
    let theme = if is_desktop("XFCE") {
        programs::ask("xfconf-query", &["-c", "xsettings", "-p", "/Net/ThemeName"])
    } else if scheme.is_none() {
        programs::ask("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"])
    } else {
        None
    };
    theme.is_some_and(|theme| theme.to_lowercase().contains("dark"))
}

fn read_accent() -> Option<Color> {
    let (r, g, b): (f64, f64, f64) = portal::setting(APPEARANCE, "accent-color")?.try_into().ok()?;
    // Outside of 0 to 1 means that there is none.
    let is_color = [r, g, b].iter().all(|part| (0.0..=1.0).contains(part));
    let [r, g, b] = [r, g, b].map(|part| (part * 255.0).round() as u8);
    is_color.then_some(Color::rgb(r, g, b))
}

fn read_contrast() -> bool {
    portal::setting(APPEARANCE, "contrast").and_then(|contrast| contrast.downcast_ref::<u32>().ok()) == Some(1)
}

fn read_motion() -> bool {
    portal::setting("org.gnome.desktop.interface", "enable-animations").and_then(|moves| moves.downcast_ref::<bool>().ok()) == Some(false)
}

pub const STYLE: Style = Style::Gnome;

pub fn is_dark() -> bool {
    looks().is_dark
}

pub fn accent() -> Option<Color> {
    looks().accent
}

pub fn has_contrast() -> bool {
    looks().has_contrast
}

/// The themes of Linux do not say which colors they have for that.
pub fn contrast_theme(_scale: f32) -> Option<Look> {
    None
}

pub fn reduces_motion() -> bool {
    looks().reduces_motion
}

pub fn can_span() -> bool {
    true
}

pub fn wallpaper() -> Option<PathBuf> {
    let found = if is_desktop("KDE") {
        let file = std::fs::read_to_string(config_folder().join("plasma-org.kde.plasma.desktop-appletsrc")).ok()?;
        read_files::kde_wallpaper(&file)?.to_owned()
    } else {
        programs::ask("gsettings", &["get", "org.gnome.desktop.background", if is_dark() { "picture-uri-dark" } else { "picture-uri" }])?
    };
    use std::os::unix::ffi::OsStringExt;
    let path = uris::path(found.trim().trim_matches('\''))?;
    Some(PathBuf::from(std::ffi::OsString::from_vec(path))).filter(|path| path.is_file())
}

pub fn asks_for_wallpaper() -> bool {
    false
}

pub fn wallpaper_anyway() -> Option<PathBuf> {
    wallpaper()
}

pub fn give_memory_back() {
    MEMORY.set(None);
}

pub fn draw_pointer(pixels: &mut [u32], area: Rect) {
    if let Some(pointer) = pointer_picture() {
        crate::screen::put_pointer(pixels, area, pointer);
    }
}
