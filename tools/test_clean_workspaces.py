"""Host-only retention regressions. Never read a real shortcut or run rmtree."""

import contextlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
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



GIT_ENV = {
    "GIT_AUTHOR_NAME": "test", "GIT_AUTHOR_EMAIL": "test@example.invalid",
    "GIT_COMMITTER_NAME": "test", "GIT_COMMITTER_EMAIL": "test@example.invalid",
    "GIT_CONFIG_NOSYSTEM": "1",
}


@unittest.skipUnless(shutil.which("git"), "git is required")
class WorktreeRetention(unittest.TestCase):
    """prune-build / prune-worktrees against a real temporary repository."""

    def setUp(self):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        self.repo = Path(stack.enter_context(tempfile.TemporaryDirectory())).resolve()
        stack.enter_context(patch.dict(os.environ, GIT_ENV))
        stack.enter_context(patch.object(clean, "REPO", self.repo))
        self.out = stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
        self.err = stack.enter_context(contextlib.redirect_stderr(io.StringIO()))
        self.sh("init", "-q", "-b", "master")
        (self.repo / ".gitignore").write_text("build/\ndist/\ntarget/\n", encoding="utf-8")
        (self.repo / "a.txt").write_text("a\n", encoding="utf-8")
        self.sh("add", ".")
        self.sh("commit", "-q", "-m", "base")
        self.build = self.repo / "build"
        self.build.mkdir()

    def sh(self, *args, cwd=None):
        return subprocess.run(
            ["git", *args], cwd=str(cwd or self.repo), check=True,
            capture_output=True, text=True,
        ).stdout

    def worktree(self, name, branch=None):
        path = self.build / name
        if branch:
            self.sh("worktree", "add", "-q", "-b", branch, str(path))
        else:
            self.sh("worktree", "add", "-q", "--detach", str(path), "master")
        return path

    def age(self, path, hours=48):
        """Push every file of a worktree (and its git admin files) into the past."""
        old = time.time() - hours * 3600
        admin = Path(self.sh("-C", str(path), "rev-parse", "--absolute-git-dir").strip())
        for root in (path, admin):
            for dirpath, _, files in os.walk(root):
                for f in files:
                    os.utime(os.path.join(dirpath, f), (old, old))

    def prune(self, cmd, *flags):
        with patch.object(sys, "argv", ["clean_workspaces.py", cmd, *flags]):
            return clean.main()

    def registered(self):
        return {Path(p).resolve() for p in clean.registered_worktree_paths()} - {self.repo}

    def test_clean_old_branch_worktree_is_removed_and_backed_up(self):
        wt = self.worktree("wt-old", branch="topic")
        (wt / "notes.md").write_text("untracked source\n", encoding="utf-8")
        self.age(wt)
        self.assertEqual(self.prune("prune-build", "--apply"), 0)
        self.assertFalse(wt.exists())
        self.assertEqual(self.registered(), set())
        self.assertTrue(self.sh("rev-parse", "--verify", "topic").strip())
        backups = list((self.build / "retention-manifests").glob("wt-backup-*/wt-old/untracked/notes.md"))
        self.assertEqual(len(backups), 1)

    def test_fresh_worktree_is_kept_by_the_grace_window(self):
        wt = self.worktree("wt-new", branch="fresh")
        self.assertEqual(self.prune("prune-build", "--apply"), 0)
        self.assertTrue(wt.is_dir())
        self.assertIn("young worktree", self.out.getvalue())
        self.assertEqual(self.prune("prune-worktrees", "--apply"), 0)  # branch: not a candidate
        wt2 = self.worktree("wt-new-detached")
        self.assertEqual(self.prune("prune-worktrees", "--apply"), 0)
        self.assertTrue(wt2.is_dir())
        self.assertIn("grace", self.out.getvalue())

    def test_detached_head_with_local_commits_is_kept(self):
        wt = self.worktree("wt-detached")
        (wt / "a.txt").write_text("local work\n", encoding="utf-8")
        self.sh("commit", "-q", "-am", "local only", cwd=wt)
        self.age(wt)
        for cmd in ("prune-build", "prune-worktrees"):
            with self.subTest(cmd=cmd):
                self.assertEqual(self.prune(cmd, "--apply", "--grace-hours", "0"), 0)
                self.assertTrue(wt.is_dir())
                self.assertIn("on no branch or remote", self.out.getvalue())
        self.assertIn(wt.resolve(), self.registered())

    def test_detached_head_on_a_branch_commit_is_removed(self):
        wt = self.worktree("wt-detached-clean")
        self.age(wt)
        self.assertEqual(self.prune("prune-worktrees", "--apply"), 0)
        self.assertFalse(wt.exists())
        self.assertTrue(list((self.build / "retention-manifests").glob("wt-backup-*/wt-detached-clean")))

    def test_tree_dirtied_after_the_plan_is_kept(self):
        wt = self.worktree("wt-race")
        self.age(wt)
        stale = clean.worktrees()  # plan: clean, detached candidate
        (wt / "a.txt").write_text("edited after the plan\n", encoding="utf-8")
        with patch.object(clean, "worktrees", return_value=stale):
            self.assertEqual(self.prune("prune-worktrees", "--apply", "--grace-hours", "0"), 0)
            self.assertEqual(self.prune("prune-build", "--apply", "--grace-hours", "0"), 0)
        self.assertTrue(wt.is_dir())
        self.assertEqual((wt / "a.txt").read_text(encoding="utf-8"), "edited after the plan\n")
        self.assertIn("tracked changes", self.out.getvalue())

    def test_worktree_added_under_a_plain_top_after_the_plan_is_kept(self):
        top = self.build / "staging"
        top.mkdir()
        with (top / "blob.bin").open("wb") as fh:
            fh.truncate(600_000_000)  # sparse: big enough for DELETE-PLAIN today
        with patch.object(clean, "worktrees", return_value=[]):
            # The plan sees a plain staging dir; a session then adds a worktree in it.
            self.sh("worktree", "add", "-q", "--detach", str(top / "source"), "master")
            self.assertEqual(self.prune("prune-build", "--apply"), 0)
        self.assertTrue((top / "source" / "a.txt").is_file())
        self.assertIn("worktree added since the plan", self.out.getvalue())

    def test_release_trunk_is_pinned(self):
        wt = self.worktree("release-trunk")
        self.age(wt)
        self.assertEqual(self.prune("prune-build", "--apply", "--grace-hours", "0"), 0)
        self.assertTrue(wt.is_dir())

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_a_junction_is_removed_and_its_target_survives(self):
        shared = self.repo / "shared"
        (shared / "deep").mkdir(parents=True)
        (shared / "deep" / "asset.bin").write_bytes(b"x" * 100_000)
        for cmd in ("prune-worktrees", "prune-build"):
            path = self.worktree(cmd)
            (path / "ue").mkdir()
            link = path / "ue" / "Content"
            subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(shared)], check=True, capture_output=True)
            self.age(path)
            self.assertLess(clean.dir_size(path), 100_000)  # the target is not counted as the worktree's own
            self.assertLess(clean.measure(path)[0], 100_000)
            self.assertEqual(self.prune(cmd, "--apply"), 0, self.err.getvalue())
            self.assertFalse(os.path.lexists(path), cmd)
            self.assertEqual((shared / "deep" / "asset.bin").stat().st_size, 100_000, cmd)

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_strip_links_does_not_enter_a_junction(self):
        shared, tree = self.repo / "shared", self.repo / "tree"
        (shared / "inner").mkdir(parents=True)
        (tree / "a").mkdir(parents=True)
        for link, target in ((shared / "own", shared / "inner"), (tree / "a" / "link", shared)):
            subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], check=True, capture_output=True)
        self.assertEqual(clean.strip_links(tree), 1)
        self.assertFalse(os.path.lexists(tree / "a" / "link"))
        self.assertTrue(clean.is_link(shared / "own"))  # a link inside the target is not ours to remove

    def linked(self, name="wt-one"):
        """A work folder as new_worktree.ps1 makes it: shared assets behind a junction, and build output."""
        shared = self.build / "shared" / "ue-Content"
        if not shared.exists():
            shared.mkdir(parents=True)
            (shared / "asset.bin").write_bytes(b"x" * 1000)
        path = self.worktree(name, branch=f"{name}-branch")
        (path / "target" / "out").mkdir(parents=True)
        (path / "target" / "out" / "a.obj").write_bytes(b"o")
        (path / "build").mkdir()
        subprocess.run(["cmd", "/c", "mklink", "/J", str(path / "build" / "Content"), str(shared)], check=True, capture_output=True)
        return path, shared

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_keeps_the_shared_assets_and_the_branch(self):
        path, shared = self.linked()
        pins = self.build / ".keep-workspaces.json"
        pins.write_text(json.dumps({"keep_substrings": ["build/wt-one", "other"], "_note": "n"}), encoding="utf-8")
        self.assertEqual(self.prune("remove-worktree", "one"), 0, self.out.getvalue())
        self.assertTrue(path.is_dir())  # a dry run
        self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 0, self.err.getvalue() + self.out.getvalue())
        self.assertFalse(os.path.lexists(path))
        self.assertEqual((shared / "asset.bin").read_bytes(), b"x" * 1000)
        self.assertIn("same:", self.out.getvalue())
        self.assertIn("wt-one-branch", self.sh("branch", "--list"))
        self.assertEqual(json.loads(pins.read_text(encoding="utf-8")), {"keep_substrings": ["other"], "_note": "n"})

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_stops_at_work_that_would_be_lost(self):
        path, _ = self.linked()

        def stops(text):
            self.out.truncate(0)
            self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
            self.assertIn(text, self.out.getvalue())
            self.assertTrue((path / "build" / "Content").exists())
        (path / "a.txt").write_text("changed\n", encoding="utf-8")
        stops("tracked changes")
        self.sh("checkout", "-q", "--", "a.txt", cwd=path)
        (path / "new.py").write_text("x\n", encoding="utf-8")
        stops("new.py")
        (path / "new.py").unlink()
        self.assertTrue(clean.content_lock.take("a test", path.resolve()))
        stops("holds the mark")
        self.assertTrue(clean.content_lock.release(path.resolve()))
        self.sh("checkout", "-q", "--detach", cwd=path)
        self.sh("commit", "-q", "--allow-empty", "-m", "nowhere else", cwd=path)
        stops("commits would be lost")
        self.assertEqual(self.prune("remove-worktree", "none", "--apply"), 2)

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_deletes_only_a_folder_of_its_own(self):
        path, _ = self.linked()
        (self.build / "wt-x").mkdir()
        self.worktree("release-trunk", branch="release/trunk")
        for name in ("x/../..", "x/../release-trunk", "..", "one/", "one.", "C:/", "", "x"):
            with self.subTest(name=name):
                self.assertEqual(self.prune("remove-worktree", name, "--apply"), 2)
                self.assertTrue((self.repo / ".git").is_dir() and (self.repo / "a.txt").is_file())
                self.assertTrue((self.build / "release-trunk" / "a.txt").is_file() and (path / "a.txt").is_file())
        self.sh("worktree", "lock", str(path))
        self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
        self.assertIn("git worktree lock", self.out.getvalue())
        self.assertTrue((path / "a.txt").is_file())

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_stops_at_a_private_copy_of_the_assets(self):
        path, _ = self.linked()
        (path / "build" / "私の素材").mkdir()
        (path / "build" / "私の素材" / "edit.uasset").write_bytes(b"1")
        (path / "build" / "race-pa").mkdir()
        (path / "build" / "race-pa" / "green.wav").write_bytes(b"1")
        self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
        self.assertIn("build/私の素材", self.out.getvalue())
        self.assertNotIn("race-pa", self.out.getvalue())  # every packaging makes it again
        self.assertTrue((path / "build" / "私の素材" / "edit.uasset").is_file() and (path / "build" / "Content").exists())
        self.assertEqual(self.prune("remove-worktree", "one", "--apply", "--discard", "build/私の素材"), 0, self.err.getvalue())
        self.assertFalse(path.exists())

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_sees_untracked_files_that_the_config_hides(self):
        path, _ = self.linked()
        self.sh("config", "status.showUntrackedFiles", "no")
        (path / "new.py").write_text("x\n", encoding="utf-8")
        self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
        self.assertTrue((path / "new.py").is_file())

    @unittest.skipUnless(sys.platform == "win32", "junctions are a Windows thing")
    def test_remove_worktree_stops_while_a_program_is_in_it(self):
        path, shared = self.linked()
        sleep = [sys.executable, "-c", "import time; print(1, flush=True); time.sleep(60)"]
        stands_in = subprocess.Popen(sleep, cwd=path / "target", stdout=subprocess.PIPE)
        try:
            stands_in.stdout.readline()
            self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
            self.assertIn("in use", self.out.getvalue())
        finally:
            stands_in.kill()
            stands_in.communicate()
        self.assertTrue((path / "build" / "Content" / "asset.bin").is_file())
        with patch.object(clean.content_lock, "alive", return_value=None):
            self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
        self.assertTrue((path / "a.txt").is_file())
        # Cut short in the middle: the next run finishes it, and only then.
        with patch.object(clean, "rmtree_force"), patch.object(clean.subprocess, "run", self.git_gives_up(path)):
            self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 2)
        self.assertTrue(path.is_dir())
        self.assertEqual(self.prune("remove-worktree", "one", "--apply"), 0, self.err.getvalue() + self.out.getvalue())
        self.assertFalse(path.exists())
        self.assertTrue((shared / "asset.bin").is_file())

    def git_gives_up(self, path):
        """subprocess.run, but `git worktree remove` forgets the worktree and leaves its files, as after a locked file."""
        real = subprocess.run

        def run(cmd, *a, **k):
            if cmd[:3] == ["git", "worktree", "remove"]:
                shutil.rmtree(Path((path / ".git").read_text("utf-8").split(":", 1)[1].strip()))
                return subprocess.CompletedProcess(cmd, 255, "", "failed to delete: Directory not empty")
            return real(cmd, *a, **k)
        return run

    def test_a_worktree_answers_for_the_main_checkout(self):
        path = self.worktree("wt-two", branch="two")
        self.assertEqual(clean.content_lock.main_checkout(path), self.repo)
        self.assertEqual(clean.content_lock.main_checkout(self.repo), self.repo)

    def test_dry_run_deletes_nothing(self):
        wt = self.worktree("wt-dry")
        self.age(wt)
        self.assertEqual(self.prune("prune-build", "--grace-hours", "0"), 0)
        self.assertEqual(self.prune("prune-worktrees", "--grace-hours", "0"), 0)
        self.assertTrue(wt.is_dir())
        self.assertIn("WOULD-REMOVE", self.out.getvalue())


if __name__ == "__main__":
    unittest.main()
