//! Runs a model with ONNX Runtime, the library of Microsoft that the C# app uses too. It is loaded when it is first
//! needed, and only the few calls that this takes are here.

use crate::{Error, Result};
use libloading::Library;
use std::ffi::{c_char, c_void, CStr};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::Mutex;

type Any = *mut c_void;
/// Null when it worked.
type Status = Any;
type Release = unsafe extern "system" fn(Any);

/// The library gives a table with all of its calls. These numbers are places in it, from `onnxruntime_c_api.h`. New
/// calls are only ever added at its end.
macro_rules! calls {
    ($($name:ident $place:literal $call:ty;)*) => {
        struct Calls { $($name: $call,)* }

        impl Calls {
            /// SAFETY: `table` must be the one of ONNX Runtime.
            unsafe fn read(table: *const *const c_void) -> Self {
                // SAFETY: the table has more than 100 calls, and each has the type that the header gives it.
                unsafe { Self { $($name: std::mem::transmute::<*const c_void, $call>(*table.add($place)),)* } }
            }
        }
    };
}

calls! {
    error_message 2 unsafe extern "system" fn(Status) -> *const c_char;
    create_env 3 unsafe extern "system" fn(i32, *const c_char, *mut Any) -> Status;
    create_session 7 unsafe extern "system" fn(Any, *const c_void, *const c_void, *mut Any) -> Status;
    run 9 unsafe extern "system" fn(Any, *const c_void, *const *const c_char, *const Any, usize, *const *const c_char, usize, *mut Any) -> Status;
    input_name 36 unsafe extern "system" fn(Any, usize, Any, *mut *mut c_char) -> Status;
    output_name 37 unsafe extern "system" fn(Any, usize, Any, *mut *mut c_char) -> Status;
    create_tensor 49 unsafe extern "system" fn(Any, *mut c_void, usize, *const i64, usize, i32, *mut Any) -> Status;
    tensor_data 51 unsafe extern "system" fn(Any, *mut *mut c_void) -> Status;
    element_type 60 unsafe extern "system" fn(Any, *mut i32) -> Status;
    dimension_count 61 unsafe extern "system" fn(Any, *mut usize) -> Status;
    dimensions 62 unsafe extern "system" fn(Any, *mut i64, usize) -> Status;
    tensor_shape 65 unsafe extern "system" fn(Any, *mut Any) -> Status;
    create_cpu_memory 69 unsafe extern "system" fn(i32, i32, *mut Any) -> Status;
    free 76 unsafe extern "system" fn(Any, *mut c_void) -> Status;
    default_allocator 78 unsafe extern "system" fn(*mut Any) -> Status;
    release_status 93 Release;
    release_memory 94 Release;
    release_session 95 Release;
    release_value 96 Release;
    release_shape 99 Release;
}

/// `OrtApiBase` of the header.
#[repr(C)]
struct Base {
    api: unsafe extern "system" fn(u32) -> *const *const c_void,
    version: unsafe extern "system" fn() -> *const c_char,
}

/// Every call that is used here was already in the first version.
const VERSION: u32 = 1;
const FLOAT: i32 = 1;
const WARNINGS: i32 = 2;
const ARENA: i32 = 1;

/// The loaded library. It stays loaded.
pub struct Runner {
    calls: Calls,
    env: Any,
    _library: Library,
}

// SAFETY: the table never changes, and the header allows using an environment from every thread.
unsafe impl Send for Runner {}
// SAFETY: as above.
unsafe impl Sync for Runner {}

static LOADED: Mutex<Option<&'static Runner>> = Mutex::new(None);

/// The library, loaded once. `find` gives its file, and is only asked the first time that works.
pub fn runner(find: impl FnOnce() -> Result<std::path::PathBuf>) -> Result<&'static Runner> {
    let mut loaded = LOADED.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some(runner) = *loaded {
        return Ok(runner);
    }
    let runner: &'static Runner = Box::leak(Box::new(Runner::load(&find()?)?));
    *loaded = Some(runner);
    Ok(runner)
}

/// What a model says about each pixel.
pub struct Answer {
    pub values: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

/// Something of the library that has to be given back.
struct Held(Any, Release);

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: it came from the library, belongs to this call, and is given back once.
        unsafe { (self.1)(self.0) }
    }
}

impl Runner {
    fn load(path: &Path) -> Result<Self> {
        // SAFETY: this is Microsoft's library, whose start does nothing but set it up.
        let library = unsafe { Library::new(path) }.map_err(|error| Error::new(error.to_string()))?;
        // SAFETY: the header says that this is the type of it.
        let base = unsafe { library.get::<unsafe extern "system" fn() -> *const Base>(b"OrtGetApiBase\0") }.map_err(|error| Error::new(error.to_string()))?;
        // SAFETY: it needs nothing, and the base it gives stays for as long as the library.
        let table = unsafe { ((*base()).api)(VERSION) };
        if table.is_null() {
            return Err(Error::new("This version of ONNX Runtime can't be used."));
        }
        // SAFETY: the table is not null, so it is the one of ONNX Runtime.
        let calls = unsafe { Calls::read(table) };
        let mut runner = Self { calls, env: null_mut(), _library: library };
        let mut env = null_mut();
        // SAFETY: the name ends with a zero and is copied, and there is room for the answer.
        runner.check(unsafe { (runner.calls.create_env)(WARNINGS, c"OddSnap".as_ptr(), &mut env) })?;
        runner.env = env;
        Ok(runner)
    }

