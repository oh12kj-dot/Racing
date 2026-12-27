#!/usr/bin/env python3
"""Inventory and prune ignored disk sprawl (build/, dist/, linked worktrees).

Tracked source is never touched: everything this tool manages lives under
gitignored roots (build/, dist/). Deletion subcommands are dry-run unless
--apply is given, and every pruned dist first gets a manifest (file list +
SHA-256 of exe/dll/pak trio where present) under build/retention-manifests/.

Classification rules are documented in docs/retention.md. Additional keep
names (substrings matched against paths) can be listed in
build/.keep-workspaces.json as {"keep_substrings": [...]}.
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE / "tools" / "worktree"))
import content_lock  # noqa: E402

# build/ and dist/ are those of the main checkout, also when this file runs in
# a linked worktree. Looking at the worktree's own (empty) build/ made `check`
# pass whatever the real one held.
REPO = content_lock.main_checkout(HERE)

# Rollback generation. The live shortcut is resolved separately: its target
# is not necessarily the canonical mirror and changes between checkouts.
# The former staging pins (immersion-phase2-work, gt3-face-audit,
# dust-reflect-1213) were retired 2026-12-13 after the canonical
# build_dist.ps1 output was verified end-to-end (QA census + screenshots).
KEEP_SUBSTRINGS = [
    "RaceSpectator-formula-pit-stance-1215",  # rollback generation (previous shortcut target, 2026-12-15)
]


def load_keep_extra() -> list[str]:
    extra = REPO / "build" / ".keep-workspaces.json"
    if extra.is_file():
        try:
            data = json.loads(extra.read_text(encoding="utf-8"))
            return [str(s) for s in data.get("keep_substrings", [])]
        except Exception as exc:  # keep going, but say so
            print(f"warning: cannot parse {extra}: {exc}", file=sys.stderr)
    return []


def is_kept(path: Path) -> bool:
    if HERE.is_relative_to(path.resolve()) and path.resolve() != REPO:
        return True  # the checkout this file runs from
    text = path.as_posix()
    return any(k in text for k in KEEP_SUBSTRINGS + load_keep_extra())


def is_link(path) -> bool:
    """A symlink or a Windows directory junction.

    os.path.islink and Path.is_symlink say False for a junction, and os.walk
    then goes into it: into the shared ue/Content of a worktree, for one.
    """
    try:
        st = os.lstat(path)
    except OSError:
        return False
    return stat.S_ISLNK(st.st_mode) or getattr(st, "st_reparse_tag", 0) == 0xA0000003  # IO_REPARSE_TAG_MOUNT_POINT; Linux has no name for it


def dir_size(path: Path) -> int:
    total = 0
    for root, dirs, files in os.walk(path, followlinks=False):
        # Do not descend into junctions/symlinked dirs (e.g. crates/target links).
        dirs[:] = [d for d in dirs if not is_link(os.path.join(root, d))]
        for name in files:
            try:
                total += os.path.getsize(os.path.join(root, name))
            except OSError:
                pass
    return total


def git(*args: str, cwd: Path | None = None) -> str:
    # Resolve REPO at call time (not as a default argument) so tests can
    # point the tool at a temporary repository.
    out = subprocess.run(
        ["git", *args], cwd=str(cwd or REPO), capture_output=True, text=True, encoding="utf-8", errors="replace", check=False
    )
    return out.stdout


def worktrees() -> list[dict]:
    entries = []
    current: dict = {}
    for line in git("worktree", "list", "--porcelain").splitlines():
        if not line:
            if current:
                entries.append(current)
            current = {}
        elif line.startswith("worktree "):
            current["path"] = line[len("worktree "):]
        elif line.startswith("HEAD "):
            current["head"] = line[len("HEAD "):][:12]
        elif line.startswith("branch "):
            current["branch"] = line[len("branch "):].replace("refs/heads/", "")
        elif line == "detached":
            current["branch"] = None
    if current:
        entries.append(current)
    for entry in entries:
        path = Path(entry["path"])
        dirty = git("status", "--porcelain", "--untracked-files=no", cwd=path)
        entry["tracked_dirty"] = len([ln for ln in dirty.splitlines() if ln])
        entry["kept"] = is_kept(path) or path.resolve() in (REPO, HERE)
        if entry["kept"]:
            entry["class"] = "KEEP-PINNED"
        elif entry["tracked_dirty"]:
            entry["class"] = "REVIEW-TRACKED-DIRTY"
        elif entry.get("branch") is None:
            entry["class"] = "DELETE-CANDIDATE"
        else:
            entry["class"] = "REVIEW-ACTIVE-BRANCH"
    return entries


class ShortcutError(RuntimeError):
    """We cannot safely identify the user's current distribution."""


def desktop_targets() -> tuple[Path, ...]:
    """Read the same Windows known folder as package_app.ps1, plus Public Desktop."""
    if sys.platform != "win32":
        return ()
    # No profiles, no shortcut creation/save, and no path interpolation into code.
    # DesktopDirectory follows folder redirection (e.g. OneDrive).
    script = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$shell = New-Object -ComObject WScript.Shell
