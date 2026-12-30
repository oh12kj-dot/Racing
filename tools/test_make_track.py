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
        corner = make_track.Corner((0, 250), (0, 0), (500, 0), 40)
        self.assertEqual(points[0], (corner.exit[0] + 240, 0.0, 0.0))
        self.assertTrue(track["closed"])
        self.assertEqual(track["start_finish"], 0.0)
        self.assertEqual(len(track["sections"]), len(points))
        gap = [math.dist(a, b) for a, b in zip(points, points[1:] + points[:1])]
        self.assertGreater(min(gap), 0.0)
        self.assertLessEqual(max(gap), 10.0)
        self.assertLessEqual(max(gap) / min(gap), 1.5)

    def test_corner_joins_have_continuous_heading_and_curvature(self):
        step = 0.02

        def curvature(a, b, c):
            return 2 * make_track.orientation(a, b, c) / (
                math.dist(a, b) * math.dist(b, c) * math.dist(a, c)
            )

        for turn in (math.radians(12), math.radians(-90), math.radians(142)):
            with self.subTest(turn=turn):
                corner = make_track.Corner(
                    (-500, 0), (0, 0), (500 * math.cos(turn), 500 * math.sin(turn)), 40
                )
                joins = (
                    (0.0, 0.0),
                    (corner.ramp, corner.sign / 40),
                    (corner.ramp + corner.arc, corner.sign / 40),
                    (corner.length, 0.0),
                )

                def at(distance):
                    if distance < 0.0:
                        return make_track.along(corner.entry, corner.incoming, distance)
                    if distance > corner.length:
                        return make_track.along(
                            corner.exit, corner.outgoing, distance - corner.length
                        )
                    return corner.point(distance)

                for station, expected in joins:
                    a, b, c, d, e = [at(station + step * n) for n in (-2, -1, 0, 1, 2)]
                    self.assertAlmostEqual(math.dist(b, c), step, places=6)
                    self.assertAlmostEqual(math.dist(c, d), step, places=6)
                    before = make_track.unit(make_track.subtract(c, b))
                    after = make_track.unit(make_track.subtract(d, c))
                    self.assertLess(math.dist(before, after), 0.0006)
                    self.assertAlmostEqual(curvature(a, b, c), expected, delta=0.0003)
                    self.assertAlmostEqual(curvature(b, c, d), expected, delta=0.0003)
                    self.assertAlmostEqual(curvature(c, d, e), expected, delta=0.0003)

    def test_nearly_straight_control_vertices_can_have_a_zero_length_ramp(self):
        self.design['start_m'] = 120
        self.design["vertices"] = [
            [0, 0, 40], [250, 0, 40], [251, 5e-324, 40], [500, 1e-16, 40],
            [500, 250, 40], [0, 250, 40],
        ]
        points = make_track.generate(self.design)["track"]["centerline"]
        self.assertTrue(all(math.isfinite(value) for point in points for value in point.values()))
        self.assertGreater(len(points), 150)

    def test_rejects_overlapping_tangencies(self):
        self.design["vertices"][0][2] = 230
        with self.assertRaisesRegex(ValueError, "tangent cuts overlap"):
            make_track.generate(self.design)

    def test_can_sample_at_a_tighter_spacing(self):
        default = make_track.generate(self.design)["track"]["centerline"]
        self.design["max_point_spacing_m"] = 6
        dense = make_track.generate(self.design)["track"]["centerline"]
        self.assertGreater(len(dense), len(default))
        self.assertEqual(dense[0], default[0])
        self.design["max_point_spacing_m"] = 0
        with self.assertRaisesRegex(ValueError, "max_point_spacing_m must be positive"):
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
