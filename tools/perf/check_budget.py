"""Compares measured numbers with docs/perf/budget.json. Standard library only for --form.
  py tools/perf/check_budget.py --form                                   the shape of budget.json (CI)
  py tools/perf/check_budget.py TIMING [--arm a] [--startup startup.json] [--package PKG\\Windows] [--partial]
TIMING is the output folder of tools/diagnostics/course_vfx/scenes.py timing; each scene uses the mean of its runs.
A number of the budget that was not measured is a failure, unless --partial is given.
Exit code: 0 within the budget, 1 over it or not measured, 2 a broken budget.json.
"""
import argparse
import json
import statistics
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BUDGET = REPO / "docs/perf/budget.json"
# name in budget.json: name in scenes.py stat()
SCENE = {"gpu_ms": "gpu", "gpu_p95_ms": "gpu95", "game_p95_ms": "game95", "frames_over_33ms": "h33", "vram_mb": "vram"}
SCENES = ("S1", "S2", "S3", "S4", "S5")
STARTUP = ("race_warm_s", "race_fresh_s", "garage_warm_s")
TOP = {"about", "measured", "scenes", "startup", "package"}


def form(b):
    """The faults in the shape of a budget."""
    bad = []

    def num(where, v, whole=False):
        if isinstance(v, bool) or not isinstance(v, (int, float)) or v < 0 or whole and v != int(v):
            bad.append(f"{where}: not a number of 0 or more: {v!r}")

    if not isinstance(b, dict):
        return ["the file is not an object"]
    for k in sorted(TOP ^ set(b)):
        bad.append(f"{k}: {'missing' if k in TOP else 'unknown'}")
    for k in ("commit", "machine", "date"):
        if not str((b.get("measured") or {}).get(k, "")).strip():
            bad.append(f"measured.{k}: missing")
    for part, names, keys in (("scenes", SCENES, tuple(SCENE)), ("startup", None, STARTUP), ("package", None, ("size_mb",))):
        v = b.get(part)
        if not isinstance(v, dict):
            continue
        for where, row, want in ([(f"{part}.{n}", v.get(n), keys) for n in names] if names else [(part, v, keys)]):
            if not isinstance(row, dict):
                bad.append(f"{where}: missing")
                continue
            for k in sorted(set(want) ^ set(row)):
                bad.append(f"{where}.{k}: {'missing' if k in want else 'unknown'}")
            for k in want:
                if k in row:
                    num(f"{where}.{k}", row[k], k == "frames_over_33ms")
        if names:
            bad += [f"{part}.{n}: unknown" for n in v if n not in names]
    return bad


def compare(b, got):
    """Rows (name, measured or None, limit, verdict) in the order of the budget. got: {"scenes": {S1: {...}}, "startup": {...}, "package": {...}}."""
    rows = []
    for part, want in [(f"scenes.{s}", b["scenes"][s]) for s in SCENES] + [("startup", b["startup"]), ("package", b["package"])]:
        have = got.get("scenes", {}).get(part[7:], {}) if part.startswith("scenes.") else got.get(part, {})
        for k, limit in want.items():
            v = have.get(k)
            rows.append((f"{part}.{k}", v, limit, "not measured" if v is None else "ok" if v <= limit else "OVER"))
    return rows


def measured(o):
    got = {"scenes": {}, "startup": {}, "package": {}}
    if o.timing:
        sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
        import scenes  # Windows only; needs numpy
        for s in SCENES:
            runs = [scenes.stat(d) for d in sorted((o.timing / s).glob(f"{o.arm}[0-9]*")) if (d / "done").exists()]
            if runs:
                got["scenes"][s] = {k: statistics.mean(r[v] for r in runs) for k, v in SCENE.items()}
    if o.startup:
        res = json.loads(o.startup.read_text("utf-8"))
        for k in STARTUP:
            kind, state, _ = k.split("_")
            v = [r["seconds"] for n, r in res.items() if n.startswith(f"{kind}_{state}") and not n.endswith("warm0")]
            if v:
                got["startup"][k] = statistics.median(v)
    if o.package:
        got["package"]["size_mb"] = sum(f.stat().st_size for f in o.package.rglob("*") if f.is_file()) / 2**20
    return got


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("timing", type=Path, nargs="?")
    ap.add_argument("--form", action="store_true")
    ap.add_argument("--arm", default="a")
    ap.add_argument("--startup", type=Path)
    ap.add_argument("--package", type=Path)
    ap.add_argument("--partial", action="store_true")
    ap.add_argument("--budget", type=Path, default=BUDGET)
    o = ap.parse_args(argv)
    b = json.loads(o.budget.read_text("utf-8"))
    bad = form(b)
    if bad:
        print("\n".join(bad))
        return 2
    if o.form:
        print(f"{o.budget.name}: the shape is right")
        return 0
    rows = compare(b, measured(o))
    for name, v, limit, verdict in rows:
        print(f"{name:28} {'-' if v is None else format(v, '9.2f'):>9}  limit {limit:9.2f}  {verdict}")
    over = sum(r[3] == "OVER" for r in rows)
    left = sum(r[3] == "not measured" for r in rows)
    print(f"over the budget: {over}, not measured: {left}")
    return 1 if over or left and not o.partial else 0


if __name__ == "__main__":
    sys.exit(main())
