//! Decides where a meeting is saved.

use anyhow::{Context, Result};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use winsafe::{co, SHGetKnownFolderPath};

/**
 * The Willy Notes folder in the user's Windows documents.
 */
pub fn default_folder() -> Result<PathBuf> {
    let documents = SHGetKnownFolderPath(&co::KNOWNFOLDERID::Documents, co::KF::DEFAULT, None)?;
    Ok(Path::new(&documents).join("Willy Notes"))
}

/**
 * The title of a transcript: the day and time of a meeting folder, or the name of a file.
 */
pub fn title(path: &Path) -> String {
    if !path.is_dir() {
        return path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    }
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().to_string();
    format!("{} {}", path.parent().map(name).unwrap_or_default(), name(path)).trim().to_string()
}

/**
 * Creates the folder of a new meeting, inside a folder for the day.
 *
 * If the chosen folder cannot be used, for example an unplugged USB drive, the
 * default one is, and the second value says so.
 */
pub fn create_folder(chosen: &str, default: &Path, detail: &str) -> Result<(PathBuf, Option<String>)> {
    let now = chrono::Local::now();
    let day = now.format("%Y-%m-%d").to_string();
    let name = format!("{} {detail}", now.format("%Hh%M")).trim_end().to_string();
    if Path::new(chosen).is_absolute() {
        if let Ok(folder) = create_new(&Path::new(chosen).join(&day), &name) {
            return Ok((folder, None));
        }
    }
    let folder =
        create_new(&default.join(&day), &name).with_context(|| format!("cannot save in {}", default.display()))?;
    let note = format!("Cannot save in {chosen}, using {}", default.display());
    Ok((folder, (!chosen.is_empty()).then_some(note)))
}

/**
 * Creates a folder that did not exist yet. A second meeting in the same minute gets "(2)".
 */
fn create_new(day: &Path, name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(day)?;
    let mut folder = day.join(name);
    let mut number = 2;
    while let Err(error) = std::fs::create_dir(&folder) {
        if error.kind() != ErrorKind::AlreadyExists {
            return Err(error);
        }
        folder = day.join(format!("{name} ({number})"));
        number += 1;
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Nothing is overwritten, and the title says the day and the time.
     */
    #[test]
    fn two_meetings_in_the_same_minute_get_their_own_folders_inside_the_day() {
        let day = std::env::temp_dir().join("willy-notes-day-test").join("2026-12-23");
        let first = create_new(&day, "14h05").unwrap();
        let second = create_new(&day, "14h05").unwrap();
        assert_eq!(title(&first), "2026-12-23 14h05");
        assert_eq!(title(&second), "2026-12-23 14h05 (2)");
        std::fs::remove_dir_all(day.parent().unwrap()).unwrap();
    }

    /**
     * A file stands where the folder should be, so Windows refuses to use it.
     */
    #[test]
    fn when_the_chosen_folder_cannot_be_used_the_meeting_goes_to_the_default_one_with_a_note() {
        let home = std::env::temp_dir().join("willy-notes-folder-test");
        std::fs::create_dir_all(&home).unwrap();
        let blocked = home.join("blocked");
        std::fs::write(&blocked, "").unwrap();
        let default = home.join("default");

        let (folder, note) = create_folder(blocked.to_str().unwrap(), &default, "demo").unwrap();
        assert!(folder.is_dir() && folder.starts_with(&default));
        assert!(note.unwrap().contains("blocked"));

        let chosen = home.join("chosen");
        let (folder, note) = create_folder(chosen.to_str().unwrap(), &default, "").unwrap();
        assert!(folder.is_dir() && folder.starts_with(&chosen));
        assert_eq!(note, None);
        std::fs::remove_dir_all(home).unwrap();
    }
}
