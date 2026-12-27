"""Pictures of the app's own screens and the app's self-tests, for before/after checks of the UE code.
  py -I tools/diagnostics/visual_check/app_checks.py shots PKG OUT [--only menu,settings,...]   menu, settings, garages, drive, cockpit, HUD, finish, series
  py -I tools/diagnostics/visual_check/app_checks.py tests PKG OUT                              every self-test switch, exit code and report
  py -I tools/diagnostics/visual_check/app_checks.py flow PKG OUT                               (Development) what the director shows, frame by frame
  py -I tools/diagnostics/visual_check/app_checks.py flowdiff OUT_A OUT_B                       compares two flow folders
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
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
import bench  # noqa: E402

RES = ["-windowed", "-ResX=1920", "-ResY=1080", "-ForceRes", "-NoVSync", "-NoSplash", "-RenderOffscreen"]
SEED = ["-SimAppSeed=1812594824", "-SimAppVenueWalls", "-SimAppNoRaceAudio", "-SimAppBarIdle=600"]
TABLE = json.loads(Path(__file__).with_name("shots.json").read_text("utf-8"))
SHOTS = {r["name"]: (r["options"], r["script"].replace("{hold}", TABLE["hold"])) for r in TABLE["screens"]}
# name: options
TESTS = {
    "DirectorTest": ["-SimAppDirectorTest"], "VenueSightTest": ["-SimAppVenueSightTest"], "FacilityTest": ["-SimAppFacilityTest"],
    "RoadDetailTest": ["-SimAppRoadDetailTest"], "FieldFinishTest": ["-SimAppFieldFinishTest"],
    "InstantReplayTest": ["-SimAppInstantReplayTest"], "LiveCameraTest": ["-SimAppLiveCameraTest"],
    "DisplayPresetTest": ["-SimAppDisplayPresetTest", "-SimAppResolutionReport={out}/preset.txt"],
    "HdrTest": ["-SimAppHdrTest", "-SimAppHdrReport={out}/hdr.txt"],
    "HudAutoHideTest": ["-SimAppHudAutoHideTest", "-SimAppHudAutoHideReport={out}/autohide.txt"],
    "VenuePATest": ["-SimAppVenuePATest", "-SimAppAudioSilentDeviceCheck", "-SimAppScript=waitplay:1;quit"],  # says ok=1 in the log of the Development build
    "Menu5click": ["-SimAppRaceMenuTest=5-click", "-SimAppRaceMenuReport={out}/menu.txt"],
    "Menu8keyRainDamage": ["-SimAppRaceMenuTest=8-key", "-SimAppRaceMenuTestRain", "-SimAppRaceMenuTestDamage", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuFormula": ["-SimAppRaceMenuTest=formula-key", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuRoad": ["-SimAppRaceMenuTest=road-click", "-SimAppRaceMenuReport={out}/menu.txt"],
    "MenuRoundTrip": ["-SimAppMenuRoundTrip={out}/trip.txt"],
}
REPORTS = ["-SimAppLiveCameraReport={out}/camera.txt", "-SimAppBroadcastReport={out}/broadcast.txt",
           "-SimAppInstantReplayReport={out}/replay.txt"]
# A fixed step (-benchmark -fps=60; the Development build only, Shipping ignores it) and a race computed ahead before the
# first picture make every shown frame the same in two runs of one build. No picture is drawn. The intro waits by
# the wall clock, so it runs as usual.
STEP = ["-benchmark", "-fps=60", "-SimAppStopAtFinish"]
FLOWS = {
    "live": (["-SimAppEnableInstantReplay", "-SimAppPreroll=140"], "waitplay:130"),
    "jumps": (["-SimAppEnableInstantReplay", "-SimAppPreroll=205"], "waitplay:12;nextpass;waitplay:60;seek:30;waitplay:36;select:7;"
              "waitplay:42;skip:20;waitplay:75;speed:4;waitplay:110;speed:1;waitplay:120"),
    "wet": (["-SimAppLightRain", "-SimAppEnableInstantReplay", "-SimAppPreroll=90"], "waitplay:80"),
    "road": (["-SimAppRoad", "-SimAppPreroll=90"], "waitplay:80"),
    "formula": (["-SimAppFormula", "-SimAppPreroll=90"], "waitplay:80"),
    "grid": (["-SimAppEnableGridShow", "-SimAppPreroll=30"], "waitplay:15"),
    "grid_skip": (["-SimAppEnableGridShow", "-SimAppPreroll=30"], "waitgrid:-14;seekgrid:-0.05;waitplay:15"),
    "intro": (["-SimAppRaceMenuTest=5-key", "-SimAppEnableBroadcastIntro", "-SimAppEnableGridShow", "-SimAppBroadcastIntroReport={out}/intro.txt",
               "-SimAppRaceMenuReport={out}/menu.txt", "-SimAppBroadcastIntroCapture={out}/intro.png", "-SimAppRaceHudCapture={out}/first.png"], ""),
}
# The pit crews of a race with stops take several minutes to compute: only with --only pits_gt3,pits_formula,pits_road.
PIT_AT = ("-.64", "2.53", "5.69", "7.83", "8.92", "12.3")
PITS = "".join(f"pitseek:1,{t};waitplay:.1;pitcrewstate:{i}.txt;" for i, t in enumerate(PIT_AT)) + "pitseek:2,2.53;waitplay:.1;pitcrewstate:other.txt"
for _name, _opts in (("pits_gt3", []), ("pits_formula", ["-SimAppFormula"]), ("pits_road", ["-SimAppRoad"])):
    FLOWS[_name] = (_opts + ["-SimAppLaps=8", "-SimAppPreroll=560", "-SimAppPitCrewReport={out}/pit"], PITS)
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
    runs = sorted(p for p in a.iterdir() if (p / "kept.json").exists()) if a.is_dir() else []
    if not runs:
        print(f"NOTHING TO COMPARE in {a}")
        return 1
    for d in runs:
        if not (b / d.name / "kept.json").exists():
            print(f"{d.name}: MISSING")
            bad += 1
            continue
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
    seed = [s for s in SEED if s != "-SimAppNoRaceAudio" or "-SimAppAudioSilentDeviceCheck" not in a]
    m = bench.run(pkg, d, RES + seed + a, script + ";quit" if script else "", timeout=timeout, userdir=d / "user", detailed_threads=False)
    kept = {}
    for f in sorted(d.glob("*.txt")):
        kept[f.name] = f.read_text("utf-8", "replace")
    for f in (d / "user").rglob("GameUserSettings.ini"):
        kept["GameUserSettings.ini"] = f.read_text("utf-8-sig", "replace")
    for f in (d / "user/Saved/Logs").glob("RaceSpectator.log"):
        said = re.findall(r"SIMAPP [^\n]*(?:self-?test|test=)[^\n]*", f.read_text("utf-8", "replace"), re.I)
        if said:
            kept["log.txt"] = "\n".join(said) + "\n"
    r = dict(exit=m["exit"], killed=m["killed"], wall=m["wall"], pngs=sorted(p.name for p in d.glob("*.png")),
             text={k: hashlib.sha256(v.encode()).hexdigest()[:16] for k, v in kept.items()})
    (d / "kept.json").write_text(json.dumps(kept, ensure_ascii=False, indent=1), "utf-8")
    print(f"{name}: exit={r['exit']} killed={r['killed']} wall={r['wall']} {r['pngs'] or ''} {r['text'] or ''}", flush=True)
    return r


def shown(pkg, out, name, opts, script, timeout):
    """go(), again (three times at most) while a picture still shows the loading screen: the waits of a script count
    seconds, and a busy machine can still be loading then. That screen is a plain field; its PNG has about 45 KB, the
    smallest real screen (the menu) 115 KB."""
    for _ in range(3):
        r = go(pkg, out, name, opts, script, timeout)
        early = [p.name for p in (out / name).glob("*.png") if p.stat().st_size < 80_000]
        if not early:
            break
        print(f"{name}: the loading screen in {early}", flush=True)
        r["loading"] = early
    return r


def main():
    ap = argparse.ArgumentParser()
    sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("flowdiff")
    p.add_argument("a", type=Path)
    p.add_argument("b", type=Path)
    sp.add_parser("names")
    for n in ("shots", "tests", "flow"):
        p = sp.add_parser(n)
        p.add_argument("pkg", type=Path)
        p.add_argument("out", type=Path)
        p.add_argument("--only", default="")
        p.add_argument("--jobs", type=int, default=1, help="runs at once (flow and tests need no quiet machine)")
        p.add_argument("--x", default="", help="extra options for every run")
    o = ap.parse_args()
    if o.mode == "flowdiff":
        sys.exit(1 if flowdiff(o.a.resolve(), o.b.resolve()) else 0)
    if o.mode == "names":
        print(json.dumps(dict(shots=list(SHOTS), tests=list(TESTS), flow=list(FLOWS))))
        return
    out = o.out.resolve()
    flows = {k: (v[0] + ([] if k == "intro" else STEP + REPORTS + ["-nullrhi", "-nosound"]), v[1]) for k, v in FLOWS.items()}
    table = {"shots": SHOTS, "flow": flows, "tests": {k: (v, "") for k, v in TESTS.items()}}[o.mode]
    names = [n for n in table if n in o.only.split(",") or not o.only and not n.startswith("pits_")]
    with ThreadPoolExecutor(o.jobs) as pool:
        res = dict(zip(names, pool.map(lambda n: (shown if o.mode == "shots" else go)(o.pkg.resolve(), out, n, table[n][0] + o.x.split(), table[n][1], 1200 if n.startswith("pits_") else 420), names)))
    f = out / f"{o.mode}.json"
    old = json.loads(f.read_text("utf-8")) if f.exists() else {}
    f.write_text(json.dumps({**old, **res}, indent=1), "utf-8")
    bad = [n for n, r in res.items() if r["killed"] or r.get("loading") or (o.mode == "tests" and r["exit"] != 0)]
    print("NOT PASSED:", bad or "none")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
