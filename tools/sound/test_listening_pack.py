import unittest

import numpy as np

from dynamics import integrated_lufs
from listening_pack import alternating_pair, prepare_clip, RATE, TARGET_LUFS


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

    def test_real_and_candidate_alternate_in_stereo(self):
        time = np.arange(RATE) / RATE
        real = np.sin(2 * np.pi * 240 * time)[:, None]
        candidate = np.column_stack([np.cos(2 * np.pi * 120 * time)] * 2)
        pair = alternating_pair(real, candidate)
        step = RATE + RATE // 3
        self.assertEqual(pair.shape, (4 * RATE + RATE, 2))
        np.testing.assert_allclose(pair[:RATE, 0], prepare_clip(real, True)[:, 0])
        np.testing.assert_allclose(pair[step:step + RATE], prepare_clip(candidate, True))
        np.testing.assert_array_equal(pair[:step + RATE], pair[2 * step:])
        np.testing.assert_array_equal(pair[RATE:step], np.zeros((step - RATE, 2)))


if __name__ == "__main__":
    unittest.main()
