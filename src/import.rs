//! Turns any audio or video file into samples the models understand.

use crate::settings::{Settings, MISSING_FILE};
use crate::types::{Track, SAMPLE_RATE};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/**
 * Loads a recording.
 *
 * A folder made by our own recorder has two tracks, any other file has one.
 */
pub fn load(path: &Path, settings: &Settings) -> Result<Vec<Track>> {
    if !path.is_dir() {
        return Ok(vec![Track { samples: decode(path, settings)?, is_me: false }]);
    }
    let microphone = decode(&path.join("mic.wav"), settings)?;
    let computer = decode(&path.join("pc.wav"), settings)?;
    Ok(vec![
        Track { samples: microphone, is_me: true },
        Track { samples: computer, is_me: false },
    ])
}

/**
 * Opening mic.wav or pc.wav from one of our recordings means the whole meeting.
 */
pub fn whole_meeting(path: &Path) -> PathBuf {
    match path.parent() {
        Some(folder)
            if (path.ends_with("mic.wav") || path.ends_with("pc.wav"))
                && folder.join("mic.wav").is_file()
                && folder.join("pc.wav").is_file() =>
        {
            folder.to_path_buf()
        }
        _ => path.to_path_buf(),
    }
}

/**
 * Asks ffmpeg for 16 kHz mono sound.
 */
fn decode(path: &Path, settings: &Settings) -> Result<Vec<f32>> {
    let output = settings
        .tool("ffmpeg.exe")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", &SAMPLE_RATE.to_string(), "-f", "f32le", "-"])
        .output()
        .context(MISSING_FILE)?;
    if !output.status.success() {
        bail!("cannot read {}. Is it an audio or video file with sound?", path.display());
    }
    Ok(output
        .stdout
        .chunks_exact(4)
        .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Someone else's mic.wav has no pc.wav beside it.
     */
    #[test]
    fn opening_one_track_of_a_recording_means_the_whole_meeting_but_a_lone_file_stays_alone() {
        let folder = std::env::temp_dir().join("willy-notes-import-test");
        std::fs::create_dir_all(&folder).unwrap();
        let (microphone, computer) = (folder.join("mic.wav"), folder.join("pc.wav"));
        std::fs::write(&microphone, "").unwrap();
        assert_eq!(whole_meeting(&microphone), microphone);
        std::fs::write(&computer, "").unwrap();
        assert_eq!(whole_meeting(&microphone), folder);
        assert_eq!(whole_meeting(&computer), folder);
        assert_eq!(whole_meeting(&folder.join("transcript.txt")), folder.join("transcript.txt"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