$targets = @()
foreach ($name in 'DesktopDirectory', 'CommonDesktopDirectory') {
    $folder = [Environment]::GetFolderPath($name)
    if (!$folder -or !(Test-Path -LiteralPath $folder -PathType Container)) {
        throw "Cannot inspect $name"
    }
    $link = Join-Path $folder 'Race Spectator.lnk'
    if (Test-Path -LiteralPath $link -PathType Leaf) {
        $targets += $shell.CreateShortcut($link).TargetPath
    }
}
ConvertTo-Json -InputObject $targets -Compress
"""
    try:
        shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
        result = subprocess.run(
            [str(shell), "-NoProfile", "-NonInteractive", "-Command", script],
            capture_output=True, check=True, timeout=15,
        )
        targets = json.loads(result.stdout)
        if not isinstance(targets, list) or not targets:
            raise ValueError("no Race Spectator.lnk on the user or public Desktop")
        paths = tuple(Path(t) for t in targets)
        if any(not p.is_absolute() or not p.is_file() for p in paths):
            raise ValueError("empty, relative or missing shortcut target")
        return paths
    except subprocess.SubprocessError as exc:
        raise ShortcutError("desktop lookup failed or timed out; dist pruning blocked") from exc
    except (OSError, KeyError, ValueError, TypeError) as exc:
        raise ShortcutError(f"cannot verify Race Spectator.lnk; dist pruning blocked: {exc}") from exc


def live_dist_dirs(base: Path) -> set[Path]:
    """Pin the whole containing package, never a substring or a sibling."""
    live = set()
    targets = desktop_targets()
    try:
        root = base.resolve(strict=True)
        for exe in targets:
            # Protect the named package and the resolved destination if linked.
            for target in (Path(os.path.abspath(exe)), exe.resolve(strict=True)):
                if target.is_relative_to(root):
                    rel = target.relative_to(root)
                    if len(rel.parts) >= 2:
                        live.add(root / rel.parts[0])
    except (OSError, RuntimeError) as exc:
        raise ShortcutError(f"cannot resolve desktop package; dist pruning blocked: {exc}") from exc
    return live


def dist_kept(path: Path, live: set[Path]) -> bool:
    if path.name.casefold() == "racespectator" or is_kept(path):
        return True
    # A redirected top-level directory is not a disposable package. Compare
    # path components, not file IDs: hardlinked rollback assets are common.
    resolved = path.resolve(strict=True)
    return resolved != path.parent.resolve(strict=True) / path.name or resolved in live


def dist_dirs(measure_sizes: bool) -> list[dict]:
    base = REPO / "dist"
    out = []
    if not base.is_dir():
        return out
    live = live_dist_dirs(base)
    for child in sorted(p for p in base.iterdir() if p.is_dir()):
        entry = {"name": child.name, "path": str(child)}
        if measure_sizes:
            entry["size_bytes"], entry["latest"] = measure(child)
        else:
            entry["size_bytes"] = entry["latest"] = None
        entry["kept"] = dist_kept(child, live)
        entry["class"] = "KEEP" if entry["kept"] else "DELETE-CANDIDATE"
        out.append(entry)
    return out


def manifest_for(dist: Path) -> dict:
    files = []
    trio = {}
    for root, dirs, names in os.walk(dist, followlinks=False):
        dirs[:] = [d for d in dirs if not is_link(os.path.join(root, d))]
        for name in names:
            full = Path(root) / name
            rel = full.relative_to(dist).as_posix()
            files.append(rel)
            if name.endswith((".exe", ".dll", ".pak", ".utoc", ".ucas")):
                h = hashlib.sha256()
                with full.open("rb") as fh:
                    for chunk in iter(lambda: fh.read(1 << 20), b""):
                        h.update(chunk)
                trio[rel] = h.hexdigest()
    return {"dist": dist.name, "files": sorted(files), "sha256": trio}


def cmd_inventory(args) -> int:
    report = {
        "repo": str(REPO),
        "keep_substrings": KEEP_SUBSTRINGS + load_keep_extra(),
        "dist": dist_dirs(measure_sizes=args.sizes in ("dist", "all")),
        "worktrees": worktrees(),
        "build_top_dirs": len([p for p in (REPO / "build").iterdir() if p.is_dir()])
        if (REPO / "build").is_dir() else 0,
    }
    text = json.dumps(report, indent=1)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
        print(f"wrote {args.out}")
    else:
        print(text)
    return 0


def rmtree_force(path: Path, failures: list[str]) -> None:
    """Windows-friendly rmtree: clear read-only flags and never abort midway."""
    def onerror(func, p, exc_info):
        try:
            os.chmod(p, stat.S_IWRITE | stat.S_IREAD)
            func(p)
        except OSError:
            failures.append(str(p))

    shutil.rmtree(path, onerror=onerror)


# build/ top-level dirs kept intact by prune-build regardless of age.
# Set chosen 2026-12-13 for the <=25 GB build budget: retention manifests,
# the canonical distribution staging, the referenced startfix evidence tree,
# and Dec-13 QA outputs. Every other worktree whose tracked files are clean
# is removed, with or without a branch (docs/retention.md): the branch ref
# survives removal and backup_worktree keeps untracked source. Right before
# removal each worktree is checked again (worktree_removal_blocker): tracked
# changes, a HEAD that no branch or remote contains, or a change within the
# grace window keep it.
KEEP_BUILD_TOPS = {
    "retention-manifests",
    "audit-canonical-qa",
    "distribution",
    "distribution-audit",
    "face-release",
    "brisk-box-audit-1213",
    "startfix-20261209",
    "vehicles",
    "ue",
    # Generated English speech bank staged for package_app.ps1. Pruning it
    # (2026-12-15) made every later package ship without commentary, team
    # radio or subtitles, with only a warning at build time.
    "race-speech-generated",
    # What every worktree links to (tools/worktree/new_worktree.ps1).
    "shared",
    "locks",
    # The permanent reflect worktree (tools/ue_build/reflect_to_desktop.ps1).
    # reflect only writes build/.keep-workspaces.json when that file does not
    # exist yet, so the pin has to live here; losing it reseeds ue/Content.
    "release-trunk",
}
# Worktrees changed within this window may belong to a running session.
# Same window as prune-dist's in-flight grace (CHECK_DIST_GRACE_S).
WT_GRACE_HOURS_DEFAULT = 6.0
EVIDENCE_EXTS = {".png", ".jpg", ".jpeg", ".txt", ".csv", ".md", ".log"}
# Untracked worktree files worth backing up: authored source/text only.
# Generated traces (.csv) and binaries (.exe/.dll/.pak...) are regenerable
# and bloat the backup (measured 7.7 GB vs 19 .rs files, 2026-12-13).
UNTRACKED_KEEP_EXTS = {
    ".rs", ".py", ".md", ".txt", ".json", ".toml", ".ps1", ".bat", ".cmd",
    ".cpp", ".h", ".hpp", ".c", ".hlsl", ".cs", ".png", ".jpg", ".jpeg",
    ".wav", ".ini", ".cfg", ".yaml", ".yml",
}
EVIDENCE_EXCLUDE_PARTS = {"Saved", "Intermediate", "Binaries", "Content", ".git", "DerivedDataCache"}


def measure(path: Path) -> tuple[int, float]:
    """(size_bytes, latest_mtime) without descending into links."""
    total = 0
    latest = 0.0
    for root, dirs, files in os.walk(path, followlinks=False):
        dirs[:] = [d for d in dirs if not is_link(os.path.join(root, d))]
        for name in files:
            try:
                st = os.stat(os.path.join(root, name))
            except OSError:
                continue
            total += st.st_size
            latest = max(latest, st.st_mtime)
    return total, latest


def strip_links(path: Path) -> int:
    """Remove symlink/junction entries inside path.

    Junction targets (repo crates/, target/, ue/Content) must survive when a
    staging tree is deleted, and neither shutil.rmtree nor git worktree
    remove is trusted around junctions. os.rmdir on a junction removes the
    junction itself; os.unlink handles file links.
    """
    removed = 0
    for root, dirs, files in os.walk(path, followlinks=False):
        links = [d for d in dirs if is_link(os.path.join(root, d))]
        dirs[:] = [d for d in dirs if d not in links]  # never into a target
        for name in links:
            p = os.path.join(root, name)
            try:
                os.rmdir(p)
            except OSError:
                os.unlink(p)
            removed += 1
        for name in files:
            p = os.path.join(root, name)
            if is_link(p):
                os.unlink(p)
                removed += 1
    return removed


def backup_worktree(wt_path: Path, dest: Path) -> None:
    """Preserve tracked diff + untracked (non-ignored) files before removal."""
    dest.mkdir(parents=True, exist_ok=True)
    patch = subprocess.run(
        ["git", "-C", str(wt_path), "diff", "HEAD", "--binary"],
        capture_output=True, check=False,
    ).stdout
    (dest / "tracked.patch").write_bytes(patch)
    status = git("status", "--porcelain", cwd=wt_path)
    (dest / "status.txt").write_text(status, encoding="utf-8")
    untracked = subprocess.run(
        ["git", "-C", str(wt_path), "ls-files", "-z", "--others", "--exclude-standard"],
        capture_output=True, check=False,
    ).stdout.decode("utf-8", "surrogateescape").split("\0")
    skipped = []
    copied = 0
    for rel in untracked:
        if not rel:
            continue
        src = wt_path / rel
        if Path(rel).suffix.lower() not in UNTRACKED_KEEP_EXTS:
            skipped.append(rel + " (generated/binary ext)")
            continue
        try:
            if is_link(src) or src.stat().st_size > 200_000_000:
                skipped.append(rel)
                continue
        except OSError:
            skipped.append(rel)
            continue
        target = dest / "untracked" / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, target)
        copied += 1
    (dest / "untracked-skipped.txt").write_text("\n".join(skipped), encoding="utf-8")
    print(f"  backed up {wt_path.name}: patch={len(patch)}B untracked_copied={copied} skipped={len(skipped)}")


def worktree_latest_change(wt_path: Path) -> float:
    """Newest mtime of the worktree files and of its git admin files.

    The admin files (HEAD, logs/HEAD under .git/worktrees/<name>) move on
    creation, checkout and commit even when no tracked file differs from
    HEAD. The index is left out: every git status rewrites it.
    """
    latest = measure(wt_path)[1]
    out = subprocess.run(
        ["git", "-C", str(wt_path), "rev-parse", "--absolute-git-dir"],
        capture_output=True, text=True, check=False,
    )
    if out.returncode == 0 and out.stdout.strip():
        admin = Path(out.stdout.strip())
        for name in ("HEAD", "logs/HEAD", "ORIG_HEAD"):
            try:
                latest = max(latest, (admin / name).stat().st_mtime)
            except OSError:
                pass
    return latest


def worktree_removal_blocker(wt_path: Path, grace_s: float, now: float | None = None) -> str | None:
    """Re-check one worktree right before it is removed.

    Returns why it must stay, or None when removal is safe. The plan may be
    minutes old (sizing and backups are slow) and a parallel session may
    have started work in the tree since.
    """
    if not wt_path.is_dir():
        return "directory missing (run git worktree prune instead)"
    status = subprocess.run(
        ["git", "-C", str(wt_path), "status", "--porcelain", "--untracked-files=no"],
        capture_output=True, text=True, check=False,
    )
    if status.returncode != 0:
        return f"git status failed ({status.returncode})"
    if any(ln for ln in status.stdout.splitlines()):
        return "tracked changes"
    head = subprocess.run(
        ["git", "-C", str(wt_path), "rev-parse", "--verify", "-q", "HEAD"],
        capture_output=True, text=True, check=False,
    )
    sha = head.stdout.strip()
    if head.returncode != 0 or not sha:
        return "HEAD unreadable"
    # Removing a worktree drops its HEAD reflog, so a commit that no branch
    # or remote-tracking ref contains would become unreachable.
    holders = subprocess.run(
        ["git", "-C", str(wt_path), "for-each-ref", "--contains", sha,
         "--format=%(refname)", "refs/heads", "refs/remotes"],
        capture_output=True, text=True, check=False,
    )
    if holders.returncode != 0:
        return f"cannot check which refs contain HEAD ({holders.returncode})"
    if not holders.stdout.strip():
        return f"HEAD {sha[:12]} is on no branch or remote (commits would be lost)"
    if grace_s > 0:
        now = time.time() if now is None else now
        age_s = now - worktree_latest_change(wt_path)
        if age_s < grace_s:
            return f"changed {age_s / 3600:.1f}h ago (< {grace_s / 3600:g}h grace)"
    return None


def registered_worktree_paths() -> list[Path]:
    """Paths of every registered worktree (no status, cheap)."""
    return [
        Path(line[len("worktree "):])
        for line in git("worktree", "list", "--porcelain").splitlines()
        if line.startswith("worktree ")
    ]


def copy_evidence(top: Path, dest_base: Path) -> int:
    """Copy small evidence files (shots/logs) out of a tree about to be deleted."""
    copied_bytes = 0
    dest = dest_base / top.name
    for root, dirs, files in os.walk(top, followlinks=False):
        dirs[:] = [
            d for d in dirs
            if not is_link(os.path.join(root, d)) and d not in EVIDENCE_EXCLUDE_PARTS
        ]
        for name in files:
            if Path(name).suffix.lower() not in EVIDENCE_EXTS:
                continue
            src = Path(root) / name
            try:
                if src.stat().st_size > 20_000_000:
                    continue
            except OSError:
                continue
            if copied_bytes > 200_000_000:  # per-tree evidence cap
                return copied_bytes
            target = dest / src.relative_to(top)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, target)
            copied_bytes += src.stat().st_size
    return copied_bytes


def cmd_prune_build(args) -> int:
    build = REPO / "build"
    manifest_dir = build / "retention-manifests"
    today = datetime.date.today().isoformat()
    wts = worktrees()
    wt_by_top: dict[str, list[dict]] = {}
    for w in wts:
        p = Path(w["path"])
        if p.resolve() == REPO:
            continue
        try:
            rel = p.relative_to(build)
        except ValueError:
            continue
        entry = dict(w)
        entry["rel_to_build"] = rel.as_posix()
        wt_by_top.setdefault(rel.parts[0], []).append(entry)

    grace_s = args.grace_hours * 3600
    now = time.time()
    plan = []  # (action, top_path, size, detail)
    for top in sorted(build.iterdir(), key=lambda p: p.name.lower()):
        if not top.is_dir() or is_link(top):
            plan.append(("KEEP", top, top.stat().st_size if top.exists() else 0, "file"))
            continue
        size, latest = measure(top)
        day = datetime.datetime.fromtimestamp(latest).date().isoformat() if latest else ""
        top_wts = wt_by_top.get(top.name, [])
        if top.name in KEEP_BUILD_TOPS or is_kept(top):
            plan.append(("KEEP", top, size, "pinned"))
        elif top_wts and any(w["tracked_dirty"] for w in top_wts):
            # Uncommitted work in a live branch worktree: never auto-delete.
            plan.append(("KEEP", top, size, f"tracked-dirty worktree {[w.get('branch') for w in top_wts]}"))
        elif top_wts and grace_s and latest and now - latest < grace_s:
            plan.append(("KEEP", top, size, f"young worktree (< {args.grace_hours:g}h grace)"))
        elif top_wts:
            # Clean worktree (branch or detached): branch ref survives removal;
            # backup_worktree still preserves untracked source files.
            desc = ";".join(
                f"{w['rel_to_build']} dirty={w['tracked_dirty']} head={w.get('head')}" for w in top_wts
            )
            plan.append(("DELETE-WT", top, size, desc))
        elif size < 5_000_000:
            plan.append(("KEEP", top, size, "tiny"))
        elif day >= today and size < 500_000_000:
            plan.append(("KEEP", top, size, f"today {day} small"))
        else:
            plan.append(("DELETE-PLAIN", top, size, f"latest {day}"))

    total = sum(s for _, _, s, _ in plan)
    deleted = sum(s for a, _, s, _ in plan if a.startswith("DELETE"))
    print(f"build total={total/1e9:.2f} GB; would delete={deleted/1e9:.2f} GB; retained={(total-deleted)/1e9:.2f} GB")
    for action, top, size, detail in sorted(plan, key=lambda r: -r[2]):
        print(f"{action:13s} {size/1e9:7.2f} GB  {top.name}  {detail[:100]}", flush=True)
    if not args.apply:
        print("(dry-run; pass --apply)")
        return 0

    failures: list[str] = []
    prune_manifests = manifest_dir / f"build-prune-{today}"
    prune_manifests.mkdir(parents=True, exist_ok=True)
    for action, top, size, detail in plan:
        if action == "KEEP":
            continue
        # Re-read the worktree list: a session may have added a worktree
        # under this top since the plan was made.
        now_wts = [
            p for p in registered_worktree_paths()
            if p.resolve() != REPO and p.resolve().is_relative_to(top.resolve())
        ]
        planned = {Path(w["path"]).resolve() for w in wt_by_top.get(top.name, [])}
        new_wts = [p for p in now_wts if p.resolve() not in planned]
        if new_wts:
            print(f"  KEEP-RECHECK {top.name}: worktree added since the plan {[str(p) for p in new_wts]}", flush=True)
            continue
        if action == "DELETE-WT":
            blockers = [
                (w["rel_to_build"], why)
                for w in wt_by_top.get(top.name, [])
                if (why := worktree_removal_blocker(Path(w["path"]), grace_s)) is not None
            ]
            if blockers:
                for rel, why in blockers:
                    print(f"  KEEP-RECHECK {rel}: {why}", flush=True)
                continue
        print(f"{action} {top} ({size/1e9:.2f} GB)", flush=True)
        if action == "DELETE-WT":
            for w in wt_by_top.get(top.name, []):
                wt_path = Path(w["path"])
                backup_worktree(
                    wt_path,
                    manifest_dir / f"wt-backup-{today}" / w["rel_to_build"].replace("/", "__"),
                )
                strip_links(wt_path)
                out = subprocess.run(
                    ["git", "worktree", "remove", "--force", str(wt_path)],
                    cwd=str(REPO), capture_output=True, text=True, check=False,
                )
                if out.returncode != 0:
                    print(f"  worktree remove failed ({out.returncode}): {out.stderr.strip()[:200]}", file=sys.stderr)
            if not top.exists():
                continue
            # Remainder (e.g. sibling staging beside a */source worktree): plain-delete below.
        # Plain staging (or worktree remainder): manifest + evidence, strip links, delete.
        (prune_manifests / f"{top.name}.json").write_text(
            json.dumps(manifest_for(top), indent=1), encoding="utf-8"
        )
        ev = copy_evidence(top, manifest_dir / f"evidence-{today}")
        if ev:
            print(f"  evidence preserved: {ev/1e6:.0f} MB")
        strip_links(top)
        rmtree_force(top, failures)
        if top.exists():
            failures.append(str(top))
    if failures:
        print(f"failures ({len(failures)}):", file=sys.stderr)
        for f in failures[:20]:
            print(f"  {f}", file=sys.stderr)
        return 2
    return 0


def overbroad_pins(substrings: list[str], dist_paths: list[Path]) -> list[tuple[str, int]]:
    """Keep substrings matching >=2 dist dirs (the 2026-12-15 sprawl bug:
    bare 'dist/RaceSpectator' matched every dist dir and silently kept all)."""
    bad = []
    for s in substrings:
        hits = [p for p in dist_paths if s in p.as_posix()]
        if len(hits) >= 2:
            bad.append((s, len(hits)))
    return bad


CHECK_BUILD_BUDGET_BYTES = 40_000_000_000  # docs/retention.md hard budget for build/ (raised from 25 GB 2026-12-15: retained baseline alone measured 24.6 GB, so parallel work breached 25 GB within the hour and check was permanently FAIL)
CHECK_DIST_GRACE_S = 6 * 3600  # younger non-keep dist dirs are in-flight QA: warn, not fail
CHECK_CLEAN_WT_WARN = 5
CHECK_CLEAN_WT_FAIL = 15


def cmd_check(args) -> int:
    """Session-start guard: fail loudly when ignored trees exceed retention budgets."""
    failures: list[str] = []
    warnings: list[str] = []

    dists = dist_dirs(measure_sizes=True)
    now = time.time()
    for d in dists:
        if d["class"] == "KEEP":
            continue
        age_h = (now - (d["latest"] or 0)) / 3600
        msg = f"dist/{d['name']} is not pinned (keep = shortcut target + rollback + canonical)"
        (warnings if age_h < CHECK_DIST_GRACE_S / 3600 else failures).append(
            f"{msg}; age={age_h:.1f}h size={d['size_bytes'] / 1e9:.2f}GB")
    dist_paths = [REPO / "dist" / d["name"] for d in dists]
    for s, n in overbroad_pins(KEEP_SUBSTRINGS + load_keep_extra(), dist_paths):
        failures.append(f"over-broad keep substring {s!r} matches {n} dist dirs; use exact dir names")
    print(f"dist: {len(dists)} dirs ({sum(1 for d in dists if d['class'] == 'KEEP')} kept)")

    build_total = 0
    build = REPO / "build"
    if build.is_dir():
        for top in build.iterdir():
            if top.is_dir() and not is_link(top):
                build_total += measure(top)[0]
    print(f"build: {build_total / 1e9:.2f} GB (budget {CHECK_BUILD_BUDGET_BYTES / 1e9:.0f} GB)")
    if build_total > CHECK_BUILD_BUDGET_BYTES:
        failures.append(f"build/ is {build_total / 1e9:.1f} GB > {CHECK_BUILD_BUDGET_BYTES / 1e9:.0f} GB budget; run prune-build")

    wts = worktrees()
    clean_wts = [w for w in wts if w["class"] in ("DELETE-CANDIDATE", "REVIEW-ACTIVE-BRANCH")]
    print(f"worktrees: {len(wts)} total, {len(clean_wts)} clean prune candidates")
    if len(clean_wts) >= CHECK_CLEAN_WT_FAIL:
        failures.append(f"{len(clean_wts)} clean worktrees pending removal (branches survive); run prune-build")
    elif len(clean_wts) >= CHECK_CLEAN_WT_WARN:
        warnings.append(f"{len(clean_wts)} clean worktrees pending removal; run prune-build at session end")

    if args.with_target:
        tsize, _ = measure(REPO / "target")
        print(f"target: {tsize / 1e9:.2f} GB (report only; QA outputs regenerate)")

    for w in warnings:
        print(f"[WARN] {w}")
    for f in failures:
        print(f"[FAIL] {f}")
    print(f"check: {len(failures)} FAIL, {len(warnings)} WARN")
    return 1 if failures else 0


def cmd_prune_dist(args) -> int:
    manifest_dir = REPO / "build" / "retention-manifests"
    candidates = [d for d in dist_dirs(measure_sizes=True) if d["class"] == "DELETE-CANDIDATE"]
    failures: list[str] = []
    deleted = 0
    grace_s = getattr(args, "grace_hours", 0.0) * 3600
    now = time.time()
    for entry in candidates:
        path = Path(entry["path"])
        if grace_s and now - (entry["latest"] or 0) < grace_s:
            print(f"SKIP-YOUNG (<{grace_s / 3600:.0f}h grace) {path}", flush=True)
            continue
        if args.apply:
            manifest_dir.mkdir(parents=True, exist_ok=True)
            (manifest_dir / f"{path.name}.json").write_text(
                json.dumps(manifest_for(path), indent=1), encoding="utf-8"
            )
            # Manifest hashing is slow. A concurrent release may have promoted
            # this very package since inventory; do not trust the old plan.
            if dist_kept(path, live_dist_dirs(REPO / "dist")):
                print(f"SKIP-PROTECTED {path}", flush=True)
                continue
            rmtree_force(path, failures)
            print(f"DELETE {path}", flush=True)
            if not path.exists():
                deleted += 1
        else:
            print(f"WOULD-DELETE {path}", flush=True)
            deleted += 1
    print(f"{'deleted' if args.apply else 'would delete'} {deleted}/{len(candidates)} dist dirs"
          + ("" if args.apply else " (dry-run; pass --apply)"))
    if failures:
        print(f"failures ({len(failures)} files):", file=sys.stderr)
        for failure in failures[:20]:
            print(f"  {failure}", file=sys.stderr)
        return 2
    return 0


def cmd_prune_worktrees(args) -> int:
    candidates = [w for w in worktrees() if w["class"] == "DELETE-CANDIDATE"]
    grace_s = args.grace_hours * 3600
    today = datetime.date.today().isoformat()
    backups = REPO / "build" / "retention-manifests" / f"wt-backup-{today}"
    done = 0
    failed = 0
    for entry in candidates:
        wt_path = Path(entry["path"])
        # Same re-check and backup as prune-build: never trust the listing.
        why = worktree_removal_blocker(wt_path, grace_s)
        if why is not None:
            print(f"KEEP {entry['path']}: {why}")
            continue
        print(("REMOVE " if args.apply else "WOULD-REMOVE ") + entry["path"])
        if args.apply:
            backup_worktree(wt_path, backups / wt_path.name)
            strip_links(wt_path)
            out = subprocess.run(
                ["git", "worktree", "remove", "--force", str(wt_path)],
                cwd=str(REPO), capture_output=True, text=True, check=False,
            )
            if out.returncode != 0:
                print(f"  worktree remove failed ({out.returncode}): {out.stderr.strip()[:200]}", file=sys.stderr)
                failed += 1
                continue
        done += 1
    print(f"{'removed' if args.apply else 'would remove'} {done}/{len(candidates)} worktrees"
          + ("" if args.apply else " (dry-run; pass --apply)"))
    return 2 if failed else 0


def folder_state(path: Path) -> tuple[int, int]:
    """(files, bytes) behind a path, following the path itself but no link below it."""
    real = Path(os.path.realpath(path))
    return sum(len(f) for _, _, f in walk_own(real)), dir_size(real)


def walk_own(path: Path):
    for root, dirs, files in os.walk(path, followlinks=False):
        dirs[:] = [d for d in dirs if not is_link(os.path.join(root, d))]
        yield root, dirs, files


def links_in(path: Path) -> list[Path]:
    out = []
    for root, dirs, _ in os.walk(path, followlinks=False):
        links = [d for d in dirs if is_link(os.path.join(root, d))]
        out += [Path(root) / d for d in links]
        dirs[:] = [d for d in dirs if d not in links]
    return out


def unpin(names: tuple[str, ...]) -> bool:
    """Takes a removed worktree out of build/.keep-workspaces.json."""
    pins = REPO / "build" / ".keep-workspaces.json"
    if not pins.is_file():
        return False
    data = json.loads(pins.read_text(encoding="utf-8-sig"))
    before = data.get("keep_substrings", [])
    data["keep_substrings"] = [s for s in before if s not in names]
    if data["keep_substrings"] == before:
        return False
    pins.write_text(json.dumps(data, ensure_ascii=False, indent=4), encoding="utf-8")
    return True


# What a build leaves in a work folder. Anything else that git ignores there may be the only copy of something.
WORK_OUTPUT = ("ue/Binaries", "ue/Intermediate", "ue/Saved", "ue/DerivedDataCache", "ue/Build", "target", ".session-env.ps1",
               "build/race-pa")  # package_app.ps1 speaks these two announcements anew for every package


def private_files(path: Path) -> list[str]:
    """Git-ignored files and folders of a worktree that no build makes, such as a private copy of ue/Content."""
    found = []
    for line in git("-c", "core.quotepath=off", "status", "--porcelain", "--ignored=matching", "--untracked-files=normal", "-z", cwd=path).split("\0"):
        rel = line[3:].rstrip("/")
        if not line.startswith("!! ") or f"{rel}/".startswith(tuple(f"{w}/" for w in WORK_OUTPUT)) or rel.endswith(("__pycache__", ".pyc")):
            continue
        if (path / rel).is_file() or not os.path.lexists(path / rel):  # a name that cannot be read counts as someone's file
            found.append(rel)
        elif not is_link(path / rel):
            for root, dirs, files in os.walk(path / rel):
                dirs[:] = [d for d in dirs if not is_link(os.path.join(root, d)) and d != "__pycache__"
                           and Path(root, d).relative_to(path).as_posix() not in WORK_OUTPUT]
                if files:
                    found.append(Path(root).relative_to(path).as_posix())
                    dirs[:] = []
    return sorted(found)


def in_use(path: Path) -> bool:
    """Windows does not rename a folder while a program stands in it or holds one of its files."""
    probe = path.with_name(path.name + ".in-use-probe")
    try:
        path.rename(probe)
    except OSError:
        return True
    for _ in range(50):
        try:
            probe.rename(path)
            return False
        except OSError:  # a virus scanner that just opened it
            time.sleep(0.1)
    raise SystemExit(f"STOP: {probe} could not get its name back; rename it to {path.name} by hand")


def why_not_remove(path: Path, discard: list[str]) -> str | None:
    if (why := worktree_removal_blocker(path, 0)) is not None:
        return why
    left = git("status", "--porcelain", "--untracked-files=all", cwd=path).splitlines()
    if left:
        return f"{len(left)} files that git does not know, {left[0][3:]} for one"
    private = [p for p in private_files(path) if not any(p == d or p.startswith(d + "/") for d in discard)]
    if private:
        return f"files that only this folder has: {', '.join(private[:5])}. Copy them away, or pass --discard PATH (-Discard PATH)"
    mark = content_lock.holder(path)
    if content_lock.is_mine(mark, path.resolve()):
        return f"it holds the mark for changing the shared assets ({mark['why']}); release it first"
    n = content_lock.alive(path)
    if n is None:
        return "cannot tell whether a process of this folder is running"
    return f"{n} processes of this folder are running" if n else None


def has_repository(path: Path) -> bool:
    """Whether a folder is a checkout of anything. What a removal left behind has no .git, or one that points nowhere."""
    dot = path / ".git"
    if dot.is_file():
        return Path(dot.read_text("utf-8", "replace").partition(":")[2].strip()).exists()
    return dot.exists()


def cmd_remove_worktree(args) -> int:
    """One session's own work folder, build/wt-<name>, with everything built in it. The branch stays."""
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]*", args.name):  # no dots, no slashes: the path stays below build/
        print(f"STOP: {args.name!r} is not a name; give what follows build/wt-")
        return 2
    path = REPO.resolve() / "build" / f"wt-{args.name}"
    begun = REPO / "build" / "locks" / f"removing-wt-{args.name}"  # an earlier removal passed the checks and was cut short
    if path == HERE.resolve() or HERE.resolve().is_relative_to(path):
        print("STOP: run this from another checkout, not from the folder to be removed")
        return 2
    if is_link(path) or path.resolve() != path:
        print(f"STOP: {path} is a link to {path.resolve()}")
        return 2
    entry = next((w for w in worktree_blocks() if Path(w[0]).resolve() == path), None)
    why = None
    if entry is None:
        if not (begun.is_file() and path.is_dir()) or has_repository(path):
            print(f"STOP: {path} is not a worktree of this repository")
            return 2
        print(f"an earlier removal of {path} was cut short; finishing it")
    elif entry[1]:
        why = "locked with git worktree lock"
    else:
        why = why_not_remove(path, [d.replace("\\", "/").strip("/") for d in args.discard])
    if why is None and in_use(path):
        why = "in use: a program stands in it or has one of its files open"
    if why is not None:
        print(f"STOP: {path}: {why}")
        return 2
    links = links_in(path)
    shared = {p: folder_state(p) for p in links if p.exists()}
    verb = "" if args.apply else "WOULD "
    for p in links:
        print(f"{verb}UNLINK {p.relative_to(path).as_posix()} -> {os.path.realpath(p)}")
    for rel in ("ue/Binaries", "ue/Intermediate", "ue/Saved", "target", *(d for d in args.discard)):
        if (path / rel).is_dir() and not is_link(path / rel):
            print(f"{verb}DELETE {rel} ({dir_size(path / rel) / 1e9:.2f} GB)")
    print(f"{verb}DELETE {path} ({dir_size(path) / 1e9:.2f} GB); its branch stays")
    if not args.apply:
        print("(dry-run; pass --apply)")
        return 0
    targets = {Path(os.path.realpath(p)): s for p, s in shared.items()}
    begun.parent.mkdir(parents=True, exist_ok=True)
    begun.write_text(str(path), encoding="utf-8")
    strip_links(path)
    if links_in(path):
        print("STOP: a link is still there; nothing else was deleted. Run it again")
        return 2
    said = ""
    if entry is not None:
        out = subprocess.run(["git", "worktree", "remove", "--force", str(path)],
                             cwd=str(REPO), capture_output=True, text=True, check=False)
        said = out.stderr.strip()[:200]
        if any(Path(w[0]).resolve() == path for w in worktree_blocks()):
            print(f"STOP: git did not remove it: {said}")
            return 2
    failures: list[str] = []
    if path.exists():  # git gives up at the first file it cannot delete
        rmtree_force(path, failures)
    unpin((f"build/wt-{args.name}", f"wt-{args.name}"))
    for p, was in targets.items():
        now = folder_state(p) if p.is_dir() else (0, 0)
        print(f"{'same' if now == was else 'CHANGED'}: {p} {was[0]} files, {was[1]} bytes" + ("" if now == was else f" -> {now}"))
        if now != was:
            failures.append(str(p))
    if path.exists() or failures:
        print(f"NOT CLEAN: {said} {failures[:5]}. Run it again to finish", file=sys.stderr)
        return 2
    begun.unlink(missing_ok=True)
    print(f"removed {path}")
    return 0


