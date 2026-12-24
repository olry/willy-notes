//! Runs one Parakeet model on a 16 kHz mono WAV and prints what it heard.
//!
//! Usage: bench <tdt|multitalker|who> <models folder> <wav> [cpu]

use parakeet_rs::sortformer::{DiarizationConfig, Sortformer};
use parakeet_rs::{
    ExecutionConfig, ExecutionProvider, MultitalkerTDT, ParakeetTDT, TimestampMode, Transcriber,
};
use std::time::Instant;

/**
 * Loads the chosen model, runs it on the file and prints the lines.
 *
 * Timings go to stderr so they stay out of the transcript.
 */
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().collect();
    let models = &arguments[2];
    let diarizer_path = format!("{models}/nemotron3_diar_v3.onnx");
    let audio: Vec<f32> = hound::WavReader::open(&arguments[3])?
        .samples::<i16>()
        .map(|sample| sample.map(|value| value as f32 / 32768.0))
        .collect::<Result<_, _>>()?;

    let environment = parakeet_rs::ort::init().build()?;
    let mut config = ExecutionConfig::new().with_environment(environment);
    if arguments.get(4).map(String::as_str) != Some("cpu") {
        config = config.with_execution_provider(ExecutionProvider::Cuda);
    }

    let started = Instant::now();
    match arguments[1].as_str() {
        "tdt" => {
            let mut model = ParakeetTDT::from_pretrained(format!("{models}/tdt"), Some(config))?;
            eprintln!("loaded in {:.1?}", started.elapsed());
            let result = model.transcribe_samples(audio, 16000, 1, Some(TimestampMode::Sentences))?;
            for sentence in result.tokens {
                println!("[{:.2} - {:.2}] {}", sentence.start, sentence.end, sentence.text);
            }
        }
        "multitalker" => {
            let folder = format!("{models}/multitalker");
            let mut model = MultitalkerTDT::from_pretrained(folder, diarizer_path, Some(config))?;
            eprintln!("loaded in {:.1?}", started.elapsed());
            for line in model.transcribe(&audio, 16000, 1)? {
                println!("[{:.2} - {:.2}] {}: {}", line.start, line.end, line.speaker_id, line.text);
            }
        }
        _ => {
            let mut model =
                Sortformer::with_config(diarizer_path, Some(config), DiarizationConfig::default())?;
            for turn in model.diarize(audio, 16000, 1)? {
                let start = turn.start as f64 / 16000.0;
                let end = turn.end as f64 / 16000.0;
                println!("[{start:.2} - {end:.2}] {}", turn.speaker_id);
            }
        }
    }
    eprintln!("finished in {:.1?}", started.elapsed());
    Ok(())
}