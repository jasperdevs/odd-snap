//! What happens a little later, and always on the main thread.

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSRunLoop, NSRunLoopCommonModes, NSTimer};
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// For everything that AppKit calls: nothing may unwind into it.
pub fn guarded<T: Default>(run: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_default()
}

/// After the event that is handled now. A control must not go away inside of its own click. The main queue would not do:
/// it waits as long as a dialog is open that one of its blocks opened.
pub fn later(run: impl FnOnce() + 'static) {
    let run = Cell::new(Some(run));
    let block = RcBlock::new(move || {
        if let Some(run) = run.take() {
            guarded(run);
        }
    });
    // SAFETY: this is the main thread, where the block was made and runs.
    unsafe { NSRunLoop::mainRunLoop().performInModes_block(&NSArray::from_slice(&[NSRunLoopCommonModes]), &block) };
}

/// From every thread.
pub fn on_main(run: impl FnOnce() + Send + 'static) {
    DispatchQueue::main().exec_async(move || guarded(run));
}

/// Stops when it is dropped.
pub struct Timer(Retained<NSTimer>);

impl Timer {
    /// Also while a menu is open or something is dragged.
    pub fn after(seconds: f64, run: impl Fn() + 'static) -> Self {
        let run = Rc::new(run);
        let block = RcBlock::new(move |_| {
            // It can drop this timer, and what is in the block with it.
            let run = run.clone();
            guarded(|| run());
        });
        // SAFETY: the block runs on the main thread, where it was made.
        let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(seconds, false, &block) };
        // SAFETY: the mode is one of the system.
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        Self(timer)
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.0.invalidate();
    }
}
