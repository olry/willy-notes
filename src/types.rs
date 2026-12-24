//! The small structs that travel between the steps.

/// Every step works on sound at this rate, one channel.
pub const SAMPLE_RATE: usize = 16_000;

/**
 * One person talking without a real break.
 *
 * Times are in seconds from the start of the meeting. `track` is the position
 * of the recording it was heard in.
 */
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub speaker: String,
    pub track: usize,
    pub start: f64,
    pub end: f64,
}

/**
 * The words heard in one turn.
 *
 * Words the model doubted already carry a `[?]`.
 */
pub struct Line {
    pub speaker: String,
    pub start: f64,
    pub overlaps: bool,
    pub text: String,
}

/**
 * One recording, ready for the models.
 *
 * `is_me` is true for the microphone track of a call.
 */
pub struct Track {
    pub samples: Vec<f32>,
    pub is_me: bool,
}
