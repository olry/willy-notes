//! What the app is doing: waiting, recording or transcribing.

use crate::hud::Status;
use crate::record::Recording;
use crate::settings::Settings;
use crate::types::Line;
use crate::{clipboard, import, meetings, output, pipeline, transcribe};
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use winsafe::HWND;

const HEARD_LEVEL: f32 = 0.005;
const SHORT_MESSAGE: Duration = Duration::from_secs(15);

/**
 * What the app is doing right now. `progress` is the step of the transcription.
 */
enum Activity {
    Idle,
    Recording(Recording),
    Transcribing { path: PathBuf, since: Instant, progress: Arc<Mutex<String>>, result: Receiver<Result<Vec<Line>>> },
}

/**
 * Extra text under the status. Errors have no end, they stay until the next action.
 */
struct Note {
    text: String,
    until: Option<Instant>,
}

/**
 * Everything the app remembers while it is open.
 */
pub struct App {
    pub settings: Settings,
    activity: Activity,
    levels: [f32; 2],
    note: Option<Note>,
    copied: Option<Instant>,
}

impl App {
    /**
     * Starts with nothing to do.
     */
    pub fn new(settings: Settings) -> Self {
        Self { settings, activity: Activity::Idle, levels: [0.0; 2], note: None, copied: None }
    }

    /**
     * Shows an error until the next action.
     */
    pub fn show_error(&mut self, text: String) {
        self.note = Some(Note { text, until: None });
    }

    /**
     * Shows something good to know for a few seconds.
     */
    fn show_notes(&mut self, notes: Vec<String>) {
        if !notes.is_empty() {
            self.note = Some(Note { text: notes.join(" "), until: Some(Instant::now() + SHORT_MESSAGE) });
        }
    }

    /**
     * Keeps and saves what was changed on the settings page.
     */
    pub fn change_settings(&mut self, settings: Settings) {
        if settings != self.settings {
            self.settings = settings;
            if let Err(error) = self.settings.save() {
                self.show_error(format!("Could not save the settings: {error:#}"));
            }
        }
    }

    /**
     * True when a file can be opened.
     */
    pub fn is_idle(&self) -> bool {
        matches!(self.activity, Activity::Idle)
    }

    /**
     * Starts a recording, or stops it and sends it to the models.
     */
    pub fn toggle_recording(&mut self) {
        match std::mem::replace(&mut self.activity, Activity::Idle) {
            Activity::Recording(recording) => match recording.stop() {
                Ok(folder) => self.transcribe(&folder),
                Err(error) => self.show_error(format!("The recording did not close well: {error:#}")),
            },
            Activity::Idle => {
                self.note = None;
                self.copied = None;
                if let Err(error) = self.start_recording() {
                    self.show_error(format!("Cannot record: {error:#}"));
                }
            }
            busy => {
                self.activity = busy;
                self.show_notes(vec!["Not recording. Wait for the transcript, then press Ctrl+Alt+R again.".into()]);
            }
        }
    }

    /**
     * Stops a recording that cannot continue, and still makes its transcript.
     */
    pub fn stop_recording(&mut self, reason: &str) {
        if matches!(self.activity, Activity::Recording(_)) {
            self.toggle_recording();
            if !self.is_idle() {
                self.show_notes(vec![reason.into()]);
            }
        }
    }

    /**
     * Records into a new dated folder.
     */
    fn start_recording(&mut self) -> Result<()> {
        let (folder, folder_note) = self.create_folder("")?;
        let started = Recording::start(folder.clone(), &self.settings.microphone, &self.settings.computer_sound);
        if started.is_err() {
            std::fs::remove_dir_all(&folder).ok();
            folder.parent().map(std::fs::remove_dir);
        }
        let (recording, mut notes) = started?;
        notes.extend(folder_note);
        self.activity = Activity::Recording(recording);
        self.show_notes(notes);
        Ok(())
    }

    /**
     * Creates the folder of a new meeting where the user wants it.
     */
    fn create_folder(&self, detail: &str) -> Result<(PathBuf, Option<String>)> {
        meetings::create_folder(&self.settings.save_to, &meetings::default_folder()?, detail)
    }

