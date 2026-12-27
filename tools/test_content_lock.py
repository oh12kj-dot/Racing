"""Tests of tools/worktree/content_lock.py: one holder at a time, and the scripts that write assets ask for the mark."""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS / "worktree"))
import content_lock as lock  # noqa: E402

# Modules of tools/ue_python that the programs import; they do nothing on their own.
LIBRARIES = {"aoyama_environment", "build_gt3_composite", "build_gt3_optics", "build_livery", "ue_env"}
WRITES = re.compile(r"save_asset|save_loaded_asset|save_directory|save_current_level|import_asset_tasks|save_all|save_dirty")


class Lock(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.main = Path(t.name).resolve() / "main"
        self.a, self.b = (self.folder(n) for n in "ab")
        self.shared = self.main / "build/shared/ue-Content"
        self.shared.mkdir(parents=True)
        p = patch.object(lock, "branch", lambda here: "x")
        p.start()
        self.addCleanup(p.stop)

    def folder(self, name):
        """What git worktree add leaves behind, as far as this module looks."""
        d = self.main / "build" / f"wt-{name}"
        d.mkdir(parents=True)
        (d / ".git").write_text(f"gitdir: {(self.main / '.git/worktrees' / name).as_posix()}\n", "utf-8")
        return d

    def test_one_holder(self):
        self.assertIsNone(lock.holder(self.a))
        self.assertTrue(lock.take("first", self.a))
        self.assertTrue(lock.take("again", self.a))  # still mine
        self.assertFalse(lock.take("second", self.b))
        self.assertEqual(lock.holder(self.b)["why"], "first")
        self.assertFalse(lock.release(self.b))
        self.assertTrue(lock.release(self.a))
        self.assertTrue(lock.take("second", self.b))

    def test_require(self):
        with self.assertRaisesRegex(SystemExit, "held by nobody"):
            lock.require(self.shared / "x.uasset", self.a)
        lock.require(self.a / "private", self.a)  # not shared: no mark needed
        lock.take("b works", self.b)
        with self.assertRaisesRegex(SystemExit, "b works"):
            lock.require(self.shared, self.a)
        lock.require(self.shared, self.b)

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_a_junction_to_the_shared_folder_is_shared(self):
        link = self.a / "Content"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(self.shared)], check=True, capture_output=True)
        self.assertTrue(lock.shared(link, self.a))
        os.rmdir(link)

    def test_an_old_or_broken_mark_is_reported_not_removed(self):
        f = lock.lock_file(self.a)
        lock.take("old", self.a)
        m = json.loads(f.read_text("utf-8"))
        f.write_text(json.dumps({**m, "since": "2026-01-01T00:00:00"}), "utf-8")
        with patch.object(lock, "alive", lambda folder: 0):
            self.assertIn("OLD", lock.status(self.b))
        f.write_text("{", "utf-8")
        self.assertFalse(lock.take("x", self.b))
        self.assertIn("unreadable", lock.status(self.b))
        self.assertTrue(f.exists())

    def test_asset_scripts_ask(self):
        for p in sorted((TOOLS / "ue_python").glob("*.py")):
            text = p.read_text("utf-8")
            if WRITES.search(text) and p.stem not in LIBRARIES:
                self.assertIn("content_lock.require()", text, p.name)
        for name in ("render_race_speech", "render_venue_pa"):
            self.assertIn("content_lock.require(a.out)", (TOOLS / f"ue_build/{name}.py").read_text("utf-8"), name)


if __name__ == "__main__":
    unittest.main()
