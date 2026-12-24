//! Turns sound into words.
//!
//! To add a model of transcribe.cpp: put its file in the models folder and add
//! one line to `transcribe` and one to `is_installed`. For anything else, write one file like server.rs.

mod engine;
mod server;
mod whisper;

pub use server::is_this_pc;

use crate::settings::{has_nvidia_card, Settings};
use crate::types::SAMPLE_RATE;
use anyhow::{bail, Result};
use std::io::Cursor;
use std::sync::atomic::AtomicBool;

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
        "server" => server::transcribe(clips, settings, on_progress),
        other => bail!("settings.toml: unknown transcriber \"{other}\", use cohere, parakeet, whisper or server"),
    }
}

/**
 * Whether this PC has what a model needs. Your own server needs nothing here.
 */
pub fn is_installed(transcriber: &str, settings: &Settings) -> bool {
    match transcriber {
        "cohere" => settings.model(COHERE).is_file(),
        "parakeet" => settings.model(PARAKEET).is_file(),
        "whisper" => has_nvidia_card() && settings.model(&settings.whisper_model).is_file(),
        _ => true,
    }
}

/**
 * Whether a model can be told the meeting type and the names.
 */
pub fn uses_words(transcriber: &str) -> bool {
    ["whisper", "server"].contains(&transcriber)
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
