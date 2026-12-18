"""Guards the trackside-furniture site tables (docs/trackside-furniture.md).

ue/Source/RaceSpectator/VenueTracksideSites.h repeats the broadcast rig sites of
assets/tracks/aoyama_ring.cameras.json (arc length and side) so that opaque furniture keeps clear of them.
This fails when the two drift apart, and checks that every flag post is clear of the rigs on its own side.

Usage: py -I tools/check_trackside_sites.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HEADER = ROOT / "ue/Source/RaceSpectator/VenueTracksideSites.h"
CAMERAS = ROOT / "assets/tracks/aoyama_ring.cameras.json"
POST_CLEARANCE_M = 60.0


def main() -> int:
    text = HEADER.read_text(encoding="utf-8")
    rigs = [(float(s), left == "true") for s, left in re.findall(r"\{([\d.]+),(true|false)\}", text.split("FlagPosts")[0])]
    posts = [(float(s), left == "true") for s, left in re.findall(r"\{([\d.]+),(true|false)\}", text.split("FlagPosts")[1])]
    cams = json.loads(CAMERAS.read_text(encoding="utf-8"))["cameras"]
    want = [(float(c["s"]), c["side"] == "left") for c in cams]
    ok = True
    if rigs != want:
        ok = False
        print("FAIL rig table differs from aoyama_ring.cameras.json")
        print("  header :", rigs)
        print("  cameras:", want)
    for s, left in posts:
        for rs, rl in rigs:
            if rl == left and abs(rs - s) < POST_CLEARANCE_M:
                ok = False
                print(f"FAIL flag post s={s:.0f} {'left' if left else 'right'} is within {POST_CLEARANCE_M:.0f} m of the rig at s={rs:.0f}")
    print(f"{len(rigs)} rigs, {len(posts)} flag posts:", "OK" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
