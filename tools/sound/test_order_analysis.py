"""Synthetic signals with known crank phase and firing frequencies."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from order_analysis import analyze_capture, candidate_reference_rpm, centroid_hz, crank_cycles, order_spectrum, read_taps


class OrderAnalysisTest(unittest.TestCase):
    def test_ue_capture_trace_can_be_utf16(self):
        with TemporaryDirectory() as temporary:
            path = Path(temporary) / "mix.wav.txt"
            trace = "car_name=マスタング\n" + "".join(
                f"engine_tap audio_s={time} car=4 style=2 rpm=2900 recorded_rpm=3000 "
                "dop=1.05 load=1 gear=2 cabin=0 range=35\n" for time in (0, 0.01)
            )
            for encoding in ("utf-16", "utf-8"):
                path.write_text(trace, encoding=encoding)
                taps = read_taps(path, 4)
                np.testing.assert_array_equal(taps[:, 0], [0, 0.01])
                np.testing.assert_array_equal(taps[:, 7], [3000, 3000])

    def test_accelerating_v8_retains_known_half_orders(self):
        rate = 48000
        rpm = np.linspace(2600, 5400, rate // 3)
        phase = 2 * np.pi * crank_cycles(rpm, rate)
        signal = np.sin(4 * phase) + 0.25 * np.sin(1.5 * phase) + 0.4 * np.sin(8 * phase)
        orders, db, below = order_spectrum(signal[:, None], rpm, rate, 8)
        self.assertEqual((orders[0], orders[-1]), (0.5, 12))
        for order, amplitude in ((1.5, 0.25), (4, 1), (8, 0.4)):
            self.assertAlmostEqual(float(db[orders == order][0]), 20 * np.log10(amplitude), delta=0.15)
        self.assertAlmostEqual(below, 20 * np.log10(0.25), delta=0.15)

    def test_reference_candidate_matches_known_v8_rpm(self):
        rate = 48000
        rpm = 4160
        phase = 2 * np.pi * np.arange(rate // 4) / rate * rpm / 60
        signal = np.sin(4 * phase) + 0.55 * np.sin(8 * phase) + 0.35 * np.sin(12 * phase)
        candidate, margin = candidate_reference_rpm(signal[:, None], rate, 8, 900, 7500)
        self.assertAlmostEqual(candidate, rpm, delta=rpm * 0.01)
        self.assertGreater(margin, 2)

    def test_pitch_compensates_moving_rpm_and_doppler(self):
        rate = 48000
        times = np.arange(rate // 2) / rate
        rpm = 3600 + times * 5000
        doppler = 1.13 - times * 0.4
        phase = 2 * np.pi * crank_cycles(rpm * doppler, rate)
        signal = np.sin(4 * phase * 1.006)[:, None]
        taps = np.column_stack((times, rpm, doppler, np.tile((1, 3, 0, 35), (len(times), 1)), rpm))
        rows = list(analyze_capture(signal, rate, taps[::480], 8))
        self.assertGreater(len(rows), 0)
        for row in rows:
            self.assertAlmostEqual(row[10], 0.6, delta=0.10)
            self.assertAlmostEqual(row[11], 0.6, delta=0.10)

    def test_centroid_excludes_frequencies_above_comparison_band(self):
        rate = 48000
        time = np.arange(rate // 4) / rate
        signal = np.sin(2 * np.pi * 1600 * time) + np.sin(2 * np.pi * 16000 * time)
        self.assertAlmostEqual(centroid_hz(signal[:, None], rate), 1600, delta=2)

    def test_silence_produces_no_reference_candidate(self):
        result = candidate_reference_rpm(np.zeros((12000, 1)), 48000, 8, 900, 7500)
        self.assertTrue(np.all(np.isnan(result)))


if __name__ == "__main__":
    unittest.main()
