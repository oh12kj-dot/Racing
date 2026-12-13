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
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# Current shortcut target plus one rollback generation (docs/retention.md).
# The former staging pins (immersion-phase2-work, gt3-face-audit,
# dust-reflect-1213) were retired 2026-12-13 after the canonical
# build_dist.ps1 output was verified end-to-end (QA census + screenshots).
KEEP_SUBSTRINGS = [
    "RaceSpectator-unified-dust-1213",   # rollback generation (shortcut now points at dist/RaceSpectator)
    "RaceSpectator-dust-venue-1213",     # second rollback generation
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
    text = path.as_posix()
    return any(k in text for k in KEEP_SUBSTRINGS + load_keep_extra())


def dir_size(path: Path) -> int:
    total = 0
    for root, dirs, files in os.walk(path, followlinks=False):
        # Do not descend into junctions/symlinked dirs (e.g. crates/target links).
        dirs[:] = [d for d in dirs if not os.path.islink(os.path.join(root, d))]
        for name in files:
            try:
                total += os.path.getsize(os.path.join(root, name))
            except OSError:
                pass
    return total


def git(*args: str, cwd: Path = REPO) -> str:
    out = subprocess.run(
        ["git", *args], cwd=str(cwd), capture_output=True, text=True, check=False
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
        entry["kept"] = is_kept(path) or path.resolve() == REPO
        if entry["kept"]:
            entry["class"] = "KEEP-PINNED"
        elif entry["tracked_dirty"]:
            entry["class"] = "REVIEW-TRACKED-DIRTY"
        elif entry.get("branch") is None:
            entry["class"] = "DELETE-CANDIDATE"
        else:
            entry["class"] = "REVIEW-ACTIVE-BRANCH"
    return entries


def dist_dirs(measure: bool) -> list[dict]:
    base = REPO / "dist"
    out = []
    if not base.is_dir():
        return out
    for child in sorted(p for p in base.iterdir() if p.is_dir()):
        entry = {"name": child.name, "path": str(child)}
        entry["size_bytes"] = dir_size(child) if measure else None
        entry["kept"] = is_kept(child) or child.name == "RaceSpectator"
        entry["class"] = "KEEP" if entry["kept"] else "DELETE-CANDIDATE"
        out.append(entry)
    return out


def manifest_for(dist: Path) -> dict:
    files = []
    trio = {}
    for root, dirs, names in os.walk(dist, followlinks=False):
        dirs[:] = [d for d in dirs if not os.path.islink(os.path.join(root, d))]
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
        "dist": dist_dirs(measure=args.sizes in ("dist", "all")),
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
    import stat

    def onerror(func, p, exc_info):
        try:
            os.chmod(p, stat.S_IWRITE | stat.S_IREAD)
            func(p)
        except OSError:
            failures.append(str(p))

    shutil.rmtree(path, onerror=onerror)


def cmd_prune_dist(args) -> int:
    manifest_dir = REPO / "build" / "retention-manifests"
    candidates = [d for d in dist_dirs(measure=False) if d["class"] == "DELETE-CANDIDATE"]
    failures: list[str] = []
    deleted = 0
    for entry in candidates:
        path = Path(entry["path"])
        print(("DELETE " if args.apply else "WOULD-DELETE ") + str(path), flush=True)
        if args.apply:
            manifest_dir.mkdir(parents=True, exist_ok=True)
            (manifest_dir / f"{path.name}.json").write_text(
                json.dumps(manifest_for(path), indent=1), encoding="utf-8"
            )
            rmtree_force(path, failures)
            if not path.exists():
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
    for entry in candidates:
        print(("REMOVE " if args.apply else "WOULD-REMOVE ") + entry["path"])
        if args.apply:
            git("worktree", "remove", "--force", entry["path"])
    print(f"{'removed' if args.apply else 'would remove'} {len(candidates)} worktrees"
          + ("" if args.apply else " (dry-run; pass --apply)"))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_inv = sub.add_parser("inventory")
    p_inv.add_argument("--sizes", choices=["none", "dist", "all"], default="dist")
    p_inv.add_argument("--out", default=None)
    p_inv.set_defaults(fn=cmd_inventory)

    for name, fn in (("prune-dist", cmd_prune_dist), ("prune-worktrees", cmd_prune_worktrees)):
        p = sub.add_parser(name)
        p.add_argument("--apply", action="store_true", help="actually delete (default: dry-run)")
        p.set_defaults(fn=fn)

    args = parser.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
