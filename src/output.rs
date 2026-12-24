//! Writes the transcript the way an AI agent can read it.

use crate::types::Line;

/**
 * Builds the full text. Speakers are listed in order of first appearance.
 */
pub fn to_text(title: &str, lines: &[Line]) -> String {
    let mut speakers: Vec<&str> = Vec::new();
    for line in lines {
        if !speakers.contains(&line.speaker.as_str()) {
            speakers.push(&line.speaker);
        }
    }
    let mut text = format!(
        "Meeting: {title}\nSpeakers: {}\nAuto-transcribed, any word can be wrong. \
         [?] = very unsure word, [overlap] = people talking at once.\n\n",
        speakers.join(", ")
    );
    for line in lines {
        let overlap = if line.overlaps { " [overlap]" } else { "" };
        text += &format!("[{}] {}{overlap}: {}\n", clock(line.start), line.speaker, line.text);
    }
    text
}

/**
 * Shows seconds as 04:09, or 1:04:09 after an hour.
 */
pub fn clock(seconds: f64) -> String {
    let seconds = seconds as u64;
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes:02}:{rest:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Someone who talks twice is one speaker, and long meetings show hours.
     */
    #[test]
    fn every_line_shows_its_time_and_speaker_and_speakers_are_listed_once() {
        let line = |speaker: &str, start, overlaps| Line {
            speaker: speaker.into(),
            start,
            overlaps,
            text: "allo".into(),
        };
        let lines = [line("Me", 5.0, false), line("Speaker 1", 9.0, false), line("Me", 3725.0, true)];
        let text = to_text("test", &lines);
        assert!(text.contains("Speakers: Me, Speaker 1\n"));
        assert!(text.contains("[00:05] Me: allo\n[00:09] Speaker 1: allo\n[1:02:05] Me [overlap]: allo\n"));
    }
}
