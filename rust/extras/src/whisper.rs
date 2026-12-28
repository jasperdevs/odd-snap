//! Whisper, which turns speech into text. It is the library that the C# app uses too (whisper.cpp, from the package
//! Whisper.net.Runtime 1.9.1), and only the few calls that this takes are here.

use crate::{other, Result};
use libloading::Library;
use oddsnap_recording::captions::Caption;
use oddsnap_recording::speech::{Listener, LINE};
use oddsnap_recording::{Error as Problem, Result as Heard};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

type Any = *mut c_void;

/// `whisper_context_params` of the header.
#[repr(C)]
#[derive(Clone, Copy)]
struct ContextParams {
    use_gpu: bool,
    flash_attention: bool,
    gpu_device: i32,
    dtw_token_timestamps: bool,
    dtw_heads_preset: i32,
    dtw_top: i32,
    dtw_heads: [usize; 2],
    dtw_memory: usize,
}

/// `whisper_full_params` of the header. It is given by value, so all of it has to be right.
#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    strategy: i32,
    threads: i32,
    max_text_context: i32,
    offset_ms: i32,
    duration_ms: i32,
    translate: bool,
    no_context: bool,
    no_timestamps: bool,
    single_segment: bool,
    print_special: bool,
    print_progress: bool,
    print_realtime: bool,
    print_timestamps: bool,
    token_timestamps: bool,
    timestamp_threshold: f32,
    timestamp_sum_threshold: f32,
    max_length: i32,
    split_on_word: bool,
    max_tokens: i32,
    debug_mode: bool,
    audio_context: i32,
    find_speaker_turns: bool,
    suppress_regex: *const c_char,
    initial_prompt: *const c_char,
    carry_initial_prompt: bool,
    prompt_tokens: *const i32,
    prompt_token_count: i32,
    language: *const c_char,
    detect_language: bool,
    suppress_blank: bool,
    suppress_non_speech: bool,
    temperature: f32,
    max_initial_timestamp: f32,
    length_penalty: f32,
    temperature_step: f32,
    entropy_threshold: f32,
    probability_threshold: f32,
    no_speech_threshold: f32,
    greedy_best_of: i32,
    beam_size: i32,
    beam_patience: f32,
    on_segment: [Any; 2],
    on_progress: Option<unsafe extern "C" fn(Any, Any, i32, Any)>,
    on_progress_data: Any,
    on_encoder: [Any; 2],
    on_abort: Option<unsafe extern "C" fn(Any) -> bool>,
    on_abort_data: Any,
    on_logits: [Any; 2],
    grammar: *const c_void,
    grammar_rules: usize,
    grammar_start: usize,
    grammar_penalty: f32,
    vad: bool,
    vad_model: *const c_char,
    vad_params: [u32; 6],
}

const GREEDY: i32 = 0;

macro_rules! calls {
    ($($name:ident $symbol:literal $call:ty;)*) => {
        struct Calls { $($name: $call,)* }

        impl Calls {
            /// SAFETY: `library` must be Whisper of the version above, and stay loaded for as long as these are used.
            unsafe fn read(library: &Library) -> std::result::Result<Self, libloading::Error> {
                // SAFETY: each has the type that the header gives it.
                unsafe { Ok(Self { $($name: *library.get::<$call>($symbol)?,)* }) }
            }
        }
    };
}

