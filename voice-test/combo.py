"""
Transcribes each speaker turn separately with Whisper.

Usage: python combo.py <wav> <turns.txt> <out.txt>
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import soundfile as sf

PROJECT = Path(__file__).parent.parent
WHISPER = PROJECT / "tools/whisper/bin/Release/whisper-cli.exe"
MODEL = PROJECT / "models/ggml-large-v3-q5_0.bin"
EXAMPLE = ("Ok so, j'ai pushé mon code, pis le build a crashé. I think it's a race condition, "
           "mais chu pas sûr. Can you check it tonight? Ouais, ça marche.")
MERGE_GAP_SECONDS = 1.0
PADDING_SECONDS = 0.15


def merge_turns(turns):
    """
    Joins pieces of the same speaker that are close together.
    """
    merged = []
    for start, end, speaker in sorted(turns):
        previous = next((turn for turn in reversed(merged) if turn[2] == speaker), None)
        if previous and start - previous[1] < MERGE_GAP_SECONDS:
            previous[1] = max(previous[1], end)
        else:
            merged.append([start, end, speaker])
    return merged


def main():
    """
    Cuts the audio by turn, runs Whisper once on all the cuts, prints the lines.
    """
    audio, rate = sf.read(sys.argv[1], dtype="float32")
    pattern = r"\[([\d.]+) - ([\d.]+)\] (\d+)"
    found = re.findall(pattern, Path(sys.argv[2]).read_text())
    turns = merge_turns([(float(start), float(end), int(who)) for start, end, who in found])
    lines = []
    with tempfile.TemporaryDirectory() as folder:
        command = [str(WHISPER), "-m", str(MODEL), "-l", "fr", "-nt", "-otxt",
                   "--prompt", EXAMPLE]
        for index, (start, end, speaker) in enumerate(turns):
            first = max(0, int((start - PADDING_SECONDS) * rate))
            clip_path = Path(folder) / f"{index}.wav"
            sf.write(clip_path, audio[first:int((end + PADDING_SECONDS) * rate)], rate)
            command += ["-f", str(clip_path)]
        subprocess.run(command, check=True, capture_output=True)
        for index, (start, end, speaker) in enumerate(turns):
            text = (Path(folder) / f"{index}.wav.txt").read_text(encoding="utf-8")
            lines.append(f"[{start:.2f} - {end:.2f}] {speaker}: {' '.join(text.split())}")
    Path(sys.argv[3]).write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
