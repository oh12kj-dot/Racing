"""Tests of tools/check/run_checks.py: what a stored result is worth, and which checks a change calls for."""
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "tools/check"))
spec = importlib.util.spec_from_file_location("run_checks", REPO / "tools/check/run_checks.py")
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)


class Checks(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.repo = Path(t.name).resolve() / "r"
        (self.repo / "a").mkdir(parents=True)
        (self.repo / "a/x.txt").write_text("1", "utf-8")
        (self.repo / "b.txt").write_text("1", "utf-8")
        for c in (["init", "-q"], ["add", "."], ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]):
            subprocess.run(["git", "-C", str(self.repo), *c], check=True, capture_output=True)
        for name, v in (("REPO", self.repo), ("CACHE", self.repo / "cache")):
            p = patch.object(rc, name, v)
            p.start()
            self.addCleanup(p.stop)

    def test_every_check_has_a_function_and_a_level(self):
        self.assertEqual({row[0] for row in rc.CHECKS}, set(rc.DO))
        self.assertTrue(all(row[1] in rc.LEVELS and row[2] in ("text", "cpu", "gpu", "alone") for row in rc.CHECKS))

    def test_the_key_follows_the_bytes_on_disk(self):
        first = rc.tree_key("a")
        (self.repo / "b.txt").write_text("2", "utf-8")
        self.assertEqual(rc.tree_key("a"), first)  # not an input
        (self.repo / "a/x.txt").write_text("2", "utf-8")
        second = rc.tree_key("a")
        self.assertNotEqual(second, first)
        (self.repo / "a/x.txt").write_text("3", "utf-8")
        self.assertNotEqual(rc.tree_key("a"), second)  # both uncommitted
        (self.repo / "a/x.txt").write_text("1", "utf-8")
        self.assertEqual(rc.tree_key("a"), first)
        (self.repo / "a/new.txt").write_text("", "utf-8")
        self.assertNotEqual(rc.tree_key("a"), first)  # a file git does not know yet
        with_new = rc.tree_key("a")
        self.git("add", ".")
        self.git("commit", "-qm", "the same bytes")
        self.assertEqual(rc.tree_key("a"), with_new)
        (self.repo / "a/new.txt").unlink()
        self.assertEqual(rc.tree_key("a"), first)

    def git(self, *a):
        subprocess.run(["git", "-C", str(self.repo), "-c", "user.name=t", "-c", "user.email=t@t", *a], check=True, capture_output=True)

    def test_the_token_that_packaging_writes_is_no_change(self):
        ini = self.repo / "ue/Config/DefaultEngine.ini"
        ini.parent.mkdir(parents=True)
        ini.write_text("[A]\nx=1\n", "utf-8")
        self.git("add", ".")
        self.git("commit", "-qm", "ini")
        first = rc.tree_key("ue/Config")
        ini.write_text("[A]\nx=1\nSecurityToken=abc\n", "utf-8")
        self.assertEqual(rc.tree_key("ue/Config"), first)
        ini.write_text("[A]\nx=2\nSecurityToken=abc\n", "utf-8")
        self.assertNotEqual(rc.tree_key("ue/Config"), first)

    def test_a_package_of_another_source_is_refused(self):
        root = self.repo / "a/Windows"
        root.mkdir()
        self.assertIn("does not say", rc.made_from_here(root))
        key = self.repo / "a/SOURCE_KEY.txt"
        key.write_text(rc.source_key() + "\n", "ascii")
        self.assertEqual(rc.made_from_here(root, None), "")
        (self.repo / "crates").mkdir()
        (self.repo / "crates/a.rs").write_text("x", "utf-8")
        self.assertIn("another source", rc.made_from_here(root))

    def test_a_package_key_sees_every_file(self):
        root = self.repo / "pkg"
        (root / "Audio").mkdir(parents=True)
        (root / "Audio/1.wav").write_bytes(b"1")
        (root / "a.exe").write_bytes(b"1")
        one = rc.package_key(root)
        (root / "Audio/1.wav").unlink()
        self.assertNotEqual(rc.package_key(root), one)

    def run_one(self, results, fresh=False, lane="cpu", key=lambda *a: rc.tree_key("a")):
        """One check whose outcome is taken from a list; counts how often it really ran."""
        run = SimpleNamespace(o=SimpleNamespace(fresh=fresh), key=key)
        with patch.dict(rc.DO, {"options": lambda r: (results.pop(0), "")}), patch("builtins.print"):
            return rc.run_one(run, ("options", "quick", lane, "a", "", ""))

    def test_only_a_pass_is_reused(self):
        left = [False, True, True, False]
        self.assertFalse(self.run_one(left)["passed"])
        self.assertTrue(self.run_one(left)["passed"])  # the failure was not stored
        self.assertIn("same inputs", self.run_one(left)["note"])
        self.assertEqual(len(left), 2)
        self.run_one(left, fresh=True)
        self.assertEqual(len(left), 1)
        (self.repo / "a/x.txt").write_text("other", "utf-8")
        self.assertFalse(self.run_one(left)["passed"])

    def test_an_input_that_changes_meanwhile_is_a_failure(self):
        keys = ["1", "2"]
        self.assertFalse(self.run_one([True], key=lambda *a: keys.pop(0))["passed"])
        self.assertFalse(self.run_one([False], key=lambda *a: "2")["passed"])  # nothing was stored

    def test_a_text_check_always_runs(self):
        left = [True, False]
        self.assertTrue(self.run_one(left, lane="text")["passed"])
        self.assertFalse(self.run_one(left, lane="text")["passed"])

    def test_nothing_to_compare_is_not_a_pass(self):
        empty = self.repo / "empty"
        empty.mkdir()
        app = [sys.executable, "-X", "utf8", str(REPO / "tools/diagnostics/visual_check/app_checks.py"), "flowdiff"]
        self.assertEqual(subprocess.run([*app, str(empty), str(empty)], capture_output=True).returncode, 1)
        for i in "12":
            (self.repo / i / "views/dry").mkdir(parents=True)
        look = [sys.executable, "-X", "utf8", str(REPO / "tools/diagnostics/visual_check/visual_check.py"), "check"]
        for more in ([], ["--set", "all"], ["--set", "quick"]):
            self.assertEqual(subprocess.run([*look, str(empty), str(self.repo / "1"), str(self.repo / "2"), *more], capture_output=True).returncode, 1)

    def test_a_wrong_name_is_refused(self):
        r = subprocess.run([sys.executable, "-X", "utf8", str(REPO / "tools/check/run_checks.py"), "--only", "speeed"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 2)

    def test_a_check_that_breaks_is_a_failure(self):
        self.assertFalse(self.run_one([])["passed"])

    def test_inputs(self):
        self.assertTrue(rc.touches("ue/Source tools", ["tools/x.py"]))
        self.assertTrue(rc.touches("Cargo.toml", ["Cargo.toml"]))
        self.assertFalse(rc.touches("ue/Source", ["ue/SourceX/a.cpp", "crates/a.rs"]))

    def test_recorded_digests(self):
        d = json.loads((REPO / "tools/check/digests.json").read_text("utf-8"))
        self.assertEqual((len(d["product"]), set(d["app"])), (7, {"S1", "S2", "S3", "S4"}))


if __name__ == "__main__":
    unittest.main()