def worktree_blocks() -> list[tuple[str, bool]]:
    """(path, locked) of every registered worktree."""
    blocks = [b.splitlines() for b in git("worktree", "list", "--porcelain").split("\n\n") if b.strip()]
    return [(b[0][len("worktree "):], any(x.split(" ")[0] == "locked" for x in b)) for b in blocks]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_inv = sub.add_parser("inventory")
    p_inv.add_argument("--sizes", choices=["none", "dist", "all"], default="dist")
    p_inv.add_argument("--out", default=None)
    p_inv.set_defaults(fn=cmd_inventory)

    p_dist = sub.add_parser("prune-dist")
    p_dist.add_argument("--apply", action="store_true", help="actually delete (default: dry-run)")
    p_dist.add_argument("--grace-hours", type=float, default=0.0,
                        help="skip candidates modified within this many hours (in-flight QA)")
    p_dist.set_defaults(fn=cmd_prune_dist)
    for name, fn in (("prune-worktrees", cmd_prune_worktrees), ("prune-build", cmd_prune_build)):
        p = sub.add_parser(name)
        p.add_argument("--apply", action="store_true", help="actually delete (default: dry-run)")
        p.add_argument("--grace-hours", type=float, default=WT_GRACE_HOURS_DEFAULT,
                       help="keep worktrees changed within this many hours "
                            f"(default {WT_GRACE_HOURS_DEFAULT:g}; 0 disables)")
        p.set_defaults(fn=fn)
    p_rm = sub.add_parser("remove-worktree", help="remove build/wt-NAME with its build output; keeps the branch and the shared assets")
    p_rm.add_argument("name")
    p_rm.add_argument("--apply", action="store_true", help="actually delete (default: dry-run)")
    p_rm.add_argument("--discard", action="append", default=[], metavar="PATH",
                      help="a private, git-ignored file or folder that may go with it, e.g. ue/Content")
    p_rm.set_defaults(fn=cmd_remove_worktree)
    p_check = sub.add_parser("check")
    p_check.add_argument("--with-target", action="store_true", help="also report target/ size")
    p_check.set_defaults(fn=cmd_check)

    args = parser.parse_args()
    try:
        return args.fn(args)
    except ShortcutError as exc:
        print(f"[FAIL] {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
