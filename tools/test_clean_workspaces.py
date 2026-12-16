"""Host-only retention regressions. Never read a real shortcut or run rmtree."""

import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import clean_workspaces as clean


class DesktopRetention(unittest.TestCase):
    def setUp(self):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        self.repo = Path(stack.enter_context(tempfile.TemporaryDirectory())).resolve()
        self.dist = self.repo / "dist"
        self.dist.mkdir()
        stack.enter_context(patch.object(clean, "REPO", self.repo))
        stack.enter_context(patch.object(sys, "platform", "win32"))
        stack.enter_context(patch.dict(os.environ, {"SystemRoot": str(self.repo)}))
        self.lookup = stack.enter_context(patch.object(clean.subprocess, "run"))
        self.remove = stack.enter_context(patch.object(clean, "rmtree_force"))
        self.out = stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
        self.err = stack.enter_context(contextlib.redirect_stderr(io.StringIO()))
        self.canonical = self.package("RaceSpectator")
        self.current = self.package("RaceSpectator-racecraft-766c86da")
        self.sibling = self.package("RaceSpectator-racecraft-766c86da-old")
        self.point_to(self.current)

    def package(self, name, exe="RaceSpectator.exe"):
        path = self.dist / name / exe
        path.parent.mkdir(parents=True)
        path.write_bytes(b"fixture")
        return path

    def point_to(self, *paths):
        raw = json.dumps(list(map(str, paths)), ensure_ascii=False).encode("utf-8")
        self.lookup.return_value = subprocess.CompletedProcess([], 0, stdout=raw)

    def run_prune(self, *flags):
        with patch.object(sys, "argv", ["clean_workspaces.py", "prune-dist", *flags]):
            return clean.main()

    def kept(self):
        return {item["name"] for item in clean.dist_dirs(False) if item["kept"]}

    def test_live_package_not_prefix_and_no_local_pins_needed(self):
        self.assertEqual(self.kept(), {self.current.parent.name, self.canonical.parent.name})
        self.assertEqual(self.run_prune("--apply"), 0)
        self.assertEqual([c.args[0] for c in self.remove.call_args_list], [self.sibling.parent])
        manifests = self.repo / "build" / "retention-manifests"
        self.assertEqual([p.stem for p in manifests.iterdir()], [self.sibling.parent.name])

    def test_nested_public_target_and_unicode_survive(self):
        nested = self.package("別の 配布", "Game/Binaries/Win64/Viewer.exe")
        self.point_to(self.current, nested)
        self.assertEqual(self.kept(), {"RaceSpectator", self.current.parent.name, "別の 配布"})

    def test_external_checkout_or_similarly_named_folder_is_not_a_pin(self):
        other = self.repo / "dist-backup" / self.sibling.parent.name / self.sibling.name
        other.parent.mkdir(parents=True)
        other.write_bytes(b"fixture")
        self.point_to(other)
        self.assertEqual(self.kept(), {"RaceSpectator"})

    @unittest.skipUnless(os.name == "nt", "native case-insensitive desktop paths")
    def test_windows_case_and_parent_segments(self):
        link = self.sibling.parent / ".." / self.current.parent.name.upper() / self.current.name.lower()
        self.point_to(link)
        self.assertEqual(self.kept(), {"RaceSpectator", self.current.parent.name})

    def test_switch_during_manifest_keeps_new_and_prior_target(self):
        def rotate(path):
            self.assertEqual(path, self.sibling.parent)
            self.point_to(self.sibling)
            return {}

        with patch.object(clean, "manifest_for", side_effect=rotate):
            self.assertEqual(self.run_prune("--apply"), 0)
        self.remove.assert_not_called()
        self.assertIn("SKIP-PROTECTED", self.out.getvalue())

    def test_lost_visibility_during_manifest_aborts_instead_of_deleting(self):
        def lose_access(path):
            self.lookup.side_effect = subprocess.TimeoutExpired("lookup", 15)
            return {}

        with patch.object(clean, "manifest_for", side_effect=lose_access):
            self.assertEqual(self.run_prune("--apply"), 2)
        self.remove.assert_not_called()
        self.assertIn("blocked", self.err.getvalue())

    def test_missing_broken_or_unreadable_shortcuts_fail_closed(self):
        for targets in [(), ("",), ("relative.exe",), (self.repo / "missing.exe",)]:
            with self.subTest(targets=targets):
                self.point_to(*targets)
                self.assertEqual(self.run_prune("--apply"), 2)
        self.lookup.return_value.stdout = b"not JSON"
        self.assertEqual(self.run_prune("--apply"), 2)
        self.lookup.side_effect = PermissionError("no access")
        self.assertEqual(self.run_prune("--apply"), 2)
        self.remove.assert_not_called()
        self.assertFalse((self.repo / "build").exists())

    def test_normal_pins_grace_and_dry_run_still_work(self):
        self.package("RaceSpectator-formula-pit-stance-1215")
        self.assertEqual(self.run_prune(), 0)
        self.assertIn("would delete 1/1", self.out.getvalue())
        self.assertEqual(self.run_prune("--apply", "--grace-hours", "6"), 0)
        self.remove.assert_not_called()
        self.assertFalse((self.repo / "build").exists())

    def test_only_the_named_package_is_live_even_with_a_hardlinked_rollback(self):
        other = self.dist / "RaceSpectator-separate"
        other.mkdir()
        os.link(self.current, other / self.current.name)
        self.assertEqual(self.kept(), {"RaceSpectator", self.current.parent.name})

    def test_local_pin_added_during_hashing_is_honored(self):
        def pin(path):
            config = self.repo / "build" / ".keep-workspaces.json"
            config.write_text(json.dumps({"keep_substrings": ["dist/" + path.name]}), encoding="utf-8")
            return {}

        with patch.object(clean, "manifest_for", side_effect=pin):
            self.assertEqual(self.run_prune("--apply"), 0)
        self.remove.assert_not_called()

    def test_non_windows_does_not_start_powershell(self):
        with patch.object(sys, "platform", "linux"):
            self.assertEqual(self.kept(), {"RaceSpectator"})
        self.lookup.assert_not_called()


if __name__ == "__main__":
    unittest.main()
