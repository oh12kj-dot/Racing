"""Course-VFX measuring runs (docs/course-vfx/00-baseline.md). bench.py launches and samples one packaged run.
  py scenes.py digest PKG(Development) OUT [--cases S1,S3] [--fast]   SIMAPP digest= of S1-S4, no GPU; --fast: side by side
  py scenes.py timing OUT --a PKG [--b PKG] [--cases S1,S5,S2,S3,S4] [--reps 3] [--early] [--xb "-Switch"] [--xa ...]
  py scenes.py views  PKG OUT CASE [--x "..."] [--only road,gate]  the fixed views, paused at one race time
  py scenes.py effects PKG OUT CASE [--x "..."]         effect moments: stills and 0.1 s sequences
  py scenes.py summary OUT                              table of a timing folder
Another UE / race / build process during a run makes it contaminated and stops the batch (exit 9).
"""
import argparse
import csv
import json
import re
import shutil
import statistics as st
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

import bench

REPO = Path(__file__).resolve().parents[3]
USER = REPO / "target/course-vfx/user"
SEED = "1812594824"
RES = ["-windowed", "-ResX=1920", "-ResY=1080", "-ForceRes", "-NoVSync", "-NoSplash", "-unattended", "-RenderOffscreen"]
BASE = [f"-SimAppSeed={SEED}", "-SimAppVenueWalls", "-SimAppStopAtFinish", "-SimAppAudioSilentDeviceCheck"]
PERF = ["-SimAppPip"]
PIP = "waitplay:3;key:P;"
CLASS = {"S1": ["-SimAppEnableInstantReplay"], "S2": ["-SimAppRoad"], "S3": ["-SimAppFormula"], "S4": ["-SimAppLightRain"],
         "S5": ["-SimAppEnableInstantReplay"]}
COCKPIT = "waitplay:6;select:5;key:I;"
VIEW_T = 60
VIEWS = ("road marshal edgefast edgehairpin edgelast gravelexit hairpin fast stands woodfast woodridge meadow rig1 rig8 "
         "rig13 back local-turn1 gate").split()
SETTLE = "wait:3"


def guard(m, label, strict=True):
    print(f"{label}: exit={m['exit']} wall={m['wall']} contaminated={m['contaminated']} {m['others'] or m['busy_before'] or ''}", flush=True)
    if m["contaminated"] and strict:
        sys.exit(9)
    if m["exit"] != 0:
        sys.exit(8)


def fresh(d):
    shutil.rmtree(d, ignore_errors=True); d.mkdir(parents=True); return d


def digest(pkg, out, cases="S1,S2,S3,S4", fast=False, seconds=0):
    """fast: the cases side by side and the picture clock fixed at 0.1 s a frame. The race is computed on its own thread and
    the digest covers only that, so both ways give the same values (docs/optimize/2026-12-26/03b-faster-checks.md).
    seconds: only that much of the race; compare it with another short run, or with the digest_at lines of a whole race's log."""
    exe = next(pkg.glob("RaceSpectator/Binaries/Win64/RaceSpectator*.exe"))

    def go(s):
        d = fresh(out / s)
        bench.room()
        end = [f"-SimAppSeconds={seconds}"] if seconds else ["-SimAppScript=waitframes:99999999;quit"]
        subprocess.run([str(exe), "RaceSpectator", f"-UserDir={d}", "-nullrhi", "-nosound", "-unattended", "-NoSplash", *BASE, *CLASS[s], "-SimAppLaps=2",
                        *(["-benchmark", "-fps=10"] if fast else []), f"-abslog={d / 'run.log'}", *end], cwd=exe.parent, timeout=1800)
        t = (d / "run.log").read_text("utf-8", "replace")
        v = [(re.findall(rf"SIMAPP {k}=(\S+)", t) or ["0"])[-1] for k in ("digest", "frames_hashed", "finish_frame")]
        print(s, *v, flush=True)
        return s, [v[0], int(v[1]), int(v[2])]
    with ThreadPoolExecutor(4 if fast else 1) as pool:
        got = dict(pool.map(go, cases.split(",")))
    (out / "digests.json").write_text(json.dumps(got, indent=1))


