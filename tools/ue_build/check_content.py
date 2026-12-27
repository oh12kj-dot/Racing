"""Checks ue/Content (not in git) against the list in tools/ue_build/content-manifest.json. Reads only.
  py -I tools/ue_build/check_content.py [--content ue/Content] [--list 20]
  py -I tools/ue_build/check_content.py --write      records the assets of this folder as the right ones
The packager cooks whatever lies in ue/Content of its own work folder, so two folders with different assets make two
different games from one commit. The list holds the size and the SHA-256 of every file, and the script that makes it.
Exit code: 0 the same, 1 files differ, are missing or are extra, 2 no folder or a broken list.
"""
import argparse
import fnmatch
import hashlib
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MANIFEST = Path(__file__).with_name("content-manifest.json")


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    return h.hexdigest()


def scan(root):
    return {p.relative_to(root).as_posix(): [p.stat().st_size, digest(p)] for p in sorted(root.rglob("*")) if p.is_file()}


def difference(want, have):
    """(missing, extra, changed) paths."""
    return (sorted(want.keys() - have.keys()), sorted(have.keys() - want.keys()),
            sorted(k for k in want.keys() & have.keys() if list(want[k]) != list(have[k])))


def maker(path, made_by):
    """The script that makes an asset; None when no script does; "" when the list does not say."""
    return next((s for pattern, s in made_by if fnmatch.fnmatchcase(path, pattern)), "")


def load(path):
    m = json.loads(path.read_text("utf-8"))
    if not m["files"] or any(len(v) != 2 or len(v[1]) != 64 for v in m["files"].values()):
        raise ValueError("files must be path: [size, sha256]")
    return m


def save(path, m):
    """One file per line, so that a change of one asset is a change of one line."""
    j = lambda v: json.dumps(v, ensure_ascii=False)
    head = "".join(f" {j(k)}: {j(v)},\n" for k, v in m.items() if k not in ("files", "made_by"))
    made = ",\n".join(f"  {j(v)}" for v in m["made_by"])
    files = ",\n".join(f"  {j(k)}: {j(v)}" for k, v in sorted(m["files"].items()))
    path.write_text(f'{{\n{head} "made_by": [\n{made}\n ],\n "files": {{\n{files}\n }}\n}}\n', "utf-8", newline="\n")


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--content", type=Path, default=REPO / "ue/Content")
    ap.add_argument("--manifest", type=Path, default=MANIFEST)
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--list", type=int, default=20, help="how many paths to show of each kind")
    o = ap.parse_args(argv)
    try:
        m = load(o.manifest)
    except (OSError, ValueError, KeyError, TypeError) as e:
        print(f"content list {o.manifest}: {e}")
        return 2
    root = o.content.resolve()
    if not root.is_dir():
        print(f"no folder {root}")
        return 2
    have = scan(root)
    kinds = dict(zip(("missing", "extra", "changed"), difference(m["files"], have)))
    for kind, paths in kinds.items():
        for p in paths[:o.list]:
            print(f"{kind:8} {p}  ({maker(p, m['made_by']) or 'no script'})")
        if len(paths) > o.list:
            print(f"{kind:8} ... and {len(paths) - o.list} more")
    print(f"{root}: {len(have)} files, " + ", ".join(f"{len(v)} {k}" for k, v in kinds.items()))
    if o.write:
        m["files"] = have
        save(o.manifest, m)
        print(f"wrote {o.manifest}")
        return 0
    return 1 if any(kinds.values()) else 0


if __name__ == "__main__":
    sys.exit(main())
