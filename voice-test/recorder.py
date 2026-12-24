"""
Records one person playing several speakers.

The window shows the script. Number keys say who is talking, and each press
is saved with its position in the audio.
"""
import json
import tkinter as tk
from datetime import datetime
from pathlib import Path

import numpy as np
import sounddevice as sd
import soundfile as sf

import mix

HERE = Path(__file__).parent
SAMPLE_RATE = 48000
QUIET_LEVEL = 0.005


class Recorder:
    """
    Writes the microphone to disk and remembers who was talking when.

    Audio goes straight to the file, so a crash does not lose the take.
    """

    def __init__(self, take_folder):
        """
        Opens the microphone and starts recording with speaker 1.
        """
        take_folder.mkdir(parents=True)
        self.take_folder = take_folder
        self.frames_written = 0
        self.level = 0.0
        self.marks = []
        self.audio_file = sf.SoundFile(take_folder / "raw.wav", "w", SAMPLE_RATE, 1)
        self.stream = sd.InputStream(SAMPLE_RATE, channels=1, callback=self.on_audio)
        self.switch_speaker(1)
        self.stream.start()

    def on_audio(self, samples, frame_count, time_info, status):
        """
        Saves one block of sound. The audio driver calls this by itself.
        """
        self.audio_file.write(samples)
        self.frames_written += frame_count
        self.level = float(np.abs(samples).max())

    def switch_speaker(self, speaker):
        """
        Starts a new turn at the current position in the audio.
        """
        start = self.frames_written / SAMPLE_RATE
        self.marks.append({"speaker": speaker, "start": start, "interrupts": False})
        self.save_marks()

    def mark_interruption(self):
        """
        Says that the current turn cuts off the previous one.
        """
        self.marks[-1]["interrupts"] = True
        self.save_marks()

    def save_marks(self):
        """
        Writes every turn so far next to the audio.
        """
        text = json.dumps(self.marks, indent=2)
        (self.take_folder / "marks.json").write_text(text, encoding="utf-8")

    def stop(self):
        """
        Closes the microphone and the audio file.
        """
        self.stream.stop()
        self.stream.close()
        self.audio_file.close()


class Window:
    """
    Shows the script and turns key presses into recorder actions.
    """

    def __init__(self, root):
        """
        Builds the window and connects the keyboard.
        """
        self.root = root
        self.recorder = None
        root.title("Voice test")
        root.geometry("1000x800")
        root.configure(bg="#111111")
        self.status = tk.Label(root, font=("Segoe UI", 16), bg="#111111", fg="white", pady=12)
        self.status.pack(fill="x")
        script = tk.Text(root, font=("Segoe UI", 15), wrap="word", bg="#1b1b1b", fg="white",
                         padx=24, pady=16, borderwidth=0, spacing2=4)
        script.insert("1.0", (HERE / "script.txt").read_text(encoding="utf-8"))
        script.configure(state="disabled")
        script.pack(fill="both", expand=True)
        script.bindtags((script, root, "all"))
        root.bind("<MouseWheel>", lambda event: script.yview_scroll(-event.delta // 60, "units"))
        root.bind("<Down>", lambda event: script.yview_scroll(2, "units"))
        root.bind("<Up>", lambda event: script.yview_scroll(-2, "units"))
        root.bind("<Key>", self.on_key)
        root.protocol("WM_DELETE_WINDOW", self.close)
        microphone = sd.query_devices(kind="input")["name"]
        self.status.configure(text=f"SPACE to start    Mic: {microphone}")
        root.focus_force()

    def on_key(self, event):
        """
        Space starts and stops, 1 to 3 pick the speaker, + marks an interruption.
        """
        if event.char == " ":
            self.finish() if self.recorder else self.start()
        elif self.recorder and event.char and event.char in "123":
            self.recorder.switch_speaker(int(event.char))
        elif self.recorder and event.char == "+":
            self.recorder.mark_interruption()

    def start(self):
        """
        Begins a new take in its own dated folder.
        """
        take_name = datetime.now().strftime("%Y-%m-%d_%H-%M-%S")
        try:
            self.recorder = Recorder(HERE / "takes" / take_name)
        except sd.PortAudioError as error:
            self.status.configure(text=f"Microphone problem: {error}", fg="#ff6666")
            return
        self.refresh()

    def refresh(self):
        """
        Updates the time, the speaker and the sound level while recording.
        """
        if not self.recorder:
            return
        turn = self.recorder.marks[-1]
        seconds = self.recorder.frames_written // SAMPLE_RATE
        sound = "hearing you" if self.recorder.level > QUIET_LEVEL else "silent"
        interruption = " [+]" if turn["interrupts"] else ""
        self.status.configure(
            fg="#ff6666",
            text=f"REC {seconds // 60:02}:{seconds % 60:02}    Speaker {turn['speaker']}{interruption}"
                 f"    {sound}    SPACE to stop")
        self.root.after(100, self.refresh)

    def finish(self):
        """
        Stops the take and builds the version with several voices.
        """
        take_folder = self.recorder.take_folder
        self.recorder.stop()
        self.recorder = None
        self.status.configure(text="Making the voices...", fg="white")
        self.root.update()
        try:
            mix.build(take_folder)
            self.status.configure(text=f"Saved: takes/{take_folder.name}    SPACE for a new take")
        except Exception as error:
            self.status.configure(text=f"Recording saved, voices failed: {error}", fg="#ff6666")

    def close(self):
        """
        Saves a running take before the window goes away.
        """
        if self.recorder:
            self.recorder.stop()
        self.root.destroy()


if __name__ == "__main__":
    main_window = tk.Tk()
    Window(main_window)
    main_window.mainloop()
