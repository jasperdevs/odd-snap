use super::focus;
use super::kit::{app, guarded, locked, look_at_screens, main_thread, space, urls, Timer};
use super::surface;
use crate::events::Event;
use crate::surface::Input;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{kCFRunLoopCommonModes, CFRetained, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, CGPoint, CGRect};
use objc2_core_graphics::CGMainDisplayID;
use objc2_foundation::{ns_string, NSArray, NSDate, NSDefaultRunLoopMode, NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSURL};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::ffi::c_void;
use std::sync::Mutex;

type Act = Box<dyn FnOnce() + Send>;

/// What wakes the main thread. The queue of the system for that thread would not do: it does nothing while something from it
/// is still running, and that can be a menu.
struct Waker(CFRetained<CFRunLoopSource>, CFRetained<CFRunLoop>);
// SAFETY: both may be used from every thread, Apple says so.
unsafe impl Send for Waker {}

impl Waker {
    fn wake(&self) {
        self.0.signal();
        self.1.wake_up();
    }
}

static WAITING: Mutex<VecDeque<Act>> = Mutex::new(VecDeque::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

thread_local! {
    static HAPPENED: Cell<Option<fn(Event)>> = const { Cell::new(None) };
    static TIMERS: RefCell<BTreeMap<usize, Timer>> = const { RefCell::new(BTreeMap::new()) };
    static LISTENER: RefCell<Option<Retained<AppListener>>> = const { RefCell::new(None) };
    static MONITORS: RefCell<Vec<(CGRect, f64)>> = const { RefCell::new(Vec::new()) };
    static ENDS: Cell<bool> = const { Cell::new(false) };
    static IS_READY: Cell<bool> = const { Cell::new(false) };
}

/// Where they are, and how many pixels a point has there.
fn monitors() -> Vec<(CGRect, f64)> {
    NSScreen::screens(main_thread()).iter().map(|screen| (screen.frame(), screen.backingScaleFactor())).collect()
}

pub fn happen(event: Event) {
    if let Some(happened) = HAPPENED.get() {
        happened(event);
    }
}

define_class!(
    // SAFETY: an NSObject asks nothing of those that build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OddSnapAppListener"]
    struct AppListener;

    unsafe impl NSObjectProtocol for AppListener {}

    unsafe impl NSApplicationDelegate for AppListener {
        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _: &NSNotification) {
            guarded((), || happen(Event::Ends));
        }

        #[unsafe(method(application:openURLs:))]
        fn open(&self, _: &NSApplication, files: &NSArray<NSURL>) {
            let files = urls(files);
            guarded((), || happen(Event::Open(files)));
        }

        /// A Mac does not start a second copy of a program. It says this to the first one.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, _has_windows: bool) -> bool {
            guarded((), || happen(Event::StartedAgain));
            false
        }

        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn is_secure(&self, _: &NSApplication) -> bool {
            true
        }
    }

    impl AppListener {
        #[unsafe(method(oddsnapQuits:))]
        fn quits(&self, _: Option<&AnyObject>) {
            guarded((), || happen(Event::Quits));
        }

        #[unsafe(method(looksChanged:))]
        fn looks_changed(&self, _: &NSNotification) {
            // The settings of the system are only new a moment later.
            post(Box::new(|| {
                surface::tell_all(&Input::LooksChanged);
                happen(Event::LooksChanged);
            }));
        }

        #[unsafe(method(windowOpened:))]
        fn window_opened(&self, _: &NSNotification) {
            guarded((), surface::look_at_others);
        }

        /// Also one of the settings, which are not made here.
        #[unsafe(method(windowCloses:))]
        fn window_closes(&self, about: &NSNotification) {
            guarded((), || {
                let window = about.object().and_then(|window| window.downcast::<NSWindow>().ok());
                if window.is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::Titled)) {
                    focus::give_back(None);
                }
            });
        }

        #[unsafe(method(programLeft:))]
        fn program_left(&self, about: &NSNotification) {
            guarded((), || {
                // SAFETY: a name that is always there.
                let program = about.userInfo().and_then(|about| about.objectForKey(unsafe { NSWorkspaceApplicationKey }));
                if let Some(program) = program.and_then(|program| program.downcast::<NSRunningApplication>().ok()) {
                    focus::had_it(program.processIdentifier());
                }
            });
        }

        #[unsafe(method(screensChanged:))]
        fn screens_changed(&self, _: &NSNotification) {
            guarded((), || {
                let before = space();
                let now = look_at_screens();
                if now.factor != before.factor {
                    surface::tell_all(&Input::Scaled(now.factor as f32));
                }
                // macOS says this too when only the Dock comes, goes or grows.
                let monitors = monitors();
                let are_other = MONITORS.replace(monitors.clone()) != monitors;
                surface::screens_changed(are_other);
                happen(Event::ScreensChanged);
            });
        }
    }
);

impl AppListener {
    fn new(main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(());
        // SAFETY: how every NSObject is made.
        unsafe { msg_send![super(this), init] }
    }

