//! Finds who talked when. To swap this model, rewrite `find_turns` only.

use crate::onnx;
use crate::settings::Settings;
use crate::types::{Turn, SAMPLE_RATE};
use anyhow::Result;
use parakeet_rs::sortformer::{DiarizationConfig, Sortformer};

const SAMPLES_AT_ONCE: usize = 30 * SAMPLE_RATE;
const SAMPLES_PER_FRAME: usize = SAMPLE_RATE * 8 / 100;

/**
 * Runs Nemotron on one track. Speakers come out as "Speaker 1", "Speaker 2"...
 *
 * The sound is given in small parts, because the model needs a lot of memory
 * for a long meeting. It looks a few frames ahead, so silence is added at the
 * end or the last words could be missed.
 */
pub fn find_turns(samples: &[f32], settings: &Settings) -> Result<Vec<Turn>> {
    if samples.len() < SAMPLE_RATE || samples.iter().all(|sample| *sample == 0.0) {
        return Ok(Vec::new());
    }
    let mut model = Sortformer::with_config(
        settings.installed_model("nemotron3_diar_v3.onnx")?,
        Some(onnx::config(settings)?),
        DiarizationConfig::default(),
    )?;
    let mut segments = Vec::new();
    for part in samples.chunks(SAMPLES_AT_ONCE) {
        segments.extend(model.feed(part)?);
    }
    segments.extend(model.feed(&vec![0.0; model.right_context * SAMPLES_PER_FRAME])?);
    segments.extend(model.flush()?);
    Ok(segments
        .into_iter()
        .map(|segment| Turn {
            speaker: format!("Speaker {}", segment.speaker_id + 1),
            track: 0,
            start: segment.start as f64 / SAMPLE_RATE as f64,
            end: segment.end as f64 / SAMPLE_RATE as f64,
        })
        .collect())
}
