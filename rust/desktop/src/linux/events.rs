//! The loop is the one of GLib, which GTK uses too. X, timers and what other threads want done are parts of it.

use super::{surface, x};
use crate::events::Event;
use gtk4::glib::{self, ffi, ControlFlow, Priority, SourceId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::Event as Happened;

type Act = Box<dyn FnOnce() + Send>;
static WAITING: Mutex<VecDeque<Act>> = Mutex::new(VecDeque::new());

thread_local! {
    static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
    static LOOP: RefCell<Option<glib::MainLoop>> = const { RefCell::new(None) };
    static TIMERS: RefCell<HashMap<usize, SourceId>> = RefCell::default();
    static FROM_X: RefCell<VecDeque<Happened>> = const { RefCell::new(VecDeque::new()) };
    static ENDS: Cell<bool> = const { Cell::new(false) };
}

pub fn happen(event: Event) {
    if let Some(happened) = HAPPENED.get() {
        happened(event);
    }
}

pub fn start(happened: fn(Event)) -> Result<(), String> {
    // GNOME knows by this name which program asks for pictures of the screen.
    glib::set_prgname(Some(crate::plain::entries::ID));
    glib::set_application_name("OddSnap");
    let x = x::start()?;
    x.use_keyboard();
    HAPPENED.set(Some(happened));
    LOOP.set(Some(glib::MainLoop::new(None, false)));
    // Without it there are only no dialogs.
    if let Err(error) = libadwaita::init() {
        super::log("dialogs", error);
    }
    keep_own_parts();
    listen_to_x(x);
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        glib::unix_signal_add_local(signal, || {
            end();
            ControlFlow::Continue
        });
    }
    surface::start(x);
    super::cosmic_cursor::follow();
    super::screen::follow();
    Ok(())
}

/// Where the system has no GTK, `oddsnap-launcher` says where that of OddSnap is. Programs that are started from here must
/// not get it. This program has read all of it by now, or reads it here.
fn keep_own_parts() {
    if std::env::var_os("ODDSNAP_PARTS").is_none() {
        return;
    }
    let _ = gtk4::gio::SettingsSchemaSource::default();
    let _ = gtk4::gdk_pixbuf::Pixbuf::formats();
    let _ = glib::system_data_dirs();
    for name in ["ODDSNAP_PARTS", "LD_LIBRARY_PATH", "GSETTINGS_SCHEMA_DIR", "GDK_PIXBUF_MODULE_FILE"] {
        std::env::remove_var(name);
    }
}

fn end() {
    if !ENDS.replace(true) {
        happen(Event::Ends);
        quit();
    }
}

pub fn run() {
    let main = LOOP.with_borrow(Clone::clone);
    if let Some(main) = main.filter(|_| !ENDS.get()) {
        main.run();
    }
}

pub fn quit() {
    ENDS.set(true);
    if let Some(main) = LOOP.with_borrow(Clone::clone) {
        main.quit();
    }
}

pub fn post(act: Act) {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).push_back(act);
    // One at a time, so what a single one takes long for does not hold up the windows even longer.
    glib::idle_add_full(Priority::DEFAULT, || {
        do_one();
        ControlFlow::Break
    });
}

fn do_one() -> bool {
    let next = WAITING.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
    next.map(|act| act()).is_some()
}

pub fn do_waiting() {
    while do_one() {}
}

/// Calls `act` again and again, also while the one before still runs because it asks something.
fn again(milliseconds: u32, keep: fn(usize, SourceId), act: fn(usize), which: usize) {
    let source = glib::timeout_add_local_once(Duration::from_millis(milliseconds.max(1).into()), move || {
        again(milliseconds, keep, act, which);
        act(which);
    });
    keep(which, source);
}

pub fn timer(which: usize, milliseconds: u32) {
    stop_timer(which);
    let keep = |which, source| {
        TIMERS.with_borrow_mut(|all| all.insert(which, source));
    };
    again(milliseconds, keep, |which| happen(Event::Timer(which)), which);
}

pub fn stop_timer(which: usize) -> bool {
    let source = TIMERS.with_borrow_mut(|all| all.remove(&which));
    source.map(SourceId::remove).is_some()
}

pub fn wait_until(is_done: &dyn Fn() -> bool) {
    let context = glib::MainContext::default();
    // Some answers come from other threads, which do not wake this one.
    let wakes = glib::timeout_add_local(Duration::from_millis(50), || ControlFlow::Continue);
    while !is_done() && !ENDS.get() {
        context.iteration(true);
    }
    wakes.remove();
}

/// As above, but not longer than this. Whether it was done.
pub fn wait_for(most: Duration, is_done: &dyn Fn() -> bool) -> bool {
    let end = std::time::Instant::now() + most;
    wait_until(&|| is_done() || std::time::Instant::now() >= end);
    is_done()
}

/// Takes what came already. Answers of X bring events along, so looking whether there is something to read is not enough.
fn fetch() -> bool {
    let Some(x) = x::main() else { return false };
    x.flush();
    loop {
        match x.c.poll_for_event() {
            Ok(Some(event)) => FROM_X.with_borrow_mut(|all| all.push_back(event)),
            Ok(None) => break,
            // The screen is gone.
            Err(_) => {
                glib::timeout_add_local_once(Duration::ZERO, end);
                break;
            }
        }
    }
    FROM_X.with_borrow(|all| !all.is_empty())
}

unsafe extern "C" fn prepare(_source: *mut ffi::GSource, timeout: *mut i32) -> ffi::gboolean {
    *timeout = -1;
    fetch().into()
}

unsafe extern "C" fn check(_source: *mut ffi::GSource) -> ffi::gboolean {
    fetch().into()
}

unsafe extern "C" fn dispatch(_source: *mut ffi::GSource, _act: ffi::GSourceFunc, _data: ffi::gpointer) -> ffi::gboolean {
    let event = FROM_X.with_borrow_mut(|all| {
        let first = all.pop_front();
        // Of many moves in a row only the last one counts.
        let is_move = |event: Option<&Happened>| if let Some(Happened::MotionNotify(event)) = event { Some((event.event, event.state)) } else { None };
        let mut last = first;
        while is_move(last.as_ref()).is_some() && is_move(last.as_ref()) == is_move(all.front()) {
            last = all.pop_front();
        }
        last
    });
    if let Some(event) = event {
        surface::handle(event);
    }
    1
}

fn listen_to_x(x: &x::X) {
    use std::os::fd::AsRawFd;
    static FUNCTIONS: Functions = Functions(ffi::GSourceFuncs {
        prepare: Some(prepare),
        check: Some(check),
        dispatch: Some(dispatch),
        finalize: None,
        closure_callback: None,
        closure_marshal: None,
    });
    struct Functions(ffi::GSourceFuncs);
    // SAFETY: only function pointers, which nobody changes.
    unsafe impl Sync for Functions {}
    // SAFETY: a source without anything of its own. The loop keeps it until the program ends, as X keeps the file.
    unsafe {
        let source = ffi::g_source_new((&raw const FUNCTIONS.0).cast_mut(), size_of::<ffi::GSource>() as u32);
        ffi::g_source_add_unix_fd(source, x.c.stream().as_raw_fd(), ffi::G_IO_IN | ffi::G_IO_HUP | ffi::G_IO_ERR);
        // Menus and questions run the loop again from inside of an event.
        ffi::g_source_set_can_recurse(source, 1);
        ffi::g_source_attach(source, std::ptr::null_mut());
        ffi::g_source_unref(source);
    }
}
