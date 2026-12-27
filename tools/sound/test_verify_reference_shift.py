import unittest

from verify_reference_shift import verify_shift


class ReferenceShiftTest(unittest.TestCase):
    def test_gear_ratio_accounts_for_speed_change(self):
        rows = [{"audio_s": time, "candidate_rpm": rpm, "candidate_margin_db": 4}
                for time, rpm in zip(range(6), (5980, 6000, 6020, 4180, 4200, 4220))]
        self.assertTrue(verify_shift(rows, (0, 2), (3, 5), 3, 2, 1.05, 0.02)[-1])
        self.assertFalse(verify_shift(rows, (0, 2), (3, 5), 3, 2, 1, 0.02)[-1])

    def test_ambiguous_candidates_do_not_support_verification(self):
        rows = [{"audio_s": time, "candidate_rpm": 6000, "candidate_margin_db": 0.5}
                for time in range(6)]
        with self.assertRaises(ValueError):
            verify_shift(rows, (0, 2), (3, 5), 3, 2, 1, 0.05)


if __name__ == "__main__":
    unittest.main()
