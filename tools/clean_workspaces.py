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
    "RaceSpectator-heli-1215",           # current desktop shortcut target (2026-12-15)
    "RaceSpectator-people-motion-59fa50df",  # rollback generation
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


# build/ top-level dirs kept intact by prune-build regardless of age.
# Set chosen 2026-12-13 for the <=25 GB build budget: retention manifests,
# the canonical distribution staging, the referenced startfix evidence tree,
# and Dec-13 QA outputs. Branch-checked-out worktrees are also kept (their
# branch ref survives removal, but an intact tree avoids disturbing owners).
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
}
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
        dirs[:] = [d for d in dirs if not os.path.islink(os.path.join(root, d))]
        for name in files:
            try:
                st = os.stat(os.path.join(root, name))
            except OSError:
                continue
            total += st.st_size
            latest = max(latest, st.st_mtime)
    return total, latest


def strip_links(path: Path) -> int:
    """Remove symlink/junction entries inside path (bottom-up).

    Junction targets (repo crates/, target/, ue/Content) must survive when a
    staging tree is deleted, and neither shutil.rmtree nor git worktree
    remove is trusted around junctions. os.rmdir on a junction removes the
    junction itself; os.unlink handles file links.
    """
    removed = 0
    for root, dirs, files in os.walk(path, topdown=False, followlinks=False):
        for name in files:
            p = Path(root) / name
            if p.is_symlink():
                p.unlink()
                removed += 1
        for name in dirs:
            p = Path(root) / name
            if p.is_symlink():
                try:
                    p.rmdir()
                except OSError:
                    p.unlink()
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
            if src.is_symlink() or src.stat().st_size > 200_000_000:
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


def copy_evidence(top: Path, dest_base: Path) -> int:
    """Copy small evidence files (shots/logs) out of a tree about to be deleted."""
    copied_bytes = 0
    dest = dest_base / top.name
    for root, dirs, files in os.walk(top, followlinks=False):
        dirs[:] = [
            d for d in dirs
            if not os.path.islink(os.path.join(root, d)) and d not in EVIDENCE_EXCLUDE_PARTS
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

    plan = []  # (action, top_path, size, detail)
    for top in sorted(build.iterdir(), key=lambda p: p.name.lower()):
        if not top.is_dir() or top.is_symlink():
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

    for name, fn in (("prune-dist", cmd_prune_dist), ("prune-worktrees", cmd_prune_worktrees), ("prune-build", cmd_prune_build)):
        p = sub.add_parser(name)
        p.add_argument("--apply", action="store_true", help="actually delete (default: dry-run)")
        p.set_defaults(fn=fn)

    args = parser.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
