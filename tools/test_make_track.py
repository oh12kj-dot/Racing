"""Focused checks for the track geometry input and control point invariants."""
import importlib.util
import math
from pathlib import Path
import unittest


SPEC = importlib.util.spec_from_file_location(
    "make_track", Path(__file__).with_name("tracks") / "make_track.py"
)
make_track = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(make_track)


class MakeTrackTests(unittest.TestCase):
    def setUp(self):
        self.design = {
            "name": "Fixture Loop",
            "vertices": [[0, 0, 40], [500, 0, 40], [500, 250, 40], [0, 250, 40]],
            "start_m": 240,
            "width_m": 14,
            "elevation": [[0, 0], [0.5, 12], [1, 0]],
        }

    def test_track_starts_on_the_authored_straight_and_closes(self):
        first = make_track.generate(self.design)
        self.assertEqual(first, make_track.generate(self.design))
        track = first["track"]
        points = [tuple(p.values()) for p in track["centerline"]]
        self.assertEqual(points[0], (280.0, 0.0, 0.0))
        self.assertTrue(track["closed"])
        self.assertEqual(track["start_finish"], 0.0)
        self.assertEqual(len(track["sections"]), len(points))
        gap = [math.dist(a, b) for a, b in zip(points, points[1:] + points[:1])]
        self.assertGreater(min(gap), 0.0)
        self.assertLessEqual(max(gap), 10.0)
        self.assertLessEqual(max(gap) / min(gap), 1.5)

    def test_rejects_overlapping_tangencies(self):
        self.design["vertices"][0][2] = 230
        with self.assertRaisesRegex(ValueError, "tangent cuts overlap"):
            make_track.generate(self.design)

    def test_rejects_crossing_centerline(self):
        self.design["vertices"] = [[0, 0, 20], [500, 500, 20], [0, 500, 20], [500, 0, 20]]
        with self.assertRaisesRegex(ValueError, "centerline segments .* intersect"):
            make_track.generate(self.design)

    def test_rejects_an_open_elevation_profile(self):
        self.design["elevation"][-1][1] = 1
        with self.assertRaisesRegex(ValueError, "same height"):
            make_track.generate(self.design)


if __name__ == "__main__":
    unittest.main()