calls! {
    set_log b"whisper_log_set\0" unsafe extern "C" fn(Option<unsafe extern "C" fn(i32, *const c_char, Any)>, Any);
    context_params b"whisper_context_default_params_by_ref\0" unsafe extern "C" fn() -> *mut ContextParams;
    free_context_params b"whisper_free_context_params\0" unsafe extern "C" fn(*mut ContextParams);
    open b"whisper_init_from_file_with_params_no_state\0" unsafe extern "C" fn(*const c_char, ContextParams) -> Any;
    free b"whisper_free\0" unsafe extern "C" fn(Any);
    new_state b"whisper_init_state\0" unsafe extern "C" fn(Any) -> Any;
    free_state b"whisper_free_state\0" unsafe extern "C" fn(Any);
    params b"whisper_full_default_params_by_ref\0" unsafe extern "C" fn(i32) -> *mut Params;
    free_params b"whisper_free_params\0" unsafe extern "C" fn(*mut Params);
    run b"whisper_full_with_state\0" unsafe extern "C" fn(Any, Any, Params, *const f32, i32) -> i32;
    count b"whisper_full_n_segments_from_state\0" unsafe extern "C" fn(Any) -> i32;
    start b"whisper_full_get_segment_t0_from_state\0" unsafe extern "C" fn(Any, i32) -> i64;
    end b"whisper_full_get_segment_t1_from_state\0" unsafe extern "C" fn(Any, i32) -> i64;
    text b"whisper_full_get_segment_text_from_state\0" unsafe extern "C" fn(Any, i32) -> *const c_char;
}

/// The loaded library. It stays loaded until the app ends, because it has threads that go on after a call.
pub struct Whisper {
    calls: Calls,
}

unsafe extern "C" fn say_nothing(_: i32, _: *const c_char, _: Any) {}

struct Watch<'a> {
    progress: &'a mut dyn FnMut(f64),
}

unsafe extern "C" fn tell_progress(_: Any, _: Any, percent: i32, watch: Any) {
    // SAFETY: `watch` is the one that `listen` gave, which waits until this is over. It is told by one thread at a time.
    let watch = unsafe { &mut *watch.cast::<Watch>() };
    (watch.progress)(f64::from(percent.clamp(0, 100)) / 100.0);
}

unsafe extern "C" fn is_unwanted(cancel: Any) -> bool {
    // SAFETY: it is the one that `listen` got, which waits until this is over.
    unsafe { &*cancel.cast::<AtomicBool>() }.load(Ordering::Relaxed)
}

/// Something of the library that has to be given back.
struct Held(Any, unsafe extern "C" fn(Any));

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: it came from the library, and is given back once.
        unsafe { (self.1)(self.0) }
    }
}

/// What Whisper needs from the folder it is in, each after what it needs itself. Not every system has all of them.
#[cfg(any(test, not(windows)))]
fn needed(whisper: &Path) -> Vec<PathBuf> {
    let ending = whisper.extension().unwrap_or_default().to_string_lossy();
    let all = ["base-", "cpu-", "blas-", "metal-", ""].map(|part| whisper.with_file_name(format!("libggml-{part}whisper.{ending}")));
    all.into_iter().filter(|path| path.is_file()).collect()
}

impl Whisper {
    /// `app` is the folder of the program. The library is in there or where its package puts it.
    pub fn find(app: &Path) -> Option<PathBuf> {
        let name = if cfg!(windows) { "whisper.dll" } else if cfg!(target_os = "macos") { "libwhisper.dylib" } else { "libwhisper.so" };
        let system = if cfg!(windows) { "win" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };
        let processor = if cfg!(target_arch = "aarch64") { "arm64" } else if cfg!(target_arch = "x86") { "x86" } else { "x64" };
        [app.join("runtimes").join(format!("{system}-{processor}")), app.to_owned()].into_iter().map(|folder| folder.join(name)).find(|path| path.is_file())
    }

