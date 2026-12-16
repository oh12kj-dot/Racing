import unittest
from math import cos, sin, radians
from road_metrology import Mark, register, pair_errors, standardize, angular_error


class RoadMetrologyTest(unittest.TestCase):
    def setUp(self):
        p = [(10, 100), (150, 100), (4, 70), (156, 70), (80, 105), (73, 37), (90, 40)]
        keys = ["frame.left", "frame.right", "frame.body_left", "frame.body_right",
                "frame.ground", "lamp_left.inner_top", "lamp_right.inner_top"]
        self.points = dict(zip(keys, [Mark(*x, 2) for x in p], strict=True))

    def test_longitudinal_ground_datum_is_not_body_line(self):
        # A low ground row must be retained when available; an explicit
        # body-line origin is used only when no genuine contact is visible.
        x = self.points["lamp_left.inner_top"]
        self.assertGreater(register(self.points, "front").transform(x).y,
                           register(self.points, "front", True).transform(x).y)

    def test_same_part_rigid_scale_and_roll(self):
        a = radians(4)
        rotate = lambda p: Mark(4.3*(p.x*cos(a)-p.y*sin(a))+200,
                                4.3*(p.x*sin(a)+p.y*cos(a))+150, p.sigma*4.3)
        b = {k: rotate(p) for k,p in self.points.items()}
        d = pair_errors(standardize(self.points, "front", 1, False),
                        standardize(b, "front", 1, False))
        self.assertEqual(d["lamp_left"]["rmse_pct_scale"], 0)

    def test_shapes_are_not_independently_registered(self):
        b = dict(self.points)
        old = b["lamp_left.inner_top"]
        b["lamp_left.inner_top"] = Mark(old.x - 10, old.y, old.sigma)
        d = pair_errors(standardize(self.points, "front", 1, False),
                        standardize(b, "front", 1, False))
        self.assertAlmostEqual(d["lamp_left"]["rmse_pct_scale"], 6.579)
        self.assertEqual(d["lamp_right"]["rmse_pct_scale"], 0)

    def test_side_can_use_hub_based_datum_when_ground_is_occluded(self):
        b = {k:p for k,p in self.points.items() if k != "frame.ground"}
        with self.assertRaises(ValueError):
            register(b, "side")
        self.assertEqual(register(b, "side", True).transform(b["frame.left"]).y, 0.)

    def test_angles_wrap(self):
        self.assertEqual(angular_error(-177, 179), 4)


if __name__ == "__main__":
    unittest.main()
