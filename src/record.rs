//! Records the microphone and the computer's sound as two separate files.

use crate::devices;
use anyhow::{bail, Context, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, SupportedStreamConfig};
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const LARGEST_GAP_SECONDS: f64 = 0.2;
const SAFE_EVERY_SECONDS: u64 = 5;

/**
 * One WAV file being written.
 *
 * Windows sends nothing while the computer is silent, so the missing time is
 * filled with silence. Without that, the two files would drift apart.
 */
struct TrackFile {
    writer: hound::WavWriter<BufWriter<File>>,
    sample_rate: usize,
    samples_written: u64,
    samples_safe: u64,
    started: Instant,
    peak: f32,
    device_lost: bool,
    error: Option<String>,
}

impl TrackFile {
    /**
     * Adds silence until the file is as long as the time that has passed.
     */
    fn fill_gap(&mut self, incoming: usize) -> Result<(), hound::Error> {
        let expected = (self.started.elapsed().as_secs_f64() * self.sample_rate as f64) as u64;
        let missing = expected.saturating_sub(self.samples_written + incoming as u64);
        if missing as f64 > LARGEST_GAP_SECONDS * self.sample_rate as f64 {
            for _ in 0..missing {
                self.writer.write_sample(0i16)?;
            }
            self.samples_written += missing;
        }
        Ok(())
    }

    /**
     * Mixes a block down to one channel and writes it.
     *
     * A new device can have another sample rate than the file, so samples are
     * repeated or skipped to match. The file is made readable every few
     * seconds, so a crash loses very little.
     */
    fn write<T: SizedSample>(
        &mut self,
        block: &[T],
        channels: usize,
        device_rate: usize,
    ) -> Result<(), hound::Error>
    where
        f32: FromSample<T>,
    {
        let sample_count = block.len() / channels * self.sample_rate / device_rate;
        self.fill_gap(sample_count)?;
        for index in 0..sample_count {
            let position = index * device_rate / self.sample_rate * channels;
            let frame = &block[position..position + channels];
            let total: f32 = frame.iter().map(|sample| f32::from_sample(*sample)).sum();
            let mono = (total / channels as f32).clamp(-1.0, 1.0);
            self.peak = self.peak.max(mono.abs());
            self.writer.write_sample((mono * i16::MAX as f32) as i16)?;
        }
        self.samples_written += sample_count as u64;
        if self.samples_written - self.samples_safe > SAFE_EVERY_SECONDS * self.sample_rate as u64 {
            self.writer.flush()?;
            self.samples_safe = self.samples_written;
        }
        Ok(())
    }
}

/// The audio driver and the window both need the file.
type SharedFile = Arc<Mutex<Option<TrackFile>>>;

/**
 * One file and the device that feeds it.
 */
struct LiveTrack {
    file: SharedFile,
    stream: Option<Stream>,
    is_microphone: bool,
    wanted: String,
}

impl LiveTrack {
    /**
     * Creates the file and starts listening to the wanted device.
     *
     * The second value tells when another device had to be used.
     */
    fn start(path: PathBuf, is_microphone: bool, wanted: &str, started: Instant) -> Result<(Self, Option<String>)> {
        let (device, format, note) = devices::find(is_microphone, wanted)?;
        let wav_format = hound::WavSpec {
            channels: 1,
            sample_rate: format.sample_rate(),
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, wav_format)?;
        writer.flush()?;
        let file = Arc::new(Mutex::new(Some(TrackFile {
            writer,
            sample_rate: format.sample_rate() as usize,
            samples_written: 0,
            samples_safe: 0,
            started,
            peak: 0.0,
            device_lost: false,
            error: None,
        })));
        let stream = Some(listen(&device, &format, &file)?);
        Ok((Self { file, stream, is_microphone, wanted: wanted.into() }, note))
    }

    /**
     * Reads or changes the file, unless it is already closed.
     */
    fn with_file<T>(&self, action: impl FnOnce(&mut TrackFile) -> T) -> Option<T> {
        self.file.lock().unwrap().as_mut().map(action)
    }

    /**
     * Finishes the file. Sound that arrives later is ignored.
     */
    fn close(&self) -> Result<()> {
        if let Some(mut file) = self.file.lock().unwrap().take() {
            file.fill_gap(0)?;
            file.writer.finalize()?;
        }
        Ok(())
    }

    /**
     * Looks for a device again after a headset was plugged or unplugged.
     *
     * Tells when it is not the wanted one.
     */
    fn reconnect_if_lost(&mut self) -> Option<String> {
        if self.with_file(|file| std::mem::take(&mut file.device_lost)) != Some(true) {
            return None;
        }
        self.stream = None;
        let found = devices::find(self.is_microphone, &self.wanted)
            .and_then(|(device, format, note)| Ok((listen(&device, &format, &self.file)?, note)));
        match found {
            Ok((stream, note)) => {
                self.stream = Some(stream);
                note
            }
            Err(_) => {
                self.with_file(|file| file.device_lost = true);
                None
            }
        }
    }
}

/**
 * A recording in progress. Call `stop` to close the files properly.
 */
pub struct Recording {
    folder: PathBuf,
    pub started: Instant,
    tracks: [LiveTrack; 2],
}

