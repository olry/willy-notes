//! Willy Notes: sound in, full transcript out, everything on this computer.
//!
//! Opens the window, or transcribes one file when given a path.

#![windows_subsystem = "windows"]

mod app;
mod clipboard;
mod dialog;
mod devices;
mod diarize;
mod hud;
mod import;
mod meetings;
mod merge;
mod onnx;
mod output;
mod pipeline;
mod record;
mod server_key;
mod settings;
mod transcribe;
mod types;
mod window;
mod words;

use anyhow::{anyhow, Result};
use settings::Settings;
use std::path::Path;
use winsafe::prelude::Handle;
use winsafe::{co, HWND};

/**
 * Chooses between the window and the command line.
 */
fn main() -> Result<()> {
    match std::env::args().nth(1) {
        Some(path) => transcribe_file(Path::new(&path)),
        None => {
            if let Err(error) = open_window() {
                HWND::NULL.MessageBox(&format!("{error:#}"), "Willy Notes", co::MB::ICONERROR)?;
            }
            Ok(())
        }
    }
}

/**
 * Shows the settings page until it is closed.
 */
fn open_window() -> Result<()> {
    window::open(Settings::load()?).map_err(|error| anyhow!("{error}"))
}

/**
 * Prints the transcript of one recording.
 */
fn transcribe_file(path: &Path) -> Result<()> {
    let settings = Settings::load()?;
    let path = &import::whole_meeting(path);
    let lines = pipeline::run(path, &settings, &|message| eprintln!("{message}"))?;
    let title = meetings::title(path);
    print!("{}", output::to_text(&title, &lines));
    Ok(())
}
