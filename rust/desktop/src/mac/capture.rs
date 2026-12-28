//! Pictures and sound from ScreenCaptureKit. Everything here is for any thread.

use super::kit::{area_of, guarded, locked, place_of, space, why};
use super::rules::places::{split, Area};
use super::surface::is_left_out;
use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGImage;
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::*;
use oddsnap_core::geometry::Rect;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const NO_PICTURE: &str = "macOS did not give a picture of the screen.";
const PATIENCE: Duration = Duration::from_secs(5);
/// "BGRA"
const PIXELS: u32 = 0x4247_5241;

/// What ScreenCaptureKit answers from a thread of its own.
struct Answer<T>(T);
// SAFETY: only for what is not changed after it was made, and that Apple lets every thread use: what can be captured, and
// pictures.
unsafe impl<T> Send for Answer<T> {}

type Told<T> = Result<Answer<T>, String>;

/// `ask` gets where the answer goes. An answer that comes too late goes nowhere.
fn wait_for<T>(ask: impl FnOnce(SyncSender<Told<T>>)) -> Result<T, String> {
    let (tell, told) = sync_channel(1);
    ask(tell);
    told.recv_timeout(PATIENCE).map_err(|_| NO_PICTURE)?.map(|answer| answer.0)
}

fn problem(error: *mut NSError) -> String {
    // SAFETY: null, or an error that is there while the answer is given.
    unsafe { error.as_ref() }.map_or_else(|| NO_PICTURE.into(), why)
}

/// What can be captured now.
pub fn content() -> Result<Retained<SCShareableContent>, String> {
    wait_for(|tell| {
        let block = RcBlock::new(move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: null, or what can be captured, which is kept for longer than this call.
            let content = unsafe { Retained::retain(content) };
            let _ = tell.try_send(content.map(Answer).ok_or_else(|| problem(error)));
        });
        // SAFETY: the block takes what macOS gives it.
        unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(false, true, &block) };
    })
}

/// What to read, from where in it, and where that goes in the picture.
pub struct Part {
    filter: Retained<SCContentFilter>,
    from: Area,
    pub to: Rect,
}

/// One for every monitor that shows some of the area.
pub fn parts(content: &SCShareableContent, area: Rect) -> Vec<Part> {
    // SAFETY: plain questions about what can be captured.
    unsafe {
        let own = std::process::id() as i32;
        let is_ours = |window: &SCWindow| window.owningApplication().is_some_and(|app| app.processID() == own);
        let hidden: Vec<_> = content.windows().iter().filter(|window| is_left_out(window.windowID(), is_ours(window))).collect();
        let hidden = NSArray::from_retained_slice(&hidden);
        let displays = content.displays().to_vec();
        let places: Vec<_> = displays.iter().map(|display| area_of(display.frame())).collect();
        let part = |(display, from, to): (usize, Area, Rect)| {
            Part { filter: SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &displays[display], &hidden), from, to }
        };
        split(area, &places, space()).into_iter().map(part).collect()
    }
}

fn settings((w, h): (i32, i32), from: Option<Area>, pointer: bool) -> Retained<SCStreamConfiguration> {
    // SAFETY: plain values that this version of macOS knows.
    unsafe {
        let settings = SCStreamConfiguration::new();
        settings.setWidth(w as usize);
        settings.setHeight(h as usize);
        settings.setPixelFormat(PIXELS);
        settings.setShowsCursor(pointer);
        if let Some(from) = from {
            settings.setSourceRect(place_of(from));
        }
        settings
    }
}

fn shoot(filter: &SCContentFilter, settings: &SCStreamConfiguration) -> Result<CFRetained<CGImage>, String> {
    wait_for(|tell| {
        let block = RcBlock::new(move |picture: *mut CGImage, error: *mut NSError| {
            // SAFETY: null, or a picture, which is kept for longer than this call.
            let picture = std::ptr::NonNull::new(picture).map(|picture| unsafe { CFRetained::retain(picture) });
            let _ = tell.try_send(picture.map(Answer).ok_or_else(|| problem(error)));
        });
        // SAFETY: the block takes what macOS gives it.
        unsafe { SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(filter, settings, Some(&block)) };
    })
}

/// Since macOS 14.
pub fn picture(part: &Part) -> Result<CFRetained<CGImage>, String> {
    shoot(&part.filter, &settings((part.to.w, part.to.h), Some(part.from), false))
}

/// Since macOS 14. None when it is gone.
pub fn picture_of_window(window: u32) -> Result<Option<CFRetained<CGImage>>, String> {
    let content = content()?;
    // SAFETY: plain questions about what can be captured, and values that macOS 14 knows.
    unsafe {
        let Some(found) = content.windows().iter().find(|found| found.windowID() == window) else { return Ok(None) };
        let size = space().pixels(area_of(found.frame()));
        let filter = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &found);
        let settings = settings((size.w, size.h), None, false);
        settings.setIgnoreShadowsSingleWindow(true);
        shoot(&filter, &settings).map(Some)
    }
}

