import unittest

import numpy as np

from shift_envelope import duration_ms


class ShiftEnvelopeTests(unittest.TestCase):
    def test_detects_cut_and_blip_lengths(self):
        levels = np.full(100, -18.0)
        levels[50:57] = -27
        self.assertEqual(duration_ms(levels, "up"), 70)
        levels[50:57] = -12
        self.assertEqual(duration_ms(levels, "down"), 70)

    def test_sustained_change_is_not_a_shift_event(self):
        levels = np.full(100, -18.0)
        levels[50:] = -27
        self.assertIsNone(duration_ms(levels, "up"))


if __name__ == "__main__":
    unittest.main()
