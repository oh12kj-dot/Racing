"""Pictures of the app's own screens and the app's self-tests, for before/after checks of the UE code.
  py -I tools/perf/screens.py shots PKG OUT [--only menu,settings,...]   menu, settings, garages, drive, cockpit, HUD, finish, series
  py -I tools/perf/screens.py tests PKG OUT                              every self-test switch, exit code and report
  py -I tools/perf/screens.py flow PKG OUT                               what the director shows, frame by frame, at a fixed time step
  py -I tools/perf/screens.py flowdiff OUT_A OUT_B                       compares two flow folders
Each run gets its own -UserDir under OUT, so no saved setting of the player is read or written.
bench.py (tools/diagnostics/course_vfx) launches and watches the run.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
import bench  # noqa: E402

RES = ["-windowed", "-ResX=1920", "-ResY=1080", "-ForceRes", "-NoVSync", "-NoSplash", "-RenderOffscreen"]
SEED = ["-SimAppSeed=1812594824", "-SimAppVenueWalls", "-SimAppNoRaceAudio", "-SimAppBarIdle=600"]
HOLD = "waitframes:2700;pause;seek:40;wait:3;"
# name: (options with {out} for the output folder, script)
SHOTS = {
    "menu": (["-SimAppRaceMenuTest=5-key", "-SimAppRaceMenuCapture={out}/menu.png", "-SimAppRaceHudCapture={out}/menu_race.png",
              "-SimAppRaceMenuReport={out}/menu.txt"], ""),
    "settings": (["-SimAppSettingsTest=write", "-SimAppSettingsCapture={out}/settings.png", "-SimAppSettingsReport={out}/settings.txt"], ""),
    "garage_gt3": (["-SimAppGarage=gt3"], "wait:4;garagepose:35,12,620,50;wait:3;shot:garage_gt3"),
    "garage_formula": (["-SimAppGarage=formula"], "wait:4;garagepose:35,12,620,50;wait:3;shot:garage_formula"),
    "garage_road": (["-SimAppGarage=road"], "wait:4;garagepose:35,12,620,50;wait:3;shot:garage_road"),
    "drive": (["-SimAppGarage=road", "-SimAppTestDrive"], "wait:6;shot:drive"),
    "hud": (["-SimAppStopAtFinish"], HOLD + "venueview:road;wait:3;shot:hud;key:Tab;wait:1;shot:hud_clean;key:Tab;wait:1;shot:hud_back"),
    "cockpit": (["-SimAppStopAtFinish"], HOLD + "select:5;key:I;wait:3;shot:cockpit;key:Tab;wait:1;shot:cockpit_hud"),
    "keys": (["-SimAppStopAtFinish", "-SimAppBroadcastHudReport={out}/keys.txt", "-SimAppBoardReport={out}/board.txt"],
             HOLD + "select:3;broadcaststate:select;key:P;wait:1;broadcaststate:P;key:P;key:C;wait:1;shot:key_camera;broadcaststate:C;"
             "key:X;wait:1;shot:key_free;key:X;key:A;broadcaststate:A;boardstate:board;key:SpaceBar;broadcaststate:space;key:SpaceBar;"
             "key:Right;broadcaststate:right;key:Left;broadcaststate:left;key:M;broadcaststate:M"),
    "finish": (["-SimAppLaps=1", "-SimAppStopAtFinish"], "waitframes:99999999;seekfinish:6;pause;venueview:gate;wait:3;shot:finish"),
    "series": (["-SimAppLaps=1", "-SimAppStopAtFinish", "-SimAppSeries={out}/series.txt"],
               "waitframes:99999999;seekfinish:14;wait:3;pause;venueview:gate;wait:3;shot:series"),
    "wet_hud": (["-SimAppLightRain", "-SimAppStopAtFinish"], HOLD + "venueview:road;wait:3;shot:wet_hud"),
}
# name: (options, needs a picture)
TESTS = {
    "DirectorTest": ["-SimAppDirectorTest"], "VenueSightTest": ["-SimAppVenueSightTest"], "FacilityTest": ["-SimAppFacilityTest"],
    "RoadDetailTest": ["-SimAppRoadDetailTest"], "FieldFinishTest": ["-SimAppFieldFinishTest"],
    "InstantReplayTest": ["-SimAppInstantReplayTest"], "LiveCameraTest": ["-SimAppLiveCameraTest"],
    "DisplayPresetTest": ["-SimAppDisplayPresetTest", "-SimAppResolutionReport={out}/preset.txt"],
    "HdrTest": ["-SimAppHdrTest", "-SimAppHdrReport={out}/hdr.txt"],
    "HudAutoHideTest": ["-SimAppHudAutoHideTest", "-SimAppHudAutoHideReport={out}/autohide.txt"],
    "VenuePATest": ["-SimAppVenuePATest"],
    "Menu5click": ["-SimAppRaceMenuTest=5-click", "-SimAppRaceMenuReport={out}/menu.txt"],
    "Menu8keyRainDamage": ["-SimAppRaceMenuTest=8-key", "-SimAppRaceMenuTestRain", "-SimAppRaceMenuTestDamage", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuFormula": ["-SimAppRaceMenuTest=formula-key", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuRoad": ["-SimAppRaceMenuTest=road-click", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuRoundTrip": ["-SimAppMenuRoundTrip={out}/trip.txt"],
}
REPORTS = ["-SimAppLiveCameraReport={out}/camera.txt", "-SimAppBroadcastReport={out}/broadcast.txt",
           "-SimAppInstantReplayReport={out}/replay.txt"]
# A fixed step (-benchmark -fps=60) and a race computed ahead make every shown frame the same in two runs of one build.
STEP = ["-benchmark", "-fps=60", "-SimAppStopAtFinish"]
AHEAD = "pause;waitframes:{n};play;"
FLOWS = {
    "live": (["-SimAppEnableInstantReplay"], AHEAD.format(n=9000) + "waitplay:130"),
    "jumps": (["-SimAppEnableInstantReplay"], AHEAD.format(n=9000) + "waitplay:12;nextpass;waitplay:60;seek:30;waitplay:36;select:7;"
              "waitplay:42;skip:20;waitplay:75;speed:4;waitplay:110;speed:1;waitplay:120"),
    "wet": (["-SimAppLightRain", "-SimAppEnableInstantReplay"], AHEAD.format(n=6000) + "waitplay:80"),
    "road": (["-SimAppRoad"], AHEAD.format(n=6000) + "waitplay:80"),
    "formula": (["-SimAppFormula"], AHEAD.format(n=6000) + "waitplay:80"),
    "grid": (["-SimAppEnableGridShow"], AHEAD.format(n=3000) + "waitplay:15"),
    "grid_skip": (["-SimAppEnableGridShow"], AHEAD.format(n=3000) + "waitgrid:-14;seekgrid:-0.05;waitplay:15"),
    "intro": (["-SimAppRaceMenuTest=5-key", "-SimAppEnableBroadcastIntro", "-SimAppEnableGridShow", "-SimAppBroadcastIntroReport={out}/intro.txt",
               "-SimAppRaceMenuReport={out}/menu.txt", "-SimAppBroadcastIntroCapture={out}/intro.png", "-SimAppRaceHudCapture={out}/first.png"], ""),
}
CUT = ("kind", "rig", "car", "replay")


def cuts(text):
    """The rows of a camera report in which another picture begins: (kind, rig, car, replay, race time)."""
    rows = [r.split(",") for r in text.strip().splitlines()]
    if not rows:
        return []
    at = {k: i for i, k in enumerate(rows[0])}
    out, last = [], None
    for r in rows[1:]:
        now = tuple(r[at[k]] for k in CUT)
        if now != last:
            out.append((*now, float(r[at["race_s"]])))
        last = now
    return out


def flowdiff(a, b):
    bad = 0
    for d in sorted(p for p in a.iterdir() if (p / "kept.json").exists()):
        x, y = (json.loads((q / d.name / "kept.json").read_text("utf-8")) for q in (a, b))
        for f in sorted(x):
            if f in ("GameUserSettings.ini", "intro.txt"):
                continue
            if x[f] == y.get(f):
                print(f"{d.name}/{f}: same ({len(x[f].splitlines())} rows)")
                continue
            if f == "camera.txt":
                p, q = cuts(x[f]), cuts(y.get(f, ""))
                order = [c[:-1] for c in p] == [c[:-1] for c in q]
                off = max((abs(m[-1] - n[-1]) for m, n in zip(p, q)), default=0.0)
                print(f"{d.name}/{f}: DIFFERENT; cuts {len(p)}/{len(q)} order {'same' if order else 'DIFFERENT'} largest time difference {off:.3f} s")
            else:
                print(f"{d.name}/{f}: DIFFERENT")
            bad += 1
    print("DIFFERENT FILES:", bad)
    return bad


def go(pkg, out, name, opts, script, timeout):
    d = out / name
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    a = [o.replace("{out}", d.as_posix()) for o in opts]
    m = bench.run(pkg, d, RES + SEED + a, script + ";quit" if script else "", timeout=timeout, userdir=d / "user", detailed_threads=False)
    kept = {}
    for f in sorted(d.glob("*.txt")):
        kept[f.name] = f.read_text("utf-8", "replace")
    for f in (d / "user").rglob("GameUserSettings.ini"):
        kept["GameUserSettings.ini"] = f.read_text("utf-8-sig", "replace")
    r = dict(exit=m["exit"], killed=m["killed"], wall=m["wall"], pngs=sorted(p.name for p in d.glob("*.png")),
             text={k: hashlib.sha256(v.encode()).hexdigest()[:16] for k, v in kept.items()})
    (d / "kept.json").write_text(json.dumps(kept, ensure_ascii=False, indent=1), "utf-8")
    print(f"{name}: exit={r['exit']} killed={r['killed']} wall={r['wall']} {r['pngs'] or ''} {r['text'] or ''}", flush=True)
    return r


def main():
    ap = argparse.ArgumentParser()
    sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("flowdiff")
    p.add_argument("a", type=Path)
    p.add_argument("b", type=Path)
    for n in ("shots", "tests", "flow"):
        p = sp.add_parser(n)
        p.add_argument("pkg", type=Path)
        p.add_argument("out", type=Path)
        p.add_argument("--only", default="")
        p.add_argument("--x", default="", help="extra options for every run")
    o = ap.parse_args()
    if o.mode == "flowdiff":
        sys.exit(1 if flowdiff(o.a.resolve(), o.b.resolve()) else 0)
    out = o.out.resolve()
    flows = {k: (v[0] + STEP + ([] if k == "intro" else REPORTS), v[1]) for k, v in FLOWS.items()}
    table = {"shots": SHOTS, "flow": flows, "tests": {k: (v, "") for k, v in TESTS.items()}}[o.mode]
    names = [n for n in table if not o.only or n in o.only.split(",")]
    res = {n: go(o.pkg.resolve(), out, n, table[n][0] + o.x.split(), table[n][1], 420) for n in names}
    f = out / f"{o.mode}.json"
    old = json.loads(f.read_text("utf-8")) if f.exists() else {}
    f.write_text(json.dumps({**old, **res}, indent=1), "utf-8")
    bad = [n for n, r in res.items() if r["killed"] or (o.mode == "tests" and r["exit"] != 0)]
    print("NOT PASSED:", bad or "none")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
