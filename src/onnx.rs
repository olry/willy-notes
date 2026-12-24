//! Starts the library that finds who talks when, on the processor.

use anyhow::{anyhow, Context, Result};
use parakeet_rs::ExecutionConfig;
use std::sync::Mutex;

/**
 * Gives the settings the speaker model needs.
 *
 * The library can only start once per program, so the first start is shared.
 */
pub fn config() -> Result<ExecutionConfig> {
    static SHARED: Mutex<Option<ExecutionConfig>> = Mutex::new(None);
    let mut shared = SHARED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if shared.is_none() {
        let environment = parakeet_rs::ort::init().build().map_err(|error| anyhow!("{error}"))?;
        *shared = Some(ExecutionConfig::new().with_environment(environment));
    }
    shared.clone().context("the speech library did not start")
}
