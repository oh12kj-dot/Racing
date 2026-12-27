"""Tests of tools/perf/check_budget.py: the shape check and the comparison, and the budget in the repository."""
import copy
import importlib.util
import json
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("check_budget", REPO / "tools/perf/check_budget.py")
cb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cb)

GOOD = {
    "about": "x", "measured": {"commit": "a", "machine": "b", "date": "c"},
    "scenes": {s: dict(gpu_ms=14.0, gpu_p95_ms=18.0, game_p95_ms=9.0, frames_over_33ms=2, vram_mb=4000) for s in cb.SCENES},
    "startup": dict(race_warm_s=20, race_fresh_s=30, garage_warm_s=15), "package": {"size_mb": 3000},
}


class Budget(unittest.TestCase):
    def test_repository_budget(self):
        self.assertEqual(cb.form(json.loads(cb.BUDGET.read_text("utf-8"))), [])

    def test_shape(self):
        self.assertEqual(cb.form(GOOD), [])
        for path, value in ((("scenes", "S3", "gpu_ms"), None), (("scenes", "S3", "gpu_ms"), "14"), (("startup", "race_warm_s"), -1),
                            (("scenes", "S1", "frames_over_33ms"), 1.5), (("package", "size_mb"), True), (("scenes", "S2"), None),
                            (("measured", "commit"), ""), (("scenes", "S9"), {}), (("startup", "extra"), 1)):
            b = copy.deepcopy(GOOD)
            at = b
            for k in path[:-1]:
                at = at[k]
            at[path[-1]] = value
            self.assertTrue(cb.form(b), path)
        for k in GOOD:
            b = copy.deepcopy(GOOD)
            del b[k]
            self.assertTrue(cb.form(b), k)

    def test_compare(self):
        got = {"scenes": copy.deepcopy(GOOD["scenes"]), "startup": dict(GOOD["startup"]), "package": {"size_mb": 3000}}
        self.assertEqual({r[3] for r in cb.compare(GOOD, got)}, {"ok"})  # exactly on the limit is within it
        got["scenes"]["S4"]["gpu_ms"] = 14.01
        del got["startup"]["race_fresh_s"]
        bad = {r[0]: r[3] for r in cb.compare(GOOD, got) if r[3] != "ok"}
        self.assertEqual(bad, {"scenes.S4.gpu_ms": "OVER", "startup.race_fresh_s": "not measured"})


if __name__ == "__main__":
    unittest.main()
