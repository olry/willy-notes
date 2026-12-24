//! Runs Cohere and Parakeet with the transcribe.cpp library in the tools folder.
//!
//! It uses any graphics card, or the processor when there is none.

use super::STOP;
use crate::settings::Settings;
use anyhow::{anyhow, bail, Context, Result};
use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

const BEST_DEVICE: c_int = 0;
const PROCESSOR: c_int = 1;
const DONE: c_int = 0;
const STOPPED_TOO_EARLY: [c_int; 2] = [18, 19];
const LOAD_OPTIONS: c_int = 0;
const RUN_OPTIONS: c_int = 2;

/**
 * The library's `transcribe_model_load_params`, field by field.
 */
#[repr(C)]
struct LoadOptions {
    size: u64,
    device_kind: c_int,
    device: *mut c_void,
    no_mmap: bool,
    metadata_only: bool,
}

/**
 * The library's `transcribe_run_params`, field by field.
 */
#[repr(C)]
struct RunOptions {
    size: u64,
    task: c_int,
    timestamps: c_int,
    punctuation: c_int,
    number_style: c_int,
    speakers: c_int,
    language: *const c_char,
    target_language: *const c_char,
    keep_special_tags: bool,
    family: *const c_void,
    draft_length: i32,
    vocabulary: *const *const c_char,
    vocabulary_length: i32,
    prompt: *const c_char,
    prefix: *const c_char,
    transcript_style: c_int,
}

/**
 * Writes the words of every clip with a model file of the models folder.
 *
 * If the graphics card fails, for example because a game uses all its memory,
 * everything is done again on the processor.
 */
pub fn transcribe(
    model: &str,
    clips: &[Vec<f32>],
    settings: &Settings,
    on_progress: &dyn Fn(usize),
) -> Result<Vec<String>> {
    let path = settings.model(model);
    if !path.is_file() {
        bail!("model not found: {}", path.display());
    }
    let library = library(&settings.home.join("tools/transcribe"))?;
    let run_on = |device: c_int| -> Result<Vec<String>> {
        let engine = Engine::open(library, &path, device)?;
        let mut texts = Vec::new();
        for clip in clips {
            texts.push(engine.write_words(clip, &settings.language)?);
            on_progress(texts.len());
        }
        Ok(texts)
    };
    run_on(BEST_DEVICE).or_else(|error| if STOP.load(Ordering::Relaxed) { Err(error) } else { run_on(PROCESSOR) })
}

/**
 * Loads the library once. It stays loaded until the app closes.
 */
fn library(folder: &Path) -> Result<&'static Library> {
    static LOADED: Mutex<Option<&'static Library>> = Mutex::new(None);
    let mut loaded = LOADED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(library) = *loaded {
        return Ok(library);
    }
    let path = folder.join("transcribe.dll");
    let library = unsafe { Library::load_with_flags(&path, LOAD_WITH_ALTERED_SEARCH_PATH) };
    let library = library.with_context(|| format!("could not load {}", path.display()))?;
    unsafe {
        let struct_size = library.get::<extern "C" fn(c_int) -> usize>(b"transcribe_abi_struct_size\0")?;
        if struct_size(LOAD_OPTIONS) != size_of::<LoadOptions>() || struct_size(RUN_OPTIONS) != size_of::<RunOptions>() {
            bail!("tools/transcribe is another version than this app expects");
        }
        let set_log = library.get::<extern "C" fn(LogCallback, *mut c_void)>(b"transcribe_log_set\0")?;
        set_log(ignore_log, null_mut());
        let start = library.get::<extern "C" fn() -> c_int>(b"transcribe_init_backends_default\0")?;
        check(&library, start())?;
    }
    let library = Box::leak(Box::new(library));
    *loaded = Some(library);
    Ok(library)
}

type LogCallback = extern "C" fn(c_int, *const c_char, *mut c_void);

/**
 * The library's technical messages are not for the user.
 */
extern "C" fn ignore_log(_level: c_int, _message: *const c_char, _data: *mut c_void) {}