impl Recording {
    /**
     * Starts both tracks in a folder. An empty device name means automatic.
     *
     * The second value tells which wanted devices are missing.
     */
    pub fn start(folder: PathBuf, microphone: &str, computer: &str) -> Result<(Self, Vec<String>)> {
        let started = Instant::now();
        let (microphone, microphone_note) = LiveTrack::start(folder.join("mic.wav"), true, microphone, started)?;
        let (computer, computer_note) = LiveTrack::start(folder.join("pc.wav"), false, computer, started)?;
        let notes = microphone_note.into_iter().chain(computer_note).collect();
        Ok((Self { folder, started, tracks: [microphone, computer] }, notes))
    }

    /**
     * Must be called often, so a changed headset is noticed quickly.
     *
     * Gives a note for each wanted device that was replaced by another one.
     */
    pub fn reconnect_if_lost(&mut self) -> Vec<String> {
        self.tracks.iter_mut().filter_map(LiveTrack::reconnect_if_lost).collect()
    }

    /**
     * Loudest sound since the last call, for the microphone and the computer.
     */
    pub fn levels(&self) -> [f32; 2] {
        self.tracks
            .each_ref()
            .map(|track| track.with_file(|file| std::mem::take(&mut file.peak)).unwrap_or(0.0))
    }

    /**
     * Tells what is wrong, for example a full disk or a missing device.
     */
    pub fn problem(&self) -> Option<String> {
        self.tracks.iter().find_map(|track| {
            let (lost, error) = track.with_file(|file| (file.device_lost, file.error.clone()))?;
            let name = if track.is_microphone { "microphone" } else { "speakers" };
            error.or(lost.then(|| format!("Lost the {name}, reconnecting...")))
        })
    }

    /**
     * Closes both files at the same length and gives back their folder.
     */
    pub fn stop(self) -> Result<PathBuf> {
        for track in &self.tracks {
            track.close().with_context(|| format!("the sound so far is in {}", self.folder.display()))?;
        }
        Ok(self.folder)
    }
}

/**
 * Starts a device. Windows records an output device when asked to listen to it.
 */
fn listen(device: &Device, format: &SupportedStreamConfig, file: &SharedFile) -> Result<Stream> {
    let stream = match format.sample_format() {
        SampleFormat::F32 => send_to_file::<f32>(device, format, file)?,
        SampleFormat::I16 => send_to_file::<i16>(device, format, file)?,
        SampleFormat::I32 => send_to_file::<i32>(device, format, file)?,
        other => bail!("sound format {other} is not supported"),
    };
    stream.play()?;
    Ok(stream)
}

/**
 * Connects the device to the file.
 *
 * "Xrun" is a tiny hiccup Windows reports whenever the computer goes silent,
 * and "RealtimeDenied" only means a lower priority. Both are harmless.
 */
fn send_to_file<T: SizedSample>(
    device: &Device,
    format: &SupportedStreamConfig,
    file: &SharedFile,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = format.channels() as usize;
    let device_rate = format.sample_rate() as usize;
    let (sound_file, error_file) = (file.clone(), file.clone());
    let stream = device.build_input_stream(
        format.config(),
        move |block: &[T], _: &cpal::InputCallbackInfo| {
            if let Some(file) = sound_file.lock().unwrap().as_mut() {
                if let Err(error) = file.write(block, channels, device_rate) {
                    file.error = Some(format!("Cannot save the sound: {error}"));
                }
            }
        },
        move |error| {
            if matches!(error.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                return;
            }
            if let Some(file) = error_file.lock().unwrap().as_mut() {
                file.device_lost = true;
            }
        },
        None,
    )?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Uses the real sound devices for two seconds, so it only runs on request:
     * cargo test --release -- --ignored
     */
    #[test]
    #[ignore]
    fn after_losing_its_devices_a_recording_continues_with_the_same_length() {
        let folder = std::env::temp_dir().join("willy-notes-record-test");
        std::fs::create_dir_all(&folder).unwrap();
        let (mut recording, notes) = Recording::start(folder.clone(), "", "Missing speakers").unwrap();
        assert!(notes[0].starts_with("Missing speakers is not connected, using "));
        std::thread::sleep(std::time::Duration::from_secs(1));
        for track in &recording.tracks {
            track.with_file(|file| file.device_lost = true);
        }
        assert!(recording.problem().is_some());
        recording.reconnect_if_lost();
        assert_eq!(recording.problem(), None);
        std::thread::sleep(std::time::Duration::from_secs(1));
        recording.stop().unwrap();
        for name in ["mic.wav", "pc.wav"] {
            let file = hound::WavReader::open(folder.join(name)).unwrap();
            let seconds = file.duration() as f64 / file.spec().sample_rate as f64;
            assert!((1.7..2.8).contains(&seconds), "{name} lasts {seconds} s");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /**
     * A 16 kHz headset feeding a 48 kHz file must not sound three times faster.
     */
    #[test]
    fn a_device_with_another_sample_rate_keeps_the_right_speed() {
        let path = std::env::temp_dir().join("willy-notes-rate-test.wav");
        let format = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut file = TrackFile {
            writer: hound::WavWriter::create(&path, format).unwrap(),
            sample_rate: 48_000,
            samples_written: 0,
            samples_safe: 0,
            started: Instant::now(),
            peak: 0.0,
            device_lost: false,
            error: None,
        };
        file.write(&[0.5f32; 320], 2, 16_000).unwrap();
        assert_eq!(file.samples_written, 480);
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