    fn check(&self, status: Status) -> Result<()> {
        if status.is_null() {
            return Ok(());
        }
        let status = Held(status, self.calls.release_status);
        // SAFETY: the status is an error, whose text ends with a zero and is there until it is given back.
        let text = unsafe { CStr::from_ptr((self.calls.error_message)(status.0)) };
        Err(Error::new(text.to_string_lossy()))
    }

    /// Something that a call makes, given back with `release`.
    fn make(&self, release: Release, call: impl FnOnce(*mut Any) -> Status) -> Result<Held> {
        let mut made = null_mut();
        self.check(call(&mut made))?;
        Ok(Held(made, release))
    }

    /// Shows a square picture with three colors to a model, and gives its first answer.
    pub fn run(&self, model: &Path, mut picture: Vec<f32>, size: usize) -> Result<Answer> {
        assert_eq!(picture.len(), size * size * 3);
        let calls = &self.calls;
        let file = file_name(model);
        // SAFETY: the environment is there for as long as `self`, the name ends with a zero, and no options are allowed.
        let session = self.make(calls.release_session, |to| unsafe { (calls.create_session)(self.env, file.as_ptr().cast(), null(), to) })?;

        let mut allocator = null_mut();
        // SAFETY: there is room for the answer. This allocator belongs to the library.
        self.check(unsafe { (calls.default_allocator)(&mut allocator) })?;
        let name = |call: unsafe extern "system" fn(Any, usize, Any, *mut *mut c_char) -> Status| -> Result<_> {
            let mut name = null_mut();
            // SAFETY: the session is there, and there is room for the answer. A model without a first one gives an error.
            self.check(unsafe { call(session.0, 0, allocator, &mut name) })?;
            // SAFETY: the name ends with a zero.
            let copy = unsafe { CStr::from_ptr(name) }.to_owned();
            // SAFETY: the name came from this allocator and is not used any more.
            self.check(unsafe { (calls.free)(allocator, name.cast()) })?;
            Ok(copy)
        };
        let (input_name, output_name) = (name(calls.input_name)?, name(calls.output_name)?);

        // SAFETY: there is room for the answer.
        let memory = self.make(calls.release_memory, |to| unsafe { (calls.create_cpu_memory)(ARENA, 0, to) })?;
        let shape = [1, 3, size as i64, size as i64];
        let (data, bytes) = (picture.as_mut_ptr().cast(), std::mem::size_of_val(&picture[..]));
        // SAFETY: the shape has as many numbers as the picture, which stays where it is until after the input is gone.
        let input = self.make(calls.release_value, |to| unsafe { (calls.create_tensor)(memory.0, data, bytes, shape.as_ptr(), shape.len(), FLOAT, to) })?;

        // SAFETY: there is one input and one output, each with its name.
        let output = self.make(calls.release_value, |to| unsafe {
            (calls.run)(session.0, null(), &input_name.as_ptr(), &input.0, 1, &output_name.as_ptr(), 1, to)
        })?;
        self.read(&output)
    }

    fn read(&self, output: &Held) -> Result<Answer> {
        let calls = &self.calls;
        let strange = || Error::new("The sticker model gave an answer that is no mask.");
        // SAFETY: the output is there, and there is room for the answer.
        let shape = self.make(calls.release_shape, |to| unsafe { (calls.tensor_shape)(output.0, to) })?;
        let (mut kind, mut count) = (0, 0);
        // SAFETY: the shape is there, and there is room for the answers.
        self.check(unsafe { (calls.element_type)(shape.0, &mut kind) })?;
        // SAFETY: as above.
        self.check(unsafe { (calls.dimension_count)(shape.0, &mut count) })?;
        let mut sizes = vec![0i64; count];
        // SAFETY: there is room for as many numbers as it is told.
        self.check(unsafe { (calls.dimensions)(shape.0, sizes.as_mut_ptr(), count) })?;
        if kind != FLOAT || count < 2 || sizes.iter().any(|size| *size < 1) {
            return Err(strange());
        }
        let sizes = sizes.into_iter().map(|size| usize::try_from(size).map_err(|_| strange())).collect::<Result<Vec<_>>>()?;
        let (height, width) = (sizes[count - 2], sizes[count - 1]);
        let mut data = null_mut();
        // SAFETY: the output is there, and there is room for the answer.
        self.check(unsafe { (calls.tensor_data)(output.0, &mut data) })?;
        // One picture, its first layer: how much each pixel belongs to the subject.
        // SAFETY: the numbers are floats, and no size is zero, so there is at least one whole layer of them.
        let values = unsafe { std::slice::from_raw_parts(data.cast::<f32>(), width * height) }.to_vec();
        Ok(Answer { values, width, height })
    }
}

#[cfg(windows)]
fn file_name(path: &Path) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain([0]).collect()
}

#[cfg(not(windows))]
fn file_name(path: &Path) -> Vec<u8> {
    [std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()), &[0]].concat()
}
