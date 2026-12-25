import unittest

import numpy as np

from dynamics import integrated_lufs, load_loudness, loudness_blocks, true_peak_dbtp


class DynamicsTests(unittest.TestCase):
    def test_one_khz_stereo_level_and_gain(self):
        rate = 48000
        wave = 0.1 * np.sin(2 * np.pi * 1000 * np.arange(rate) / rate)
        stereo = np.column_stack((wave, wave))
        self.assertAlmostEqual(integrated_lufs(stereo, rate), -20.0, delta=0.12)
        self.assertAlmostEqual(integrated_lufs(stereo * 0.5, rate), -26.02, delta=0.12)
        centers, energy = loudness_blocks(stereo, rate)
        self.assertAlmostEqual(centers[0], 0.2)
        self.assertAlmostEqual(centers[1] - centers[0], 0.1)
        self.assertTrue(np.all(energy > 0))

    def test_intersample_peak_of_shifted_tone(self):
        time = np.arange(4800)
        audio = (0.7 * np.sin(2 * np.pi * (time + 0.5) / 4))[:, None]
        audio[:240, 0] *= np.linspace(0, 1, 240)
        audio[-240:, 0] *= np.linspace(1, 0, 240)
        self.assertAlmostEqual(true_peak_dbtp(audio), 20 * np.log10(0.7), delta=0.1)

    def test_silence_is_negative_infinity(self):
        silence = np.zeros((48000, 1))
        self.assertEqual(integrated_lufs(silence, 48000), -np.inf)
        self.assertEqual(true_peak_dbtp(silence), -np.inf)

    def test_load_difference_uses_complete_400_ms_blocks(self):
        rate = 48000
        time = np.arange(rate * 2) / rate
        audio = (0.1 * np.sin(2 * np.pi * 1000 * time) * np.where(time < 1, 2, 1))[:, None]
        step = time[::480]
        rpm = np.full(len(step), 4500)
        taps = np.column_stack((step, rpm, np.ones_like(step), step < 1,
                                np.ones_like(step), np.ones_like(step), np.zeros_like(step), rpm))
        _, take, lift, difference = load_loudness(audio, rate, taps, 7500)[1]
        self.assertGreater(take, 0)
        self.assertGreater(lift, 0)
        self.assertAlmostEqual(difference, 6.02, places=1)


if __name__ == "__main__":
    unittest.main()
