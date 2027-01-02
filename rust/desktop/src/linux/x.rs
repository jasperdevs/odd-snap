//! The connection to X.

use crate::plain::keys::Layout;
use oddsnap_core::geometry::Rect;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::ThreadId;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::render::{self, ConnectionExt as _};
use x11rb::protocol::shm::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub const NO_SCREEN: &str = "OddSnap needs X or Xwayland, and neither is running.";

pub struct X {
    pub c: RustConnection,
    pub root: Window,
    pub screen: usize,
    /// With see-through parts. None on a screen that has no such windows.
    pub blended: Option<(Visualid, Colormap)>,
    /// For pictures of `blended`.
    pub format: Option<render::Pictformat>,
    pub has_memory: bool,
    /// Of our windows and what is drawn on them.
    pub depth: u8,
    atoms: Mutex<HashMap<String, Atom>>,
}

static MAIN: OnceLock<(ThreadId, X)> = OnceLock::new();
static OTHERS: OnceLock<Option<X>> = OnceLock::new();

/// This thread is the main one.
pub fn start() -> Result<&'static X, String> {
    // The C library keeps what a thread let go of for that thread, up to 64 MB each once pictures were in it, and gives it
    // back to nobody. With these numbers set, pictures get memory of their own, and little is kept.
    #[cfg(target_env = "gnu")]
    // SAFETY: only two numbers.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 1 << 20);
    }
    if MAIN.get().is_none() {
        let x = X::new().map_err(|error| format!("{NO_SCREEN} ({error})"))?;
        let _ = MAIN.set((std::thread::current().id(), x));
    }
    main().ok_or_else(|| NO_SCREEN.to_owned())
}

/// Only for the main thread.
pub fn main() -> Option<&'static X> {
    MAIN.get().filter(|(thread, _)| *thread == std::thread::current().id()).map(|(_, x)| x)
}

/// For any thread. Those that are not the main one share another connection: while they wait for an answer, events of the
/// windows would go to them, and nobody would tell the main thread.
pub fn any() -> Option<&'static X> {
    main().or_else(|| OTHERS.get_or_init(|| X::new().ok()).as_ref())
}