    /**
     * Runs the pipeline on another thread so the window stays alive.
     */
    pub fn transcribe(&mut self, path: &Path) {
        if !self.is_idle() {
            return;
        }
        self.note = None;
        self.copied = None;
        let path = import::whole_meeting(path);
        let (sender, result) = channel();
        let (recording, settings) = (path.clone(), self.settings.clone());
        let progress = Arc::new(Mutex::new("Transcribing".to_string()));
        let shown = progress.clone();
        std::thread::spawn(move || {
            sender.send(pipeline::run(&recording, &settings, &|step| *shown.lock().unwrap() = step))
        });
        self.activity = Activity::Transcribing { path, since: Instant::now(), progress, result };
    }

    /**
     * Must be called often: follows the recording, or picks up the finished transcript.
     */
    pub fn update(&mut self, window: &HWND) {
        if self.note.as_ref().and_then(|note| note.until).is_some_and(|until| until < Instant::now()) {
            self.note = None;
        }
        match &mut self.activity {
            Activity::Idle => {}
            Activity::Recording(recording) => {
                let notes = recording.keep_going();
                self.levels = recording.levels();
                let is_full = recording.is_full();
                self.show_notes(notes);
                if is_full {
                    self.stop_recording("The recording reached the largest size, so it stopped.");
                }
            }
            Activity::Transcribing { path, result, .. } => {
                let finished = match result.try_recv() {
                    Ok(finished) => finished,
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => Err(anyhow!("the model crashed on this recording")),
                };
                let path = std::mem::take(path);
                self.activity = Activity::Idle;
                self.finish(&path, finished, window);
            }
        }
    }

    /**
     * Saves and copies a new transcript, or says why there is none.
     */
    fn finish(&mut self, path: &Path, result: Result<Vec<Line>>, window: &HWND) {
        let lines = match result {
            Ok(lines) => lines,
            Err(error) if path.is_dir() => {
                let sound = path.join("mic.wav");
                return self.show_error(format!("{error:#}. The sound is saved. To try again, click \"Transcribe a file...\" and choose {}", sound.display()));
            }
            Err(error) => return self.show_error(format!("{error:#}")),
        };
        let title = meetings::title(path);
        let text = output::to_text(&title, &lines);
        let copied = clipboard::copy(window, &text);
        if copied.is_ok() {
            self.copied = Some(Instant::now());
        }
        match (self.save_transcript(path, &title, &text), copied) {
            (Ok((_, note)), Ok(())) => self.show_notes(note.into_iter().collect()),
            (Ok((file, _)), Err(error)) => {
                self.show_error(format!("Could not copy: {error}. The transcript is in {}", file.display()))
            }
            (Err(error), _) => self.show_error(format!("Could not save the transcript: {error:#}")),
        }
    }

    /**
     * Writes the text file and gives its path.
     *
     * A recording keeps its transcript in its own folder, a file from elsewhere
     * gets a new one. An older transcript is never overwritten.
     */
    fn save_transcript(&self, path: &Path, title: &str, text: &str) -> Result<(PathBuf, Option<String>)> {
        let (folder, note) = if path.is_dir() { (path.into(), None) } else { self.create_folder(title)? };
        let mut file = folder.join("transcript.txt");
        if file.exists() {
            file = folder.join(format!("transcript {}.txt", chrono::Local::now().format("%Y-%m-%d %Hh%M %S")));
        }
        std::fs::write(&file, text)?;
        Ok((file, note))
    }

    /**
     * Sums up what the app is doing for the line in the corner.
     */
    pub fn status(&self) -> Status {
        let note = self.note.as_ref().map(|note| note.text.clone());
        match &self.activity {
            Activity::Idle => {
                let just_copied = self.copied.is_some_and(|copied| copied.elapsed() < SHORT_MESSAGE);
                let text = if just_copied { "Copied, you can paste it now" } else { "Ready" };
                Status { text: text.into(), since: None, hearing: None, note }
            }
            Activity::Recording(recording) => Status {
                text: recording.problem().unwrap_or("Recording".into()),
                since: Some(recording.started),
                hearing: Some(self.levels.map(|level| level > HEARD_LEVEL)),
                note,
            },
            Activity::Transcribing { since, progress, .. } => {
                Status { text: progress.lock().unwrap().clone(), since: Some(*since), hearing: None, note }
            }
        }
    }

    /**
     * Closes the files of a recording, or gives the model a moment to stop.
     */
    pub fn close(&mut self) {
        match std::mem::replace(&mut self.activity, Activity::Idle) {
            Activity::Idle => {}
            Activity::Recording(recording) => {
                recording.stop().ok();
            }
            Activity::Transcribing { .. } => {
                transcribe::STOP.store(true, Ordering::Relaxed);
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}
