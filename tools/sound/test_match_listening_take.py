import unittest

import numpy as np

from match_listening_take import match_take


class MatchListeningTakeTest(unittest.TestCase):
    def setUp(self):
        time = np.arange(201) / 100
        self.taps = np.column_stack([
            time, 3000 + 1000 * time, np.ones_like(time), np.full_like(time, 0.9),
            np.full_like(time, 3), np.ones_like(time), np.zeros_like(time), 3000 + 1000 * time,
        ])
        self.reference = np.array([[5, 3500, 0.9, 3], [6, 4500, 0.9, 3]])

    def test_matches_contiguous_take_at_recorded_rpm(self):
        self.taps[:, 1] *= 1.2
        start, rpm, load, gears = match_take(self.reference, self.taps, cabin=True)
        self.assertAlmostEqual(start, 0.5)
        self.assertAlmostEqual(rpm, 0)
        self.assertAlmostEqual(load, 0)
        np.testing.assert_array_equal(gears, [3, 3])

    def test_rejects_wrong_view_load_and_gap(self):
        self.assertIsNone(match_take(self.reference, self.taps, cabin=False))
        self.taps[:, 3] = 0.1
        self.assertIsNone(match_take(self.reference, self.taps, cabin=True))
        self.taps[:, 3] = 0.9
        self.assertIsNone(match_take(self.reference, np.delete(self.taps, [100, 101], axis=0), cabin=True))

    def test_requires_gear_by_default(self):
        self.reference[:, 3] = 2
        self.assertIsNone(match_take(self.reference, self.taps, cabin=True))
        self.assertIsNotNone(match_take(self.reference, self.taps, cabin=True, allow_gear_difference=True))