impl X {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let (c, number) = x11rb::connect(None)?;
        let screen = &c.setup().roots[number];
        let root = screen.root;
        // A compositor may give a screen more than 8 bits for each color. Windows with see-through parts have 8 anyway.
        let visual = screen
            .allowed_depths
            .iter()
            .filter(|depth| depth.depth == 32)
            .flat_map(|depth| &depth.visuals)
            .find(|visual| visual.class == VisualClass::TRUE_COLOR && visual.red_mask == 0xFF_0000)
            .map(|visual| visual.visual_id);
        let (mut blended, mut depth) = (None, screen.root_depth);
        if let Some(visual) = visual {
            let colors = c.generate_id()?;
            c.create_colormap(ColormapAlloc::NONE, colors, root, visual)?;
            (blended, depth) = (Some((visual, colors)), 32);
        }
        c.xfixes_query_version(5, 0)?.reply()?;
        let formats = c.render_query_pict_formats()?.reply()?;
        let is_whole = |format: &&render::Pictforminfo| {
            let kind = format.direct;
            format.depth == 32 && (kind.alpha_shift, kind.red_shift, kind.green_shift, kind.blue_shift, kind.alpha_mask) == (24, 16, 8, 0, 255)
        };
        let format = formats.formats.iter().find(is_whole).map(|format| format.id);
        let has_memory = c.shm_query_version()?.reply().is_ok();
        Ok(Self { root, screen: number, blended, format, has_memory, depth, atoms: Mutex::default(), c })
    }

    /// Events of keys say which layout is in use, and a key that is held repeats without being let go.
    pub fn use_keyboard(&self) -> Option<()> {
        let main = xkb::ID::USE_CORE_KBD.into();
        self.c.xkb_use_extension(1, 0).ok()?.reply().ok()?;
        let repeats = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
        let none = xkb::BoolCtrl::from(0u32);
        self.c.xkb_per_client_flags(main, repeats, repeats, none, none, none).ok()?.reply().ok()?;
        // Whoever knows this extension is not told in the old way that the keys are others now.
        let (news, keys) = (xkb::EventType::NEW_KEYBOARD_NOTIFY | xkb::EventType::MAP_NOTIFY, xkb::MapPart::KEY_TYPES | xkb::MapPart::KEY_SYMS);
        self.c.xkb_select_events(main, xkb::EventType::from(0u16), news, keys, keys, &xkb::SelectEventsAux::new()).ok()?.check().ok()
    }

    /// What every key types. None before `use_keyboard`.
    pub fn layouts(&self) -> Option<Layout> {
        let (main, none) = (xkb::ID::USE_CORE_KBD.into(), xkb::MapPart::from(0u16));
        let asked = self.c.xkb_get_map(main, xkb::MapPart::KEY_SYMS, none, 0, 0, 0, 0, 0, 0, 0, 0, xkb::VMod::from(0u16), 0, 0, 0, 0, 0, 0);
        let reply = asked.ok()?.reply().ok()?;
        let of_key = |key: xkb::KeySymMap| {
            let layouts = key.syms.chunks(usize::from(key.width).max(1)).take(usize::from(key.group_info & 15));
            layouts.map(|symbols| [0, 1, 2, 3].map(|at| symbols.get(at).copied().unwrap_or(0))).collect()
        };
        Some(Layout { first: reply.first_key_sym, keys: reply.map.syms_rtrn?.into_iter().map(of_key).collect() })
    }

    pub fn atom(&self, name: &str) -> Atom {
        let mut atoms = self.atoms.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(atom) = atoms.get(name) {
            return *atom;
        }
        let atom = self.c.intern_atom(false, name.as_bytes()).ok().and_then(|asked| asked.reply().ok()).map_or(0, |reply| reply.atom);
        atoms.insert(name.to_owned(), atom);
        atom
    }

    pub fn name_of(&self, atom: Atom) -> String {
        self.c.get_atom_name(atom).ok().and_then(|asked| asked.reply().ok()).map(|reply| String::from_utf8_lossy(&reply.name).into_owned()).unwrap_or_default()
    }

    fn property(&self, window: Window, name: &str) -> Option<GetPropertyReply> {
        const MOST: u32 = 1 << 20;
        self.c.get_property(false, window, self.atom(name), AtomEnum::ANY, 0, MOST).ok()?.reply().ok().filter(|reply| reply.type_ != 0)
    }

    pub fn numbers(&self, window: Window, name: &str) -> Vec<u32> {
        self.property(window, name).and_then(|reply| Some(reply.value32()?.collect())).unwrap_or_default()
    }

    pub fn number(&self, window: Window, name: &str) -> Option<u32> {
        self.numbers(window, name).first().copied()
    }

    pub fn text(&self, window: Window, name: &str) -> Option<String> {
        self.property(window, name).map(|reply| String::from_utf8_lossy(&reply.value).into_owned())
    }

    /// Whether a property that is a list of names has this one.
    pub fn has(&self, window: Window, list: &str, name: &str) -> bool {
        self.numbers(window, list).contains(&self.atom(name))
    }

    pub fn set_numbers(&self, window: Window, name: &str, kind: &str, numbers: &[u32]) {
        let _ = self.c.change_property32(PropMode::REPLACE, window, self.atom(name), self.atom(kind), numbers);
    }

    pub fn set_atoms(&self, window: Window, name: &str, atoms: &[&str]) {
        let atoms: Vec<u32> = atoms.iter().map(|atom| self.atom(atom)).collect();
        self.set_numbers(window, name, "ATOM", &atoms);
    }

    pub fn set_text(&self, window: Window, name: &str, kind: &str, text: &[u8]) {
        let _ = self.c.change_property8(PropMode::REPLACE, window, self.atom(name), self.atom(kind), text);
    }

    pub fn remove(&self, window: Window, name: &str) {
        let _ = self.c.delete_property(window, self.atom(name));
    }

    /// Asks the window manager for something.
    pub fn ask(&self, window: Window, what: &str, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, window, self.atom(what), data);
        let _ = self.c.send_event(false, self.root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, event);
        self.flush();
    }

    pub fn flush(&self) {
        let _ = self.c.flush();
    }

    /// Until X did everything that was said before.
    pub fn wait(&self) {
        let _ = self.c.sync();
    }

    pub fn owner_of(&self, selection: &str) -> Window {
        self.c.get_selection_owner(self.atom(selection)).ok().and_then(|asked| asked.reply().ok()).map_or(0, |reply| reply.owner)
    }

    /// The place of a window on the screen, without a frame.
    pub fn area(&self, window: Window) -> Option<Rect> {
        let size = self.c.get_geometry(window).ok()?;
        let place = self.c.translate_coordinates(window, self.root, 0, 0).ok()?;
        let (size, place) = (size.reply().ok()?, place.reply().ok()?);
        Some(Rect::new(place.dst_x.into(), place.dst_y.into(), size.width.into(), size.height.into()))
    }

    pub fn monitors(&self) -> Vec<randr::MonitorInfo> {
        self.c.randr_get_monitors(self.root, true).ok().and_then(|asked| asked.reply().ok()).map(|reply| reply.monitors).unwrap_or_default()
    }

    pub fn monitor_areas(&self) -> Vec<Rect> {
        self.monitors().iter().map(|m| Rect::new(m.x.into(), m.y.into(), m.width.into(), m.height.into())).collect()
    }

    /// Reads the pixels of a part of a window or pixmap, which has to be inside of it. How many bits they have comes too.
    pub fn read(&self, from: Drawable, area: Rect, memory: &mut Option<Memory>) -> Option<(Vec<u32>, u8)> {
        let (x, y, w, h) = (area.x as i16, area.y as i16, area.w as u16, area.h as u16);
        let size = area.w as usize * area.h as usize * 4;
        let numbers = |bytes: &[u8]| bytes.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
        if let Some(memory) = Memory::with(self, memory, size) {
            let asked = self.c.shm_get_image(from, x, y, w, h, !0, ImageFormat::Z_PIXMAP.into(), memory.segment, 0);
            if let Some(reply) = asked.ok().and_then(|asked| asked.reply().ok()) {
                return (reply.size as usize >= size).then(|| (numbers(&memory.bytes()[..size]), reply.depth));
            }
        }
        let reply = self.c.get_image(ImageFormat::Z_PIXMAP, from, x, y, w, h, !0).ok()?.reply().ok()?;
        (reply.data.len() >= size).then(|| (numbers(&reply.data[..size]), reply.depth))
    }

    /// The other way around, into a pixmap. `area` is in both, and `pixels` are `width` wide. `solid`: what they say about
    /// how see-through they are does not count.
    #[expect(clippy::too_many_arguments, reason = "as many as X wants")]
    pub fn write(&self, to: Drawable, gc: Gcontext, pixels: &[u32], width: i32, area: Rect, solid: bool, memory: &mut Option<Memory>) {
        let more = if solid { 0xFF00_0000 } else { 0 };
        const SMALL: usize = 1 << 18;
        if area.is_empty() {
            return;
        }
        let size = area.w as usize * area.h as usize * 4;
        let row = |y: i32| &pixels[(y * width + area.x) as usize..][..area.w as usize];
        let (w, z) = (area.w as u16, ImageFormat::Z_PIXMAP);
        if size > SMALL {
            if let Some(memory) = Memory::with(self, memory, size) {
                for (to, y) in memory.bytes_mut().chunks_exact_mut(area.w as usize * 4).zip(area.y..area.bottom()) {
                    for (to, pixel) in to.chunks_exact_mut(4).zip(row(y)) {
                        to.copy_from_slice(&(pixel | more).to_le_bytes());
                    }
                }
                let h = area.h as u16;
                let _ = self.c.shm_put_image(to, gc, w, h, 0, 0, w, h, area.x as i16, area.y as i16, self.depth, z.into(), false, memory.segment, 0);
                self.wait(); // the memory is used again for the next picture
                return;
            }
        }
        let most = (self.c.maximum_request_bytes().min(1 << 22) - 64) as i32 / (area.w * 4);
        for y in (area.y..area.bottom()).step_by(most.max(1) as usize) {
            let end = (y + most.max(1)).min(area.bottom());
            let bytes: Vec<u8> = (y..end).flat_map(row).flat_map(|pixel| (pixel | more).to_le_bytes()).collect();
            let _ = self.c.put_image(z, to, gc, w, (end - y) as u16, area.x as i16, y as i16, 0, self.depth, &bytes);
        }
    }

    /// Windows and pixmaps are drawn on with one of these.
    pub fn new_gc(&self, on: Drawable) -> Gcontext {
        let gc = self.c.generate_id().unwrap_or(0);
        let _ = self.c.create_gc(gc, on, &CreateGCAux::new().graphics_exposures(0));
        gc
    }
}

