//! The whole app in one place: sound in, transcript lines out.

use crate::settings::Settings;
use crate::types::{Line, Track, Turn, SAMPLE_RATE};
use crate::{diarize, import, merge, transcribe};
use anyhow::{bail, Result};
use std::path::Path;

const PADDING_SECONDS: f64 = 0.15;
const CALL_SHARE: f64 = 0.1;
const LEAK_LEVEL: f32 = 0.01;
const LEAK_RATIO: f32 = 20.0;
const MY_NAME: &str = "Me";

/**
 * Runs every step in order. `report` receives short progress messages.
 */
pub fn run(path: &Path, settings: &Settings, report: &dyn Fn(String)) -> Result<Vec<Line>> {
    report("Reading the recording...".into());
    let tracks = import::load(path, settings)?;

    report("Finding who talks when... (about 4 minutes per hour of meeting)".into());
    let mut turns = Vec::new();
    for (index, track) in tracks.iter().enumerate() {
        let mut found = diarize::find_turns(&track.samples, settings)?;
        found.iter_mut().for_each(|turn| turn.track = index);
        turns.extend(found);
    }
    turns.retain(|turn| !is_headphone_leak(&tracks, turn));
    name_tracks(&tracks, &mut turns);
    let turns = merge::join_turns(turns);
    if turns.is_empty() {
        bail!("no speech found, the recording is silent, too quiet or too short");
    }
    let clips: Vec<Vec<f32>> = turns.iter().map(|turn| cut(&tracks[turn.track].samples, turn)).collect();

    let total = clips.len();
    let on_progress = |done: usize| report(format!("Writing the words... {done} of {total}"));
    on_progress(0);
    let texts = transcribe::transcribe(&clips, settings, &on_progress)?;
    Ok(merge::combine(&turns, texts))
}

/**
 * True when the microphone only caught the faint sound of the headphones.
 *
 * Whisper invents sentences from such a whisper, and they would be labelled "Me".
 */
fn is_headphone_leak(tracks: &[Track], turn: &Turn) -> bool {
    let loudest = |track: &Track| cut(&track.samples, turn).iter().fold(0.0, |peak: f32, sample| peak.max(sample.abs()));
    let heard = loudest(&tracks[turn.track]);
    let computer = tracks.iter().filter(|track| !track.is_me).map(loudest).fold(0.0, f32::max);
    tracks[turn.track].is_me && heard < LEAK_LEVEL && computer > heard * LEAK_RATIO
}

/**
 * On a call, everything the microphone hears is the user.
 *
 * If the computer hardly talked it was a meeting in a room. Then the voices on
 * the microphone keep their numbers, and the computer's become "Computer 1".
 */
fn name_tracks(tracks: &[Track], turns: &mut [Turn]) {
    let talk_time = |is_me: bool| -> f64 {
        let chosen = turns.iter().filter(|turn| tracks[turn.track].is_me == is_me);
        chosen.map(|turn| turn.end - turn.start).sum()
    };
    let is_call = talk_time(false) > talk_time(true) * CALL_SHARE;
    for turn in turns {
        if tracks[turn.track].is_me && is_call {
            turn.speaker = MY_NAME.to_string();
        } else if !tracks[turn.track].is_me && !is_call {
            turn.speaker = turn.speaker.replace("Speaker", "Computer");
        }
    }
}

/**
 * Cuts one turn out of the track, with a little room on both sides.
 */
fn cut(samples: &[f32], turn: &Turn) -> Vec<f32> {
    let position = |seconds: f64| ((seconds.max(0.0) * SAMPLE_RATE as f64) as usize).min(samples.len());
    samples[position(turn.start - PADDING_SECONDS)..position(turn.end + PADDING_SECONDS)].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * One minute of voice on the microphone, then some seconds on the computer.
     */
    fn names_when_the_computer_talks_for(seconds: f64) -> Vec<String> {
        let track = |is_me| Track { samples: Vec::new(), is_me };
        let voice = |track, start, end| Turn { speaker: "Speaker 1".into(), track, start, end };
        let mut turns = [voice(0, 0.0, 60.0), voice(1, 60.0, 60.0 + seconds)];
        name_tracks(&[track(true), track(false)], &mut turns);
        turns.map(|turn| turn.speaker).to_vec()
    }

    /**
     * The levels are from a real headset: 0.005 is the leak, 0.2 is a voice.
     */
    #[test]
    fn a_headphone_leak_is_ignored_but_a_voice_or_a_quiet_room_is_kept() {
        let is_leak = |microphone: f32, computer: f32| {
            let track = |level, is_me| Track { samples: vec![level; SAMPLE_RATE], is_me };
            let turn = Turn { speaker: "Speaker 1".into(), track: 0, start: 0.0, end: 1.0 };
            is_headphone_leak(&[track(microphone, true), track(computer, false)], &turn)
        };
        assert!(is_leak(0.005, 0.5));
        assert!(!is_leak(0.2, 0.5));
        assert!(!is_leak(0.005, 0.0));
    }

    /**
     * Somebody answers through the computer, so the microphone is the user.
     */
    #[test]
    fn on_a_call_the_microphone_is_me() {
        assert_eq!(names_when_the_computer_talks_for(20.0), ["Me", "Speaker 1"]);
    }

    /**
     * A short video must not rename the room, nor share a name with someone in it.
     */
    #[test]
    fn a_short_video_during_a_room_meeting_gets_its_own_name() {
        assert_eq!(names_when_the_computer_talks_for(3.0), ["Speaker 1", "Computer 1"]);
    }
}
