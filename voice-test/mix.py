"""
Turns a recorded take into a fake meeting.

Each turn is cut out, given its speaker's voice, and laid on one track.
Usage: python mix.py takes/<name> [overlap seconds]
"""
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf
from pedalboard import PitchShift

VOICE_SEMITONES = {1: 0, 2: -4, 3: 4}
PAUSE_SECONDS = 0.3
FRAME_SECONDS = 0.02
SPEECH_SHARE_OF_PEAK = 0.05


def trim_silence(clip, sample_rate):
    """
    Removes the quiet parts at both ends of a clip.

    Without this, two turns could overlap only in their silence.
    """
    frame_size = int(sample_rate * FRAME_SECONDS)
    frame_count = len(clip) // frame_size
    if frame_count == 0:
        return clip[:0]
    frames = clip[:frame_count * frame_size].reshape(frame_count, frame_size)
    loudness = np.sqrt((frames ** 2).mean(axis=1))
    if loudness.max() == 0:
        return clip[:0]
    loud_frames = np.flatnonzero(loudness > loudness.max() * SPEECH_SHARE_OF_PEAK)
    return clip[loud_frames[0] * frame_size:(loud_frames[-1] + 1) * frame_size]


def place_turns(durations, interruptions, overlap_seconds):
    """
    Decides when each turn starts, in seconds.

    An interruption starts before the previous turn ends, but never covers
    more than half of it.
    """
    starts = []
    previous_end = 0.0
    previous_duration = 0.0
    for duration, interrupts in zip(durations, interruptions):
        if interrupts and starts:
            start = previous_end - min(overlap_seconds, previous_duration / 2)
        else:
            latest_end = max((s + d for s, d in zip(starts, durations)), default=0.0)
            start = latest_end + PAUSE_SECONDS
        starts.append(start)
        previous_end = start + duration
        previous_duration = duration
    return starts


def build(take_folder, overlap_seconds=1.0):
    """
    Writes mixed.wav and truth.json, which says who talks when in the mix.
    """
    take_folder = Path(take_folder)
    audio, sample_rate = sf.read(take_folder / "raw.wav", dtype="float32")
    marks = json.loads((take_folder / "marks.json").read_text(encoding="utf-8"))
    cuts = [int(mark["start"] * sample_rate) for mark in marks] + [len(audio)]

    turns = []
    for mark, cut_start, cut_end in zip(marks, cuts, cuts[1:]):
        clip = trim_silence(audio[cut_start:cut_end], sample_rate)
        if len(clip) == 0:
            continue
        semitones = VOICE_SEMITONES[mark["speaker"]]
        if semitones:
            clip = PitchShift(semitones=semitones)(clip, sample_rate)
        turns.append((mark, clip))
    if not turns:
        raise ValueError("no sound in this take, check the microphone")

    durations = [len(clip) / sample_rate for mark, clip in turns]
    interruptions = [mark["interrupts"] for mark, clip in turns]
    starts = place_turns(durations, interruptions, overlap_seconds)

    total_seconds = max(start + duration for start, duration in zip(starts, durations))
    mixed = np.zeros(int(total_seconds * sample_rate) + sample_rate, dtype="float32")
    truth = []
    for (mark, clip), start, duration in zip(turns, starts, durations):
        position = int(start * sample_rate)
        mixed[position:position + len(clip)] += clip
        truth.append({"speaker": mark["speaker"], "start": round(start, 3),
                      "end": round(start + duration, 3)})

    mixed /= max(1.0, float(np.abs(mixed).max()))
    sf.write(take_folder / "mixed.wav", mixed, sample_rate)
    (take_folder / "truth.json").write_text(json.dumps(truth, indent=2), encoding="utf-8")


if __name__ == "__main__":
    build(sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 1.0)
