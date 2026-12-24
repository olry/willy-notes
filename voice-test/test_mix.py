"""
Checks the fake meeting builder with made-up sound.
"""
import json
import tempfile
import unittest
from pathlib import Path

import numpy as np
import soundfile as sf

import mix


class MixTest(unittest.TestCase):
    """
    Covers where turns are placed and what is written to disk.
    """

    def test_a_normal_turn_waits_for_everyone_to_finish(self):
        """
        The third turn must wait for the long first one, not the short second.
        """
        starts = mix.place_turns([10, 1, 2], [False, True, False], 5)
        self.assertAlmostEqual(starts[2], starts[0] + 10 + mix.PAUSE_SECONDS)

    def test_an_interruption_never_covers_more_than_half_of_the_previous_turn(self):
        """
        A huge overlap setting is limited by the previous turn's length.
        """
        starts = mix.place_turns([2, 2], [False, True], 60)
        self.assertAlmostEqual(starts[1], starts[0] + 1)

    def test_a_take_becomes_a_mix_where_the_real_sound_overlaps(self):
        """
        Silence around each turn is dropped and the empty turn disappears.
        """
        rate = 48000
        tone = 0.3 * np.sin(2 * np.pi * 200 * np.arange(rate * 2) / rate)
        silence = np.zeros(rate)
        raw = np.concatenate([silence, tone, silence, silence, tone, silence, silence])
        marks = [{"speaker": 1, "start": 0, "interrupts": False},
                 {"speaker": 2, "start": 4, "interrupts": True},
                 {"speaker": 3, "start": 8, "interrupts": False}]
        with tempfile.TemporaryDirectory() as folder:
            sf.write(Path(folder) / "raw.wav", raw, rate)
            (Path(folder) / "marks.json").write_text(json.dumps(marks))
            mix.build(folder, 0.5)
            truth = json.loads((Path(folder) / "truth.json").read_text())
            mixed, mixed_rate = sf.read(Path(folder) / "mixed.wav")
        self.assertEqual([turn["speaker"] for turn in truth], [1, 2])
        self.assertAlmostEqual(truth[0]["end"] - truth[1]["start"], 0.5, delta=0.05)
        self.assertGreater(np.abs(mixed).max(), 0.2)


if __name__ == "__main__":
    unittest.main()