    /// Takes the other libraries that Whisper has next to it.
    pub fn load(path: &Path) -> Result<Self> {
        // Those for Linux and macOS look for each other in a folder of the computer where they were built. One that is
        // loaded already is taken instead, whichever folder it came from.
        #[cfg(not(windows))]
        let others = {
            // SAFETY: as below. They only set themselves up too.
            let load = |path: &PathBuf| unsafe { Library::new(path) }.map_err(|error| other(error.to_string()));
            needed(path).iter().map(load).collect::<Result<Vec<_>>>()?
        };
        // SAFETY: this is Whisper, whose start does nothing but set it up.
        #[cfg(windows)]
        let library = unsafe {
            use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};
            Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH).map(Into::into)
        };
        #[cfg(not(windows))]
        // SAFETY: as above.
        let library = unsafe { Library::new(path) };
        let library: Library = library.map_err(|error| other(error.to_string()))?;
        // SAFETY: as above, and it is never unloaded once this works.
        let calls = unsafe { Calls::read(&library) }.map_err(|error| other(error.to_string()))?;
        // SAFETY: the function does nothing.
        unsafe { (calls.set_log)(Some(say_nothing), std::ptr::null_mut()) };
        std::mem::forget(library);
        #[cfg(not(windows))]
        std::mem::forget(others);
        Ok(Self { calls })
    }

    fn params(&self) -> Params {
        // SAFETY: it gives a copy of its own, which is freed after it was read.
        unsafe {
            let usual = (self.calls.params)(GREEDY);
            let params = *usual;
            (self.calls.free_params)(usual);
            params
        }
    }
}