/**
 * The library asks this between words, so closing the app does not have to wait.
 */
extern "C" fn must_stop(_data: *mut c_void) -> bool {
    STOP.load(Ordering::Relaxed)
}

/**
 * Turns a status of the library into a readable error.
 */
fn check(library: &Library, status: c_int) -> Result<()> {
    if status == DONE {
        return Ok(());
    }
    let reason = unsafe {
        let describe = library.get::<extern "C" fn(c_int) -> *const c_char>(b"transcribe_status_string\0")?;
        CStr::from_ptr(describe(status)).to_string_lossy().into_owned()
    };
    Err(anyhow!("the model failed: {reason}"))
}

/**
 * A loaded model. Its memory is given back when this goes away.
 */
struct Engine {
    library: &'static Library,
    session: *mut c_void,
}

impl Engine {
    /**
     * Loads a model file on a device.
     */
    fn open(library: &'static Library, path: &Path, device_kind: c_int) -> Result<Self> {
        type Prepare = extern "C" fn(*mut LoadOptions);
        type Open = extern "C" fn(*const c_char, *const LoadOptions, *const c_void, *mut *mut c_void) -> c_int;
        type SetStop = extern "C" fn(*mut c_void, extern "C" fn(*mut c_void) -> bool, *mut c_void);
        let path = CString::new(path.to_string_lossy().as_bytes())?;
        let mut session = null_mut();
        unsafe {
            let mut options: LoadOptions = std::mem::zeroed();
            library.get::<Prepare>(b"transcribe_model_load_params_init\0")?(&mut options);
            options.device_kind = device_kind;
            let open = library.get::<Open>(b"transcribe_open\0")?;
            check(library, open(path.as_ptr(), &options, null_mut(), &mut session))?;
            library.get::<SetStop>(b"transcribe_set_abort_callback\0")?(session, must_stop, null_mut());
        }
        Ok(Self { library, session })
    }

    /**
     * Writes the words of one clip. When the model gave up before the end, the
     * text finishes with `[?]`.
     */
    fn write_words(&self, clip: &[f32], language: &str) -> Result<String> {
        type Prepare = extern "C" fn(*mut RunOptions);
        type Run = extern "C" fn(*mut c_void, *const f32, c_int, *const RunOptions) -> c_int;
        type ReadText = extern "C" fn(*const c_void) -> *const c_char;
        let language = CString::new(language)?;
        unsafe {
            let mut options: RunOptions = std::mem::zeroed();
            self.library.get::<Prepare>(b"transcribe_run_params_init\0")?(&mut options);
            options.language = language.as_ptr();
            let run = self.library.get::<Run>(b"transcribe_run\0")?;
            let status = run(self.session, clip.as_ptr(), clip.len() as c_int, &options);
            let is_cut = STOPPED_TOO_EARLY.contains(&status);
            if !is_cut {
                check(self.library, status)?;
            }
            let read_text = self.library.get::<ReadText>(b"transcribe_full_text\0")?;
            let text = CStr::from_ptr(read_text(self.session)).to_string_lossy();
            Ok(if is_cut { format!("{} [?]", text.trim()) } else { text.trim().to_string() })
        }
    }
}

impl Drop for Engine {
    /**
     * Frees the model.
     */
    fn drop(&mut self) {
        type Close = extern "C" fn(*mut c_void);
        if let Ok(close) = unsafe { self.library.get::<Close>(b"transcribe_session_free\0") } {
            close(self.session);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Uses the real models, on the graphics card and on the processor.
     */
    #[test]
    #[ignore]
    fn both_models_stay_quiet_on_silence_and_both_devices_work() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR"));
        let library = library(&home.join("tools/transcribe")).unwrap();
        for model in [super::super::COHERE, super::super::PARAKEET] {
            for device in [BEST_DEVICE, PROCESSOR] {
                let engine = Engine::open(library, &home.join("models").join(model), device).unwrap();
                assert_eq!(engine.write_words(&vec![0.0; 32_000], "fr").unwrap(), "");
            }
        }
    }
}
