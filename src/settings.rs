//! Reads and writes settings.toml and finds the app's folders.

use crate::transcribe;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000;

/// What to do when a program or a model is not where it should be.
pub const MISSING_FILE: &str = "a file of Willy Notes is missing, run the installer again";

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
     * Loads settings.toml from the app folder.
     */
    pub fn load() -> Result<Self> {
        let home = find_home()?;
        let text = std::fs::read_to_string(home.join("settings.toml"))?;
        let mut settings: Settings =
            toml::from_str(&text).context("settings.toml has a mistake in it")?;
        settings.home = home;
        settings.replace_missing_model();
        Ok(settings)
    }

    /**
     * Takes the first installed model when the chosen one is not installed.
     *
     * When only the server is left its address is forgotten, so a recording
     * never leaves this PC without the user asking for it.
     */
    fn replace_missing_model(&mut self) {
        if transcribe::is_installed(&self.transcriber, self) {
            return;
        }
        let installed = transcribe::MODELS.iter().find(|model| transcribe::is_installed(model.1, self));
        self.transcriber = installed.map_or(transcribe::SERVER, |model| model.1).into();
        if self.transcriber == transcribe::SERVER {
            self.server_address.clear();
        }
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
     * The same, or what to do when the file is not there.
     */
    pub fn installed_model(&self, name: &str) -> Result<PathBuf> {
        let path = self.model(name);
        ensure!(path.is_file(), "{MISSING_FILE} ({name})");
        Ok(path)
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
    /**
     * The address of an old server must not be used by surprise.
     */
    #[test]
    fn a_missing_model_is_replaced_by_an_installed_one_but_never_sends_sound_to_an_old_server() {
        let home = std::env::temp_dir().join("willy-notes-models-test");
        std::fs::create_dir_all(home.join("models")).unwrap();
        let old = Settings {
            transcriber: "cohere".into(),
            server_address: "https://api.example.com/v1".into(),
            home: home.clone(),
            ..Default::default()
        };
        let mut alone = old.clone();
        alone.replace_missing_model();
        assert_eq!((alone.transcriber.as_str(), alone.server_address.as_str()), ("server", ""));

        std::fs::write(old.model("parakeet-ultra-Q8_0.gguf"), "").unwrap();
        let mut replaced = old.clone();
        replaced.replace_missing_model();
        assert_eq!(replaced.transcriber, "parakeet");
        assert_eq!(replaced.server_address, old.server_address);

        let mut chosen = Settings { transcriber: "server".into(), ..old.clone() };
        chosen.replace_missing_model();
        assert_eq!(chosen.server_address, old.server_address);
        std::fs::remove_dir_all(home).unwrap();
    }
}