type Received = Box<dyn Fn(&CMSampleBuffer) + Send + Sync>;

pub struct Hears {
    received: Received,
    stopped: Arc<Mutex<Option<String>>>,
}

define_class!(
    // SAFETY: an NSObject asks nothing of those that build on it, and what this one holds may be used by every thread.
    #[unsafe(super(NSObject))]
    #[name = "OddSnapStreamListener"]
    #[ivars = Hears]
    struct StreamListener;

    unsafe impl NSObjectProtocol for StreamListener {}

    unsafe impl SCStreamOutput for StreamListener {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        unsafe fn received(&self, _: &SCStream, sample: &CMSampleBuffer, _: SCStreamOutputType) {
            guarded((), || (self.ivars().received)(sample));
        }
    }

    unsafe impl SCStreamDelegate for StreamListener {
        /// The user can stop it in the menu bar, and a monitor can go.
        #[unsafe(method(stream:didStopWithError:))]
        unsafe fn stopped(&self, _: &SCStream, error: &NSError) {
            guarded((), || *locked(&self.ivars().stopped) = Some(why(error)));
        }
    }
);

/// Runs until it is dropped.
pub struct Stream {
    stream: Retained<SCStream>,
    _listener: Retained<StreamListener>,
    _queue: DispatchRetained<DispatchQueue>,
    stopped: Arc<Mutex<Option<String>>>,
}
// SAFETY: it is only started and stopped, which every thread may do.
unsafe impl Send for Stream {}

impl Stream {
    fn start(filter: &SCContentFilter, settings: &SCStreamConfiguration, kind: SCStreamOutputType, received: Received) -> Result<Self, String> {
        let stopped = Arc::new(Mutex::new(None));
        let listener = StreamListener::alloc().set_ivars(Hears { received, stopped: stopped.clone() });
        // SAFETY: how every NSObject is made.
        let listener: Retained<StreamListener> = unsafe { msg_send![super(listener), init] };
        let queue = DispatchQueue::new("com.jasperdevs.oddsnap.stream", None);
        // SAFETY: the listener has the methods for this, and stays until the stream is gone.
        let stream = unsafe {
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), filter, settings, Some(ProtocolObject::from_ref(&*listener)));
            stream.addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(&*listener), kind, Some(&queue)).map_err(|error| why(&error))?;
            stream
        };
        let this = Self { stream, _listener: listener, _queue: queue, stopped };
        // SAFETY: the block takes what macOS gives it.
        wait_for(|tell| unsafe { this.stream.startCaptureWithCompletionHandler(Some(&done(tell))) })?;
        Ok(this)
    }

    /// Why it does not go on any more.
    pub fn why_stopped(&self) -> Option<String> {
        locked(&self.stopped).clone()
    }

    pub fn of_screen(part: &Part, pointer: bool, received: Received) -> Result<Self, String> {
        let settings = settings((part.to.w, part.to.h), Some(part.from), pointer);
        // SAFETY: plain values.
        unsafe {
            settings.setMinimumFrameInterval(CMTime::new(1, 60));
            settings.setQueueDepth(5);
        }
        Self::start(&part.filter, &settings, SCStreamOutputType::Screen, received)
    }

    /// All that the Mac plays, except for OddSnap. There is only sound together with a monitor, so what is seen of that is as
    /// small and slow as it can be.
    pub fn of_sound(rate: u32, received: Received) -> Result<Self, String> {
        let content = content()?;
        // SAFETY: plain values.
        unsafe {
            let display = content.displays().firstObject().ok_or(NO_PICTURE)?;
            let filter = SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &display, &NSArray::new());
            let settings = settings((2, 2), None, false);
            settings.setMinimumFrameInterval(CMTime::new(1, 1));
            settings.setCapturesAudio(true);
            settings.setExcludesCurrentProcessAudio(true);
            settings.setSampleRate(rate as isize);
            settings.setChannelCount(2);
            Self::start(&filter, &settings, SCStreamOutputType::Audio, received)
        }
    }
}

fn done(tell: SyncSender<Told<()>>) -> RcBlock<dyn Fn(*mut NSError)> {
    RcBlock::new(move |error: *mut NSError| {
        let _ = tell.try_send(if error.is_null() { Ok(Answer(())) } else { Err(problem(error)) });
    })
}

impl Drop for Stream {
    fn drop(&mut self) {
        // One that stopped by itself says that it cannot be stopped.
        // SAFETY: the block takes what macOS gives it.
        let _ = wait_for(|tell| unsafe { self.stream.stopCaptureWithCompletionHandler(Some(&done(tell))) });
    }
}
