//! Finds who talked when. To swap this model, rewrite `find_turns` only.

use crate::onnx;
use crate::settings::Settings;
use crate::types::{Turn, SAMPLE_RATE};
use anyhow::Result;
use parakeet_rs::sortformer::{DiarizationConfig, Sortformer};

/**
 * Runs Nemotron on one track. Speakers come out as "Speaker 1", "Speaker 2"...
 */
pub fn find_turns(samples: &[f32], settings: &Settings) -> Result<Vec<Turn>> {
    if samples.len() < SAMPLE_RATE {
        return Ok(Vec::new());
    }
    let mut model = Sortformer::with_config(
        settings.model("nemotron3_diar_v3.onnx"),
        Some(onnx::config(settings)?),
        DiarizationConfig::default(),
    )?;
    let segments = model.diarize(samples.to_vec(), SAMPLE_RATE as u32, 1)?;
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
