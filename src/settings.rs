//! Reads and writes settings.toml and finds the app's folders.

use crate::transcribe;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000;
const NVIDIA_DRIVER: &str = r"C:\Windows\System32\nvcuda.dll";

/**
 * Everything that can change without touching the code.
 *
 * An empty device means automatic, an empty folder means Documents.
 */
#[derive(Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub microphone: String,
    pub computer_sound: String,
    pub language: String,
    pub meeting_type: String,
    pub names: String,
    pub transcriber: String,
    pub server_address: String,
    pub server_model: String,
    pub save_to: String,
    pub whisper_model: String,
    pub example: String,
    #[serde(skip)]
    pub home: PathBuf,
}

impl Settings {
    /**
     * Loads settings.toml from the app folder. When the chosen model is not
     * installed, the first installed one takes its place.
     */
    pub fn load() -> Result<Self> {
        let home = find_home()?;
        let text = std::fs::read_to_string(home.join("settings.toml"))?;
        let mut settings: Settings =
            toml::from_str(&text).context("settings.toml has a mistake in it")?;
        settings.home = home;
        if !transcribe::is_installed(&settings.transcriber, &settings) {
            let mut models = ["cohere", "parakeet", "whisper", "server"].into_iter();
            settings.transcriber = models.find(|name| transcribe::is_installed(name, &settings)).unwrap_or_default().into();
        }
        Ok(settings)
    }

    /**
     * Writes settings.toml again.
     *
     * The new file replaces the old one in one move, so a crash cannot leave
     * half a file.
     */
    pub fn save(&self) -> Result<()> {
        let unfinished = self.home.join("settings.toml.new");
        std::fs::write(&unfinished, toml::to_string(self)?)?;
        Ok(std::fs::rename(unfinished, self.home.join("settings.toml"))?)
    }

    /**
     * Gives the path of a file in the models folder.
     */
    pub fn model(&self, name: &str) -> PathBuf {
        self.home.join("models").join(name)
    }

    /**
     * Prepares a program of the tools folder, without a console window.
     */
    pub fn tool(&self, name: &str) -> Command {
        let mut command = Command::new(self.home.join("tools").join(name));
        command.creation_flags(NO_WINDOW);
        command
    }
}

/**
 * Whether this PC can run Whisper. The Nvidia driver installs this file.
 */
pub fn has_nvidia_card() -> bool {
    Path::new(NVIDIA_DRIVER).exists()
}

/**
 * Looks for settings.toml next to the program, then in the folders above it.
 */
fn find_home() -> Result<PathBuf> {
    let program = std::env::current_exe()?;
    program
        .ancestors()
        .find(|folder| folder.join("settings.toml").is_file())
        .map(Path::to_path_buf)
        .context("settings.toml was not found next to the app")
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Accents, quotes and Windows paths must come back as they were typed.
     */
    #[test]
    fn saved_settings_come_back_the_same_after_a_restart() {
        let home = std::env::temp_dir().join("willy-notes-settings-test");
        std::fs::create_dir_all(&home).unwrap();
        let settings = Settings {
            names: "Zoé, \"Max\"".into(),
            save_to: r"D:\Réunions".into(),
            home: home.clone(),
            ..Default::default()
        };
        settings.save().unwrap();
        let text = std::fs::read_to_string(home.join("settings.toml")).unwrap();
        let loaded = Settings { home: home.clone(), ..toml::from_str(&text).unwrap() };
        assert!(loaded == settings);
        std::fs::remove_dir_all(home).unwrap();
    }
}