    fn listen(&self) {
        let looks = sel!(looksChanged:);
        let everywhere = NSDistributedNotificationCenter::defaultCenter();
        let here = NSNotificationCenter::defaultCenter();
        let desktop = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: the methods are there, take a notification, and this object lives as long as the program.
        unsafe {
            for name in [ns_string!("AppleInterfaceThemeChangedNotification"), ns_string!("AppleColorPreferencesChangedNotification")] {
                everywhere.addObserver_selector_name_object(self, looks, Some(name), None);
            }
            here.addObserver_selector_name_object(self, looks, Some(NSSystemColorsDidChangeNotification), None);
            desktop.addObserver_selector_name_object(self, looks, Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification), None);
            here.addObserver_selector_name_object(self, sel!(windowOpened:), Some(NSWindowDidBecomeKeyNotification), None);
            here.addObserver_selector_name_object(self, sel!(windowCloses:), Some(NSWindowWillCloseNotification), None);
            desktop.addObserver_selector_name_object(self, sel!(programLeft:), Some(NSWorkspaceDidDeactivateApplicationNotification), None);
            here.addObserver_selector_name_object(self, sel!(screensChanged:), Some(NSApplicationDidChangeScreenParametersNotification), None);
        }
    }
}

pub fn start(happened: fn(Event)) -> Result<(), String> {
    let main = MainThreadMarker::new().ok_or("OddSnap has to start on the main thread.")?;
    if CGMainDisplayID() == 0 {
        return Err("There is no screen.".into());
    }
    HAPPENED.set(Some(happened));
    let app = app();
    // In the menu bar only. No symbol in the Dock.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    super::main_menu::make(main, &app);
    let listener = AppListener::new(main);
    listener.listen();
    app.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    LISTENER.set(Some(listener));
    look_at_screens();
    MONITORS.set(monitors());
    oddsnap_core::icons::use_system(super::symbols::cover);
    wake_here().ok_or("macOS gave no loop for the main thread.")?;
    Ok(())
}

fn wake_here() -> Option<()> {
    unsafe extern "C-unwind" fn perform(_: *mut c_void) {
        do_waiting();
    }
    let mut context = CFRunLoopSourceContext {
        version: 0,
        info: std::ptr::null_mut(),
        retain: None,
        release: None,
        copyDescription: None,
        equal: None,
        hash: None,
        schedule: None,
        cancel: None,
        perform: Some(perform),
    };
    // SAFETY: macOS copies the context, and the function is always there.
    let source = unsafe { CFRunLoopSource::new(None, 0, &mut context) }?;
    let runs = CFRunLoop::main()?;
    // SAFETY: a name that is always there.
    runs.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    let waker = Waker(source, runs);
    // Something may have come before this.
    waker.wake();
    *locked(&WAKER) = Some(waker);
    Some(())
}

pub fn run() {
    if !ENDS.get() {
        IS_READY.set(true);
        app().run();
    }
}

pub fn quit() {
    ENDS.set(true);
    app().stop(None);
    wake_app();
}

/// `stop` only ended the question that was open, so the program still has to be told.
pub fn after_question() {
    if ENDS.get() {
        quit();
    }
}

/// `stop` only counts after the next event.
fn wake_app() {
    let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined, CGPoint::ZERO, NSEventModifierFlags(0), 0.0, 0, None, 0, 0, 0,
    );
    if let Some(event) = event {
        app().postEvent_atStart(&event, true);
    }
}

pub fn post(act: Act) {
    locked(&WAITING).push_back(act);
    if let Some(waker) = &*locked(&WAKER) {
        waker.wake();
    }
}

/// Only what waits already. What that asks for comes after everything else that happens, or the mouse could get stuck.
pub fn do_waiting() {
    let count = locked(&WAITING).len();
    for _ in 0..count {
        // Not in the condition: the lock would last until the end of the loop.
        let next = locked(&WAITING).pop_front();
        let Some(act) = next else { return };
        autoreleasepool(|_| guarded((), act));
    }
    if !locked(&WAITING).is_empty() {
        if let Some(waker) = &*locked(&WAKER) {
            waker.wake();
        }
    }
}

pub fn timer(which: usize, milliseconds: u32) {
    let timer = Timer::new(milliseconds, true, move || happen(Event::Timer(which)));
    TIMERS.with_borrow_mut(|all| all.insert(which, timer));
}

pub fn stop_timer(which: usize) -> bool {
    TIMERS.with_borrow_mut(|all| all.remove(&which)).is_some()
}

/// How long nobody asks whether something is done.
const LOOK_AGAIN: f64 = 0.05;

pub fn wait_until(is_done: &dyn Fn() -> bool) {
    main_thread();
    let app = app();
    if !IS_READY.replace(true) {
        app.finishLaunching();
    }
    while !is_done() && !ENDS.get() {
        autoreleasepool(|_| {
            let until = NSDate::dateWithTimeIntervalSinceNow(LOOK_AGAIN);
            // SAFETY: a name that is always there.
            let mode = unsafe { NSDefaultRunLoopMode };
            if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true) {
                app.sendEvent(&event);
            }
        });
    }
    if ENDS.get() {
        // This loop may have taken the event that ends the outer one.
        wake_app();
    }
}
