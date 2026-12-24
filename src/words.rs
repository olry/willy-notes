//! Tells Whisper which words to expect: the meeting type's terms and the names.

use crate::settings::Settings;
use std::path::Path;

/// The meeting type without any terms.
pub const GENERAL: &str = "General";

const LARGEST_PROMPT_TOKENS: usize = 224;
const CHARACTERS_PER_TOKEN: usize = 3;

/**
 * Lists General, then one meeting type per text file of the words folder.
 */
pub fn meeting_types(home: &Path) -> Vec<String> {
    let files = std::fs::read_dir(home.join("words")).into_iter().flatten().flatten();
    let mut types: Vec<String> = files
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .collect();
    types.sort();
    types.insert(0, GENERAL.into());
    types
}

/**
 * Reads the terms of the chosen meeting type, one per line.
 */
fn terms(settings: &Settings) -> Vec<String> {
    let path = settings.home.join("words").join(format!("{}.txt", settings.meeting_type));
    let bytes = std::fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    lines.filter(|line| !line.is_empty()).map(String::from).collect()
}

/**
 * Builds the hint for Whisper: terms, then names, then the example sentence.
 */
pub fn prompt(settings: &Settings) -> String {
    let names: Vec<&str> = settings.names.split(',').map(str::trim).filter(|name| !name.is_empty()).collect();
    fit(terms(settings), &names.join(", "), &settings.example)
}

/**
 * Drops terms from the end of the list until the hint is short enough.
 *
 * The size is a careful guess, because only Whisper can count its tokens. If
 * the guess is wrong Whisper cuts the beginning, which is also the terms.
 */
fn fit(mut terms: Vec<String>, names: &str, example: &str) -> String {
    loop {
        let list = terms.join(", ");
        let parts = [list.as_str(), names, example];
        let prompt = parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(". ");
        if prompt.chars().count() <= LARGEST_PROMPT_TOKENS * CHARACTERS_PER_TOKEN || terms.pop().is_none() {
            return prompt;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * The first terms, all the names and the example stay.
     */
    #[test]
    fn a_hint_that_is_too_long_loses_its_last_terms_but_never_the_names_or_the_example() {
        let terms = (0..200).map(|number| format!("term{number}")).collect();
        let prompt = fit(terms, "Zoé, Max", "On commence-tu?");
        assert!(prompt.chars().count() <= LARGEST_PROMPT_TOKENS * CHARACTERS_PER_TOKEN);
        assert!(prompt.starts_with("term0, term1, "));
        assert!(!prompt.contains("term199"));
        assert!(prompt.ends_with(". Zoé, Max. On commence-tu?"));
    }

    /**
     * A file saved by Notepad can start with an invisible mark and have empty lines.
     */
    #[test]
    fn every_text_file_is_a_meeting_type_and_general_has_no_terms() {
        let home = std::env::temp_dir().join("willy-notes-words-test");
        std::fs::create_dir_all(home.join("words")).unwrap();
        std::fs::write(home.join("words").join("École.txt"), "\u{feff}remise\r\n\r\n  TP \r\n").unwrap();
        std::fs::write(home.join("words").join("notes.md"), "ignored").unwrap();
        let mut settings = Settings { home: home.clone(), example: "Allo.".into(), ..Default::default() };
        assert_eq!(meeting_types(&home), ["General", "École"]);
        settings.meeting_type = "École".into();
        assert_eq!(prompt(&settings), "remise, TP. Allo.");
        settings.meeting_type = GENERAL.into();
        assert_eq!(prompt(&settings), "Allo.");
        std::fs::remove_dir_all(home).unwrap();
    }
}
