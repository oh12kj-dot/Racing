"""How long the packaged app takes to its first pictures, and the largest memory use on the way.
  py tools/perf/startup.py PKG OUT [--kinds race,garage] [--reps 3] [--fresh 2] [--x "-SimAppOption"]
race = process start to the first tick of a race that moves. garage = process start to the first garage picture on disk.
--reps runs share one -UserDir (the caches of the run before are there); a run thrown away fills it first.
--fresh runs each get a new, empty -UserDir (no shader pipeline cache, no saved settings).
The disk cache of Windows is warm in every run: this tool does not clear it. Needs a quiet machine; a run that another
build, race or UE process overlaps ends the batch with exit code 9.
"""
import argparse
import json
import statistics as st
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
import bench  # noqa: E402

RES = ["-windowed", "-ResX=1920", "-ResY=1080", "-ForceRes", "-NoVSync", "-NoSplash", "-unattended", "-RenderOffscreen",
       "-SimAppSeed=1812594824", "-SimAppVenueWalls", "-SimAppAudioSilentDeviceCheck"]


def one(pkg, d, kind, user, extra):
    d.mkdir(parents=True, exist_ok=True)
    for f in d.glob("*mark*"):
        f.unlink()
    if kind == "race":
        opts, mark = [f"-SimAppBroadcastHudReport={d.as_posix()}/mark.txt"], d / "mark.txt"
        script = "broadcaststate:tick;waitplay:.05;broadcaststate:moving;waitplay:3;quit"
    else:
        opts, mark, script = ["-SimAppGarage=gt3"], d / "m3_mark.png", "shot:mark;wait:2;quit"  # the app adds m3_
    m = bench.run(pkg, d, RES + opts + extra, script, timeout=300, watch={"mark": mark}, userdir=user, detailed_threads=False)
    if m["contaminated"]:
        print(f"{d.name}: another process ran meanwhile: {m['others'] or m['busy_before']}")
        sys.exit(9)
    at = [t for k, t in m["events"].items() if kind == "garage" or k.endswith(":moving")]
    if m["exit"] != 0 or not at:
        print(f"{d.name}: exit {m['exit']}, no mark")
        sys.exit(8)
    rows = [r.split(",") for r in (d / "samples.csv").read_text().splitlines()[1:]]
    return dict(seconds=min(at), commit_peak_mb=round(max(int(r[2]) for r in rows) / 2**20), vram_peak_mb=round(max(int(r[4]) for r in rows) / 2**20))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pkg", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--kinds", default="race,garage")
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--fresh", type=int, default=2)
    ap.add_argument("--x", default="")
    o = ap.parse_args()
    out, pkg = o.out.resolve(), o.pkg.resolve()
    f = out / "startup.json"
    res = json.loads(f.read_text("utf-8")) if f.exists() else {}
    for kind in o.kinds.split(","):
        plan = [(f"{kind}_warm{i}", out / "user") for i in range(o.reps + 1)] + [(f"{kind}_fresh{i}", None) for i in range(1, o.fresh + 1)]
        for name, user in plan:
            if name in res:
                continue
            if user is None:
                user = out / name / "user"
                if user.exists():
                    sys.exit(f"{user} exists already: a fresh run needs a new OUT folder")
            res[name] = one(pkg, out / name, kind, user, o.x.split())
            print(name, res[name], "(thrown away)" if name.endswith("warm0") else "", flush=True)
            f.write_text(json.dumps(res, indent=1), "utf-8")
        for state in ("warm", "fresh"):
            v = [r["seconds"] for n, r in res.items() if n.startswith(f"{kind}_{state}") and not n.endswith("warm0")]
            if v:
                print(f"{kind} {state}: median {st.median(v):.2f} s, {min(v):.2f} to {max(v):.2f} s in {len(v)} runs")


if __name__ == "__main__":
    main()
