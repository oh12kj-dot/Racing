import unittest

import numpy as np

from passby import doppler_comparison, pass_windows


class PassByTests(unittest.TestCase):
    def test_identifies_pass_and_matches_theoretical_pitch_ratio(self):
        t = np.arange(-2, 2, 0.01)
        r = np.hypot(37, 40 * t)
        visits = list(pass_windows(t, r))
        self.assertEqual(len(visits), 1)
        self.assertAlmostEqual(r[visits[0][1]], 37)
        radial = 40**2 * t / r
        ratio = 343 / (343 + radial)
        expected, observed = doppler_comparison(t, r, np.array([-0.75, 0.75]), t, ratio)
        self.assertGreater(observed, 1)
        self.assertAlmostEqual(observed / expected, 1, delta=0.001)

    def test_discards_incomplete_pass(self):
        t = np.arange(-2, 0.5, 0.01)
        r = np.hypot(37, 40 * t)
        self.assertFalse(list(pass_windows(t, r)))


if __name__ == "__main__":
    unittest.main()