def timing(o):
    out = Path(o.out).resolve()
    arms = [("a", Path(o.a).resolve(), o.xa.split())] + ([("b", Path(o.b or o.a).resolve(), o.xb.split())] if o.b or o.xb else [])

    def go(d, case, pkg, x, body, report=True):
        if (d / "done").exists():
            return
        fresh(d)
        m = bench.run(pkg, d, RES + BASE + PERF + CLASS[case] + x + ([f"-SimAppTimingReport={d / 'timing.csv'}"] if report else []),
                      PIP + body, timeout=300, userdir=USER)
        guard(m, f"{d.parent.name}/{d.name}"); (d / "done").write_text("1")
    for n, pkg, x in arms:
        for case in o.cases.split(","):
            if case != "S5":
                go(out / "warm" / f"{case}_{n}", case, pkg, x, "waitplay:45;quit", False)
    for case in o.cases.split(","):
        reps = o.reps if case in ("S1", "S5") or o.all else 1
        for r in range(1, reps + 1):
            if o.early and r == 3 and len(arms) == 2 and apart(out / case):
                print(f"{case}: two runs of each are far apart, no third")
                break
            for n, pkg, x in (arms if r % 2 else arms[::-1]):
                go(out / case / f"{n}{r}", case, pkg, x, (COCKPIT if case == "S5" else "") + "waitplay:10;perfreset;waitplay:45;quit")


def apart(d):
    """Two runs of each arm are enough when the means of GPU and frame time differ by more than three times the larger spread."""
    v = {n: [stat(d / f"{n}{r}") for r in (1, 2)] for n in "ab"}
    for k in ("gpu", "wall"):
        x, y = ([r[k] for r in v[n]] for n in "ab")
        if abs(st.mean(x) - st.mean(y)) <= 3 * max(max(x) - min(x), max(y) - min(y), .05):
            return False
    return True


def load(f):
    with open(f) as fh:
        r = csv.reader(fh); h = next(r); a = np.array([[float(x) for x in q] for q in r])
    return {k: a[:, i] for i, k in enumerate(h)}


