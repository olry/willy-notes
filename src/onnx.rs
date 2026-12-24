//! Starts the library that finds who talks when, on the processor.

use crate::settings::Settings;
use anyhow::{anyhow, Context, Result};
use parakeet_rs::{ort, ExecutionConfig};
use std::sync::Mutex;

/**
 * Gives the settings the speaker model needs.
 *
 * The library can only start once per program, so the first start is shared.
 * It must not send anything to Microsoft, so its telemetry is off.
 */
pub fn config(settings: &Settings) -> Result<ExecutionConfig> {
    static SHARED: Mutex<Option<ExecutionConfig>> = Mutex::new(None);
    let mut shared = SHARED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if shared.is_none() {
        let library = settings.home.join("tools/onnxruntime/onnxruntime.dll");
        let start = ort::init_from(library).map_err(|error| anyhow!("{error}"))?;
        let environment = start.with_telemetry(false).build().map_err(|error| anyhow!("{error}"))?;
        *shared = Some(ExecutionConfig::new().with_environment(environment));
    }
    shared.clone().context("the speech library did not start")
}
