"""The fixed pictures of the app: take them the same way every time, and compare them with a base version.

  py -X utf8 tools/diagnostics/visual_check/visual_check.py take PKG OUT [--set quick|part|all] [--only views,effects,screens]
  py -X utf8 tools/diagnostics/visual_check/visual_check.py check CAND BASE_A BASE_B [BASE_C] [--set quick|part|all] [--sheet DIR]

quick: 3 starts of the app: one race (6 fixed views, HUD, cockpit, settings, keys), the menu, a garage. part: 9 starts, with
every class of garage, the test drive, the end of a race and the wet. all: every screen of shots.json, 18 views dry and
wet, the effect moments of S1-S4. PKG is the Windows folder of a package. The fixed views and effects are those of course_vfx/scenes.py.

A picture passes when it differs from the nearest base picture by no more than the base pictures of its group differ from each
other (mean, and the largest 16x16 block). Take the base at least twice. When a picture is outside, take base and
candidate once more and pass three bases; a shifted shape, shadow or reflection fails whatever the numbers say.
Screens marked "moving" in shots.json are live coverage: look at them, they are not measured.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
VFX = HERE.parent / "course_vfx" / "scenes.py"
TABLE = json.loads((HERE / "shots.json").read_text("utf-8"))


SETS = {"quick": ("quick",), "part": ("quick", "part"), "all": ("quick", "part", None)}
SCENES = [("views/dry", "views", "S1"), ("views/wet", "views", "S4")] + [(f"effects/{c}", "effects", c) for c in ("S1", "S2", "S3", "S4")]


def take(o):
    only = o.only.split(",") if o.only else ["views", "effects", "screens"]
    runs = [[VFX, mode, o.pkg, o.out / folder, case] for folder, mode, case in SCENES if o.set == "all" and mode in only]
    if "screens" in only:
        names = [r["name"] for r in TABLE["screens"] if r.get("set") in SETS[o.set]]
        runs.append([HERE / "app_checks.py", "shots", o.pkg, o.out / "screens", "--only", ",".join(names)])
    return any([subprocess.run([sys.executable, "-X", "utf8", *map(str, c)]).returncode for c in runs])


def check(o):
    """Every group and picture of the set must be there; without --set, everything the base folders hold."""
    bad = 0
    moving = [r["name"] for r in TABLE["screens"] if r.get("moving")]
    moving += [r["name"] for r in TABLE["screens"] if r.get("set") not in SETS[o.set or "all"]]
    for g, rule in [(f, []) for f, _, _ in SCENES] + [("screens", ["--skip", *moving, *TABLE["bar"]]), ("screens", ["--only", *TABLE["bar"]])]:
        base = [b / g for b in o.base if (b / g).exists()]
        if g != "screens" and (o.set in ("quick", "part") or not o.set and not base):
            continue
        print(f"== {g}{' (with the playback bar)' if '--only' in rule else ''}", flush=True)
        if len(base) < 2:
            print("fewer than two base folders"); bad += 1; continue
        if not (o.cand / g).exists():
            print("MISSING: no such pictures were taken"); bad += 1; continue
        sheet = ["--sheet", o.sheet / g] if o.sheet else []
        bad += subprocess.run([sys.executable, "-X", "utf8", *map(str, [HERE / "compare_images.py", "check", o.cand / g, "--base", *base, *sheet, *rule])]).returncode != 0
    return bad > 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    sp = ap.add_subparsers(dest="mode", required=True)
    p = sp.add_parser("take"); p.add_argument("pkg", type=Path); p.add_argument("out", type=Path)
    p.add_argument("--set", choices=tuple(SETS), default="all"); p.add_argument("--only", default="")
    p = sp.add_parser("check"); p.add_argument("cand", type=Path); p.add_argument("base", type=Path, nargs="+"); p.add_argument("--sheet", type=Path)
    p.add_argument("--set", choices=tuple(SETS))
    a = ap.parse_args()
    sys.exit(take(a) if a.mode == "take" else check(a))
