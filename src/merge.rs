//! The only tricky logic: lists in, lists out. No sound, no models.

use crate::types::{Line, Turn};

const JOIN_GAP_SECONDS: f64 = 1.0;
const LONGEST_TURN_SECONDS: f64 = 28.0;
const SHORTEST_TURN_SECONDS: f64 = 0.25;
const REAL_OVERLAP_SECONDS: f64 = 0.3;

/**
 * Glues together pieces of the same person when nobody else spoke in between.
 *
 * Joining stops before 30 seconds, which is as much as Whisper reads at once.
 */
pub fn join_turns(mut turns: Vec<Turn>) -> Vec<Turn> {
    turns.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut joined: Vec<Turn> = Vec::new();
    for turn in turns {
        let same_person = joined.iter().rposition(|earlier| earlier.speaker == turn.speaker);
        if let Some(index) = same_person {
            let someone_between = joined[index + 1..].iter().any(|other| other.end > joined[index].end);
            let earlier = &mut joined[index];
            let close = turn.start - earlier.end < JOIN_GAP_SECONDS;
            let fits = turn.end - earlier.start < LONGEST_TURN_SECONDS;
            if close && fits && !someone_between {
                earlier.end = earlier.end.max(turn.end);
                continue;
            }
        }
        joined.push(turn);
    }
    joined.retain(|turn| turn.end - turn.start >= SHORTEST_TURN_SECONDS);
    joined
}

/**
 * Puts the words on their turns and marks where people talked at once.
 */
pub fn combine(turns: &[Turn], texts: Vec<String>) -> Vec<Line> {
    turns
        .iter()
        .zip(texts)
        .filter(|(_, text)| text.chars().any(char::is_alphanumeric))
        .map(|(turn, text)| Line {
            speaker: turn.speaker.clone(),
            start: turn.start,
            overlaps: turns.iter().any(|other| talk_at_once(turn, other)),
            text,
        })
        .collect()
}

/**
 * True when two different people share more than a blink of time.
 */
fn talk_at_once(first: &Turn, second: &Turn) -> bool {
    let shared = first.end.min(second.end) - first.start.max(second.start);
    first.speaker != second.speaker && shared > REAL_OVERLAP_SECONDS
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Shortens the tests below.
     */
    fn turn(speaker: &str, start: f64, end: f64) -> Turn {
        Turn { speaker: speaker.into(), track: 0, start, end }
    }

    /**
     * A breath in the middle of a sentence must not cut the line in two.
     */
    #[test]
    fn short_pauses_by_the_same_person_become_one_turn() {
        let joined = join_turns(vec![turn("A", 0.0, 2.0), turn("A", 2.5, 4.0)]);
        assert_eq!(joined, vec![turn("A", 0.0, 4.0)]);
    }

    /**
     * If B answers in the pause, A's next words come after B's.
     */
    #[test]
    fn an_answer_in_the_middle_keeps_the_two_turns_apart() {
        let turns = vec![turn("A", 0.0, 2.0), turn("B", 2.1, 2.7), turn("A", 2.8, 4.0)];
        assert_eq!(join_turns(turns.clone()), turns);
    }

    /**
     * Whisper reads 30 seconds at a time, so longer pieces stay apart.
     */
    #[test]
    fn a_long_speech_is_never_joined_past_the_limit() {
        let joined = join_turns(vec![turn("A", 0.0, 20.0), turn("A", 20.2, 40.0)]);
        assert_eq!(joined.len(), 2);
    }

    /**
     * Both sides of an interruption are marked, the calm turn is not.
     */
    #[test]
    fn people_talking_at_once_are_both_marked() {
        let turns = [turn("A", 0.0, 3.0), turn("B", 2.0, 5.0), turn("A", 6.0, 7.0)];
        let lines = combine(&turns, vec!["un".into(), "deux".into(), "trois".into()]);
        let marks: Vec<bool> = lines.iter().map(|line| line.overlaps).collect();
        assert_eq!(marks, [true, true, false]);
    }

    /**
     * Noise that produced no words does not make an empty line.
     */
    #[test]
    fn turns_without_words_disappear() {
        assert!(combine(&[turn("A", 0.0, 1.0)], vec![" ... ".into()]).is_empty());
    }
}