impl Listener for Whisper {
    fn listen(&mut self, model: &Path, samples: &[f32], progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Heard<Vec<Caption>> {
        let calls = &self.calls;
        let problem = |text: &str| Problem::new(text);
        let path = CString::new(model.to_string_lossy().as_bytes()).map_err(|_| problem("The path of the speech model can't be used."))?;
        let length = i32::try_from(samples.len()).map_err(|_| Problem::TooLong)?;
        // SAFETY: the path ends with a zero. The numbers are a copy of its own, freed after they were read.
        let context = unsafe {
            let usual = (calls.context_params)();
            let mut params = *usual;
            (calls.free_context_params)(usual);
            params.flash_attention = false;
            (calls.open)(path.as_ptr(), params)
        };
        if context.is_null() {
            return Err(problem("The speech model could not be opened."));
        }
        let context = Held(context, calls.free);
        // SAFETY: the model is open, and is closed after this.
        let state = unsafe { (calls.new_state)(context.0) };
        if state.is_null() {
            return Err(problem("The speech model could not be started."));
        }
        let state = Held(state, calls.free_state);

        let threads = std::thread::available_parallelism().map_or(1, |all| all.get() / 2).clamp(1, 8);
        let mut watch = Watch { progress };
        let params = Params {
            threads: threads as i32,
            language: c"auto".as_ptr(),
            token_timestamps: true,
            max_length: LINE as i32,
            split_on_word: true,
            print_progress: false,
            print_realtime: false,
            print_timestamps: false,
            on_progress: Some(tell_progress),
            on_progress_data: (&raw mut watch).cast(),
            on_abort: Some(is_unwanted),
            on_abort_data: (&raw const *cancel).cast_mut().cast(),
            ..self.params()
        };
        // SAFETY: the model, the samples and what the functions get all live until it returns.
        let code = unsafe { (calls.run)(context.0, state.0, params, samples.as_ptr(), length) };
        if cancel.load(Ordering::Relaxed) {
            return Err(Problem::Cancelled);
        }
        if code != 0 {
            return Err(problem(&format!("Whisper failed with error {code}.")));
        }
        // In hundredths of a second.
        let time = |time: i64| Duration::from_millis(u64::try_from(time).unwrap_or(0) * 10);
        // SAFETY: there are this many, and each has a text that ends with a zero and stays until the state is freed.
        let read = |i| unsafe {
            let text = CStr::from_ptr((calls.text)(state.0, i)).to_string_lossy().into_owned();
            Caption { from: time((calls.start)(state.0, i)), to: time((calls.end)(state.0, i)), text }
        };
        // SAFETY: only needs the state.
        Ok((0..unsafe { (calls.count)(state.0) }).map(read).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny_whisper, Folder};

    /// From the package of the C# app, when it was built on this computer. Nothing is downloaded.
    fn library() -> Option<PathBuf> {
        let home = std::env::var_os("USERPROFILE")?;
        let build = Path::new(&home).join(r".nuget\packages\whisper.net.runtime\1.9.1\build");
        let processor = if cfg!(target_arch = "aarch64") { "win-arm64" } else if cfg!(target_arch = "x86") { "win-x86" } else { "win-x64" };
        let path = build.join(processor).join("whisper.dll");
        if !path.is_file() {
            eprintln!("Whisper is not on this computer: not tested");
        }
        path.is_file().then_some(path)
    }

    #[test]
    fn what_whisper_needs_is_loaded_before_it() {
        let folder = Folder::new();
        for name in ["libwhisper.so", "libggml-whisper.so", "libggml-cpu-whisper.so", "libggml-base-whisper.so", "libggml-base-whisper.dylib"] {
            folder.write(name, b"");
        }
        assert_eq!(needed(&folder.path("libwhisper.so")), ["base-", "cpu-", ""].map(|part| folder.path(&format!("libggml-{part}whisper.so"))));
    }

    /// Looks into the package for the other systems, when it is on this computer.
    #[test]
    fn nothing_in_the_package_is_forgotten() {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else { return };
        let build = Path::new(&home).join(".nuget/packages/whisper.net.runtime/1.9.1/build");
        for (system, ending) in [("linux-x64", "so"), ("linux-arm64", "so"), ("macos-x64", "dylib"), ("macos-arm64", "dylib")] {
            let Ok(files) = std::fs::read_dir(build.join(system)) else { continue };
            let found = needed(&build.join(system).join(format!("libwhisper.{ending}")));
            assert_eq!(files.count(), found.len() + 1, "{system}");
        }
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn numbers_are_where_the_library_has_them() {
        // As in `WhisperFullParams` and `WhisperContextParams` of Whisper.net 1.9.1.
        use std::mem::offset_of;
        assert_eq!((size_of::<Params>(), size_of::<ContextParams>()), (304, 48));
        assert_eq!([offset_of!(Params, max_length), offset_of!(Params, language), offset_of!(Params, temperature), offset_of!(Params, on_progress)], [40, 104, 116, 176]);
        assert_eq!([offset_of!(Params, on_abort), offset_of!(Params, vad), offset_of!(Params, vad_params)], [208, 268, 280]);
        let Some(library) = library() else { return };
        let usual = Whisper::load(&library).unwrap().params();
        assert_eq!((usual.strategy, usual.max_text_context, usual.greedy_best_of, usual.beam_size), (0, 16384, 5, -1));
        assert_eq!((usual.temperature_step, usual.entropy_threshold, usual.probability_threshold, usual.no_speech_threshold), (0.2, 2.4, -1.0, 0.6));
        assert!(usual.on_progress.is_none() && usual.on_abort.is_none() && !usual.vad);
    }

    #[test]
    fn a_made_up_model_can_be_asked() {
        let Some(library) = library() else { return };
        let folder = Folder::new();
        let model = folder.path("modèle.bin");
        let mut whisper = Whisper::load(&library).unwrap();
        let samples: Vec<f32> = (0..32_000).map(|i| (i as f32 * 0.1).sin() * 0.3).collect();
        std::fs::write(&model, b"no model").unwrap();
        let go_on = AtomicBool::new(false);
        assert_eq!(whisper.listen(&model, &samples, &mut |_| (), &go_on), Err(Problem::new("The speech model could not be opened.")));

        std::fs::write(&model, tiny_whisper()).unwrap();
        let mut told = Vec::new();
        let heard = whisper.listen(&model, &samples, &mut |done| told.push(done), &go_on).unwrap();
        assert!(!heard.is_empty() && heard.iter().all(|caption| caption.to <= Duration::from_secs(30)));
        assert_eq!(told.last(), Some(&1.0));
        assert_eq!(whisper.listen(&model, &samples, &mut |_| (), &AtomicBool::new(true)), Err(Problem::Cancelled));
    }
}
