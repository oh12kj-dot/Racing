import unittest

import numpy as np

from dynamics import integrated_lufs
from listening_pack import prepare_clip, RATE, TARGET_LUFS


class ListeningPackTests(unittest.TestCase):
    def test_gain_match_preserves_timing_and_fades_edges(self):
        samples = np.sin(np.arange(RATE * 4) * 2 * np.pi * 300 / RATE + 1)[:, None]
        clip = prepare_clip(samples, normalize=True)
        self.assertEqual(clip.shape, samples.shape)
        self.assertEqual(clip[0, 0], 0)
        self.assertEqual(clip[-1, 0], 0)
        self.assertAlmostEqual(integrated_lufs(clip, RATE), TARGET_LUFS, places=2)
        gain = clip[RATE, 0] / samples[RATE, 0]
        np.testing.assert_allclose(clip[RATE:RATE * 2], samples[RATE:RATE * 2] * gain)

    def test_silence_cannot_be_matched(self):
        with self.assertRaises(ValueError):
            prepare_clip(np.zeros((RATE * 4, 1)), normalize=True)


if __name__ == "__main__":
    unittest.main()