/// Memory that X can write to and read from, so pictures do not go through the connection.
pub struct Memory {
    x: &'static X,
    segment: shm::Seg,
    address: *mut u8,
    size: usize,
}

impl Memory {
    /// The one that is there if it is large enough, or else a new one.
    fn with<'a>(x: &X, kept: &'a mut Option<Memory>, size: usize) -> Option<&'a mut Memory> {
        if kept.as_ref().is_none_or(|memory| memory.size < size || !std::ptr::eq(memory.x, x)) {
            *kept = None;
            // The connections stay until the program ends.
            let x = any().filter(|own| std::ptr::eq(*own, x) && own.has_memory)?;
            *kept = Self::new(x, size);
        }
        kept.as_mut()
    }

    fn new(x: &'static X, size: usize) -> Option<Self> {
        // SAFETY: the calls of the C library as it documents them. The memory is let go of in `drop`, or here if it fails.
        unsafe {
            let id = libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600);
            if id < 0 {
                return None;
            }
            let address = libc::shmat(id, std::ptr::null(), 0);
            let segment = x.c.generate_id().unwrap_or(0);
            let is_shared = address as isize != -1 && x.c.shm_attach(segment, id as u32, false).ok().is_some_and(|asked| asked.check().is_ok());
            // It goes once nobody has it any more, also after a crash.
            libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut());
            if !is_shared {
                if address as isize != -1 {
                    libc::shmdt(address);
                }
                return None;
            }
            Some(Self { x, segment, address: address.cast(), size })
        }
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: as large as it was made, and nobody writes to it while this program reads.
        unsafe { std::slice::from_raw_parts(self.address, self.size) }
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above, and X has read everything before.
        unsafe { std::slice::from_raw_parts_mut(self.address, self.size) }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        let _ = self.x.c.shm_detach(self.segment);
        self.x.flush();
        // SAFETY: attached in `new`, and nothing points to it any more.
        unsafe { libc::shmdt(self.address.cast()) };
    }
}

// SAFETY: plain memory that only one thread has at a time.
unsafe impl Send for Memory {}
