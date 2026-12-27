import unittest

import numpy as np

from summarize_capture import summarize


class CaptureBandsTest(unittest.TestCase):
    def test_only_near_windows_in_band_are_included(self):
        columns = {
            "recorded_rpm": np.array([2625, 2725, 2625, 2926, 4500]),
            "load": np.array([0.8, 1.0, 0.1, 1.0, 0.04]),
            "range_m": np.array([25, 80, 30, 40, 30]),
            "centroid_hz": np.array([1200, 700, 1300, 1500, 1800]),
            "below_firing_db": np.array([-9, -11, -5, -15, -4]),
            "order_1.5_db": np.array([-12, -14, -10, -11, -8]),
            "order_4_db": np.zeros(5),
        }
        rows = list(summarize(columns, 7500, max_range=60))
        self.assertEqual(len(rows), 6)
        self.assertEqual(rows[0][:6], [2625, "load", 1, 1200.0, -9.0, "4 1.5"])
        self.assertEqual(rows[1][:6], [2625, "lift", 1, 1300.0, -5.0, "4 1.5"])
        self.assertEqual(rows[2][:3], [4500, "load", 0])
        self.assertEqual(rows[3][:3], [4500, "lift", 1])


if __name__ == "__main__":
    unittest.main()
