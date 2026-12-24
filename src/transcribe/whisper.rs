//! OpenAI Whisper, run by the whisper.cpp program in the tools folder.

use super::STOP;
use crate::settings::{Settings, MISSING_FILE};
use crate::words;
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::time::Duration;

const FOLDER_START: &str = "willy-notes-";
const CLIPS_PER_RUN: usize = 100;
const DOUBT_BELOW: f64 = 0.4;

/**
 * Writes the clips to a temporary folder and reads Whisper's answers back.
 */
pub fn transcribe(clips: &[Vec<f32>], settings: &Settings, on_progress: &dyn Fn(usize)) -> Result<Vec<String>> {
    let folder = std::env::temp_dir().join(format!("{FOLDER_START}{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let result = transcribe_in(&folder, clips, settings, on_progress);
    std::fs::remove_dir_all(&folder).ok();
    result
}

/**
 * Deletes the voices that stayed in the temporary folder after a crash.
 */
pub fn delete_leftovers() {
    for file in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.strip_prefix(FOLDER_START).is_some_and(|process| process.parse::<u32>().is_ok()) {
            std::fs::remove_dir_all(file.path()).ok();
        }
    }
}

/**
 * Does the work of `transcribe` inside a folder that is deleted afterwards.
 */
fn transcribe_in(
    folder: &Path,
    clips: &[Vec<f32>],
    settings: &Settings,
    on_progress: &dyn Fn(usize),
) -> Result<Vec<String>> {
    let mut texts = Vec::new();
    for group in clips.chunks(CLIPS_PER_RUN) {
        let mut wav_paths = Vec::new();
        for clip in group {
            let path = folder.join(format!("{}.wav", texts.len() + wav_paths.len()));
            std::fs::write(&path, super::wav_bytes(clip)?)?;
            wav_paths.push(path);
        }
        let finished_before = texts.len();
        let report = |count: usize| on_progress(finished_before + count);
        run_program(&wav_paths, &folder.join("log.txt"), settings, &report)?;
        for path in &wav_paths {
            let bytes = std::fs::read(json_path(path))?;
            let answer: Value = serde_json::from_str(&String::from_utf8_lossy(&bytes))?;
            texts.push(read_text(&answer));
        }
    }
    Ok(texts)
}

/**
 * Runs Whisper once on a group of WAV files. Each gets a JSON file beside it.
 */
fn run_program(
    wav_paths: &[PathBuf],
    log_path: &Path,
    settings: &Settings,
    on_progress: &dyn Fn(usize),
) -> Result<()> {
    let model = settings.installed_model(&settings.whisper_model)?;
    let models_folder = model.parent().context(MISSING_FILE)?;
    let mut command = settings.tool("whisper/bin/Release/whisper-cli.exe");
    command.current_dir(models_folder).arg("-m").arg(&settings.whisper_model);
    command.args(["-l", &settings.language, "--prompt", &for_old_encoding(&words::prompt(settings)), "-ojf", "-ml", "1", "-sow"]);
    for path in wav_paths {
        command.arg("-f").arg(path);
    }
    let mut process = command
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(log_path)?)
        .spawn()
        .context(MISSING_FILE)?;
    let status = loop {
        if let Some(status) = process.try_wait()? {
            break status;
        }
        if STOP.load(Ordering::Relaxed) {
            process.kill()?;
            process.wait()?;
            bail!("stopped");
        }
        on_progress(wav_paths.iter().filter(|path| json_path(path).exists()).count());
        std::thread::sleep(Duration::from_millis(300));
    };
    if !status.success() || !wav_paths.iter().all(|path| json_path(path).exists()) {
        let log = std::fs::read(log_path)?;
        let log = String::from_utf8_lossy(&log);
        let reason = log.lines().find(|line| line.contains("error")).or(log.lines().last());
        bail!("Whisper failed: {}", reason.unwrap_or("no message"));
    }
    Ok(())
}

/**
 * Keeps accents alive on the way to Whisper.
 *
 * Whisper expects UTF-8 but Windows hands it text in the older 1252 encoding.
 * Reading our UTF-8 bytes as 1252 first makes the two mistakes cancel out.
 */
fn for_old_encoding(text: &str) -> String {
    encoding_rs::WINDOWS_1252.decode_without_bom_handling(text.as_bytes()).0.into_owned()
}

/**
 * Whisper writes `3.wav.json` for `3.wav`.
 */
fn json_path(wav_path: &Path) -> PathBuf {
    wav_path.with_extension("wav.json")
}

/**
 * Joins Whisper's words and puts `[?]` after the ones it doubted.
 *
 * Whisper gives one segment per word. A word is doubtful when any of its
 * pieces is. Pieces without letters (commas, `[_BEG_]` marks) do not count.
 */
fn read_text(answer: &Value) -> String {
    let mut words: Vec<String> = Vec::new();
    for segment in answer["transcription"].as_array().into_iter().flatten() {
        let word = segment["text"].as_str().unwrap_or_default().trim();
        let doubtful = segment["tokens"].as_array().into_iter().flatten().any(|piece| {
            let text = piece["text"].as_str().unwrap_or_default();
            let is_speech = text.chars().any(char::is_alphanumeric) && !text.starts_with("[_");
            is_speech && piece["p"].as_f64().unwrap_or(1.0) < DOUBT_BELOW
        });
        if !word.is_empty() {
            words.push(if doubtful { format!("{word} [?]") } else { word.to_string() });
        }
    }
    remove_ghost_subtitles(words.join(" "))
}

/**
 * Whisper learned from TV and invents these credit lines when it hears noise.
 */
pub fn remove_ghost_subtitles(mut text: String) -> String {
    if let Some(start) = text.find("Sous-titrage") {
        if ["Radio-Canada", "ST' 501"].iter().any(|studio| text[start..].contains(studio)) {
            text.truncate(start);
        }
    }
    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /**
     * Only the shaky word gets the mark, even when it is made of two pieces.
     */
    #[test]
    fn a_word_with_one_uncertain_piece_is_marked_and_the_others_are_not() {
        let answer = json!({"transcription": [
            {"text": "", "tokens": [{"text": "[_BEG_]", "p": 0.1}]},
            {"text": " a", "tokens": [{"text": " a", "p": 0.9}]},
            {"text": " risk", "tokens": [{"text": " ri", "p": 0.9}, {"text": "sk", "p": 0.2}]},
            {"text": " condition", "tokens": [{"text": " condition", "p": 0.95}]}
        ]});
        assert_eq!(read_text(&answer), "a risk [?] condition");
    }

    /**
     * The invented credit goes away, the real words before it stay.
     */
    #[test]
    fn invented_tv_credits_are_removed_but_real_words_stay() {
        let text = remove_ghost_subtitles("Ok bye. Sous-titrage [?] Société Radio-Canada".into());
        assert_eq!(text, "Ok bye.");
        assert_eq!(remove_ghost_subtitles("Sous-titrage ST' 501".into()), "");
        assert_eq!(remove_ghost_subtitles("Le Sous-titrage bug".into()), "Le Sous-titrage bug");
    }

    /**
     * What Windows turns back into bytes must be the original UTF-8.
     */
    #[test]
    fn accents_survive_the_trip_through_the_old_windows_encoding() {
        let sent = for_old_encoding("pushé à Noël, ÉTÉ");
        let (received, _, _) = encoding_rs::WINDOWS_1252.encode(&sent);
        assert_eq!(received.as_ref(), "pushé à Noël, ÉTÉ".as_bytes());
    }
}
