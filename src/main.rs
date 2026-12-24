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

use anyhow::{anyhow, bail, Result};
use settings::Settings;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use winsafe::prelude::Handle;
use winsafe::{co, HWND};

const DELETE_ON_CLOSE: u32 = 0x0400_0000;
const ALREADY_IN_USE: i32 = 32;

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
    let _only_one = hold(&std::env::temp_dir().join("willy-notes.lock"))?;
    transcribe::delete_leftovers();
    window::open(Settings::load()?).map_err(|error| anyhow!("{error}"))
}

/**
 * Refuses to open the app twice, both would save the settings and use the shortcut.
 *
 * Nobody else can open the file while the first app holds it. Windows deletes
 * it when that app ends, even after a crash.
 */
fn hold(file: &Path) -> Result<Option<File>> {
    match File::options().write(true).create(true).share_mode(0).custom_flags(DELETE_ON_CLOSE).open(file) {
        Err(error) if error.raw_os_error() == Some(ALREADY_IN_USE) => {
            bail!("Willy Notes is already open. Look for it in the taskbar.")
        }
        file => Ok(file.ok()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * After the first one closes, the app can be opened again.
     */
    #[test]
    fn the_app_opens_only_once_at_a_time() {
        let file = std::env::temp_dir().join("willy-notes-lock-test");
        let first = hold(&file).unwrap();
        assert!(first.is_some());
        assert!(hold(&file).is_err());
        drop(first);
        assert!(!file.exists());
        assert!(hold(&file).unwrap().is_some());
    }
}
