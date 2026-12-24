//! Turns sound into words.
//!
//! To add a model of transcribe.cpp: put its file in the models folder and add
//! one line to `MODELS`, one to `transcribe` and one to `is_installed`. For
//! anything else, write one file like server.rs.

mod engine;
mod server;
mod whisper;

pub use server::{host, is_this_pc};
pub use whisper::delete_leftovers;

use crate::settings::Settings;
use crate::types::SAMPLE_RATE;
use anyhow::{bail, Result};
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// The name in the window, the name in settings.toml and an explanation.
pub type Model = (&'static str, &'static str, &'static str);

/// The first installed one is used when the chosen one is missing.
pub const MODELS: [Model; 4] = [
    ("Cohere", "cohere", "The best choice for most people."),
    ("Parakeet", "parakeet", "The fastest without a good graphics card, but it makes more mistakes."),
    ("Whisper", "whisper", "Slower, but it can use the meeting type and the names above."),
    ("My own server", SERVER, "A model that runs on another computer or online."),
];

pub const SERVER: &str = "server";
pub const NO_MODEL: &str =
    "No model is installed. Run the installer again and choose one, or type the address of your server in Advanced settings";
/// The Nvidia driver installs this file.
const NVIDIA_DRIVER: &str = r"C:\Windows\System32\nvcuda.dll";
const COHERE: &str = "cohere-transcribe-2.0-Q8_0.gguf";
const PARAKEET: &str = "parakeet-ultra-Q8_0.gguf";

/// Set when the window closes, so no model keeps running alone.
pub static STOP: AtomicBool = AtomicBool::new(false);

/**
 * Runs the model named in settings.toml. Gives one text per clip, in the same order.
 *
 * `on_progress` is called with the number of clips finished so far.
 */
pub fn transcribe(clips: &[Vec<f32>], settings: &Settings, on_progress: &dyn Fn(usize)) -> Result<Vec<String>> {
    match settings.transcriber.as_str() {
        "cohere" => engine::transcribe(COHERE, clips, settings, on_progress),
        "parakeet" => engine::transcribe(PARAKEET, clips, settings, on_progress),
        "whisper" => whisper::transcribe(clips, settings, on_progress),
        SERVER => server::transcribe(clips, settings, on_progress),
        other => bail!("settings.toml: unknown transcriber \"{other}\", use cohere, parakeet, whisper or server"),
    }
}

/**
 * Whether this PC has what a model needs. Whisper needs an Nvidia card, your
 * own server needs nothing here.
 */
pub fn is_installed(transcriber: &str, settings: &Settings) -> bool {
    match transcriber {
        "cohere" => settings.model(COHERE).is_file(),
        "parakeet" => settings.model(PARAKEET).is_file(),
        "whisper" => Path::new(NVIDIA_DRIVER).exists() && settings.model(&settings.whisper_model).is_file(),
        _ => true,
    }
}

/**
 * Whether a model can be told the meeting type and the names.
 */
pub fn uses_words(transcriber: &str) -> bool {
    ["whisper", SERVER].contains(&transcriber)
}

/**
 * One clip as a WAV file in memory.
 */
fn wav_bytes(clip: &[f32]) -> Result<Vec<u8>> {
    let format = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Vec::new();
    let mut file = hound::WavWriter::new(Cursor::new(&mut bytes), format)?;
    for sample in clip {
        file.write_sample((sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    file.finalize()?;
    Ok(bytes)
}
