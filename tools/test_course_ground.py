"""The numbers of tools/diagnostics/course_ground/ground.py on pictures whose answer is known."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

import numpy as np
try:
    from PIL import Image
    import scipy  # noqa: F401  (ground.py needs it)
except ImportError as e:  # CI has numpy only; the pictures are taken and measured on the PC
    raise unittest.SkipTest(f"no {e.name} here")

SPEC = importlib.util.spec_from_file_location("ground", Path(__file__).parent / "diagnostics/course_ground/ground.py")
G = importlib.util.module_from_spec(SPEC); SPEC.loader.exec_module(G)


class Ground(unittest.TestCase):
    def setUp(self):
        self.rng = np.random.default_rng(1)

    def test_seam_step(self):
        idm = np.full((300, 300), G.NAMES.index("road"), np.int16); idm[:, 150:] = G.NAMES.index("runoff")
        img = np.full((300, 300, 3), .1, np.float32); img[:, 150:] *= 1.5
        got = G.seams(img, idm)["road/runoff"]
        self.assertAlmostEqual(got["step"], 1.5, 2); self.assertAlmostEqual(got["R_G"], 1., 2); self.assertAlmostEqual(got["own"], 1., 2)

    def test_layer_colours_come_back(self):
        lin = np.array(list(G.LAYERS.values()), np.float32); lin = np.where(lin == np.float32(.2), .5, lin) * .95 + .05  # as the view shows them
        s = np.where(lin <= .0031308, lin * 12.92, 1.055 * lin ** (1 / 2.4) - .055)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "a.png"; Image.fromarray(np.rint(s[None] * 255).astype(np.uint8)).save(p)
            self.assertEqual(list(G.ids(p)[0]), list(range(len(G.NAMES))))

    def test_lines_found_only_when_there(self):
        y = .1 * (1 + .03 * self.rng.standard_normal((400, 400))); m = np.ones(y.shape, bool)
        self.assertEqual(G.lines(y, m, .03)["lines"], 0)
        y[100:103, 80:220] *= .5
        self.assertEqual(G.lines(y, m, .03)["lines"], 1)

    def test_repeat_and_lattice(self):
        tile = self.rng.random((43, 43)); y = np.tile(tile, (8, 8))[:300, :300] + .5; m = np.ones(y.shape, bool)
        r = G.autocorr(G.flat(y, m, 1., 40.), m)
        self.assertGreater(G.lattice(r, 43)["peak"], .8); self.assertLess(G.lattice(r, 34)["peak"], .3)
        x = np.arange(300); grid = 1 + .3 * np.sin(2 * np.pi * x / 10)[None, :] + .05 * self.rng.random((300, 300))
        self.assertGreater(G.comb(G.flat(grid, m, 1., 12.), m, 1., 10.)["over"], 20)

    def test_flicker(self):
        with tempfile.TemporaryDirectory() as d:
            for i in range(6):
                a = np.full((60, 60, 3), 100, np.uint8); a[:30] += np.uint8(10 * (i % 2)); Image.fromarray(a).save(Path(d) / f"b_v_{i:03d}.png")
            self.assertAlmostEqual(G.flicker(G.frames(d, "v"))[0]["all"]["R1"], 5., 2)


if __name__ == "__main__":
    unittest.main()