def stat(d):
    """Same window as docs/perf/2026-12-24/apply-check.md: race time 10.5 s to 45 s after the start."""
    t = load(d / "timing.csv"); s = t["race_s"]; m = (s >= s.min() + .5) & (s < s.min() + 44)
    r = {}
    for c in ("wall", "gpu", "game", "render", "effects"):
        v = t[c + "_ms"][m]; r[c] = float(v.mean()); r[c + "95"] = float(np.percentile(v, 95))
    r["fps"] = 1000 / r["wall"]; r["h33"] = int((t["wall_ms"][m] > 33).sum())
    q = [float(x["vram_proc"]) / 2**20 for x in csv.DictReader(open(d / "samples.csv"))]
    r["vram"] = st.median(q[len(q) // 2:]); r["vrampk"] = max(q)
    r["other"] = st.median(float(x["other_cpu_pct"]) for x in csv.DictReader(open(d / "samples.csv")))
    return r


def summary(out):
    keys = "fps gpu gpu95 wall wall95 game game95 render effects effects95 h33 vram vrampk other".split()
    print("case".ljust(10), *(k.rjust(9) for k in keys))
    res = {}
    for c in sorted(p for p in out.iterdir() if p.is_dir() and p.name.startswith("S")):
        arms = {}
        for d in sorted(c.iterdir()):
            if (d / "done").exists():
                r = stat(d); arms.setdefault(d.name[0], []).append(r)
                print(f"{c.name}/{d.name}".ljust(10), *(f"{r[k]:9.2f}" for k in keys))
        res[c.name] = {n: {k: st.mean(x[k] for x in v) for k in keys} for n, v in arms.items()}
        for n, v in res[c.name].items():
            print(f"  mean {n}".ljust(10), *(f"{v[k]:9.2f}" for k in keys))
        if len(arms) == 2:
            print("  b-a".ljust(10), *(f"{res[c.name]['b'][k] - res[c.name]['a'][k]:+9.2f}" for k in keys))
    (out / "summary.json").write_text(json.dumps(res, indent=1))


def shoot(pkg, d, case, script, extra, timeout=1200):
    fresh(d)
    m = bench.run(pkg, d, RES + BASE + CLASS[case] + [*([] if "-HudOn" in extra else ["-SimAppNoHud"]), "-SimAppNoRaceAudio"] + extra, script, timeout=timeout, userdir=USER, detailed_threads=False)
    guard(m, str(d.relative_to(REPO)) if d.is_relative_to(REPO) else str(d), strict=False)
    n, want = len(list(d.glob("*.png"))), script.count("shot:")
    print("  pngs", n, flush=True)
    if n != want:
        print(f"{d}: {want} pictures were asked for", flush=True); sys.exit(8)


def views(pkg, out, case, extra, only=""):
    ops = [f"waitframes:{(VIEW_T + 5) * 60}", "pause", f"seek:{VIEW_T}"]
    for v in only.split(",") if only else VIEWS:
        ops += [f"venueview:{v}", SETTLE, f"shot:{v}"]
    shoot(pkg, out, case, ";".join(ops + ["quit"]), extra)


def effects(pkg, out, case, extra):
    """docs/course-vfx/effect-moments.json: [{name, t, car, view, seq}] per case. seq = frames 0.1 s apart."""
    rows = json.loads((REPO / "docs/course-vfx/effect-moments.json").read_text("utf-8"))[case]
    ops = [f"waitframes:{int(max(r['t'] for r in rows) + 8) * 60}", "pause"]
    for r in rows:
        ops += [f"select:{r['car']}", "venueview:" + ("" if r["view"] == "chase" else r["view"])]
        for i in range(r.get("seq", 1)):
            ops += [f"seek:{r['t'] + .1 * i:.2f}", SETTLE if i == 0 else "wait:1.2", f"shot:{r['name']}_{i:02d}"]
    shoot(pkg, out, case, ";".join(ops + ["quit"]), extra)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("digest"); p.add_argument("pkg", type=Path); p.add_argument("out", type=Path); p.add_argument("--cases", default="S1,S2,S3,S4"); p.add_argument("--fast", action="store_true"); p.add_argument("--seconds", type=int, default=0)
    p = sp.add_parser("timing"); p.add_argument("out"); p.add_argument("--a", required=True); p.add_argument("--b"); p.add_argument("--cases", default="S1,S5,S2,S3,S4")
    p.add_argument("--reps", type=int, default=3); p.add_argument("--all", action="store_true"); p.add_argument("--early", action="store_true"); p.add_argument("--xa", default=""); p.add_argument("--xb", default="")
    p = sp.add_parser("summary"); p.add_argument("out", type=Path)
    for n in ("views", "effects"):
        p = sp.add_parser(n); p.add_argument("pkg", type=Path); p.add_argument("out", type=Path); p.add_argument("case"); p.add_argument("--x", default=""); p.add_argument("--only", default="")
    o = ap.parse_args()
    if o.mode == "digest": digest(o.pkg.resolve(), o.out.resolve(), o.cases, o.fast, o.seconds)
    elif o.mode == "timing": timing(o)
    elif o.mode == "summary": summary(o.out.resolve())
    elif o.mode == "views": views(o.pkg.resolve(), o.out.resolve(), o.case, o.x.split(), o.only)
    else: effects(o.pkg.resolve(), o.out.resolve(), o.case, o.x.split())
