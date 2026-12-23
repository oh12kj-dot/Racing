"""Do the standing spectators of the venue-liveliness pass stand in a fixed rig's line of sight?

VenueTracksideSites.h lists CrowdZones (venue wall, arc-length span). VenueTracksideCrowd.inl stands people
1.8..4.2 m behind the wall face, up to 1.95 m tall, skipping CrowdRigWindow (60 m) around a rig on the same
side, SightClear spans (as for an opaque banner) and CrowdPostWindow (14 m) around a flag post. This tool
models each zone as a solid strip 1.6..6.5 m behind the wall face (wider than the people, to be safe), from
the wall foot up to 1.95 m above it, and casts the same rig->car rays as tools/check_trackside_sight.py
(eye 2.9..21 m, cars on the road from 400 m before to 180 m past the rig). It fails when a ray to a car
passes through a strip that the C++ would populate.

With --fill it checks the car parks and tents of VenueBackgroundFill.inl (FillSites: Near..Far m behind
the wall, up to 3.4 m tall) the same way.

Usage: py -I tools/check_trackside_crowd.py            # exit 1 when a ray meets the crowd
       py -I tools/check_trackside_crowd.py --fill     # the car parks and tents instead
       py -I tools/check_trackside_crowd.py --free     # also print the free spans of every candidate wall
Needs numpy.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
HEADER = ROOT / "ue/Source/RaceSpectator/VenueTracksideSites.h"
FILL = ROOT / "ue/Source/RaceSpectator/VenueBackgroundFill.inl"
FILL_TALLEST_M = 3.4
FRAMES = ROOT / "assets/tracks/aoyama_ring.frames.json"
CAMERAS = ROOT / "assets/tracks/aoyama_ring.cameras.json"

EYE_HEIGHTS_M = (2.9, 7.0, 12.0, 17.0, 21.0)
TARGET_UP_M = 0.62
BEFORE_M, AFTER_M = 400.0, 180.0
STRIP_NEAR_M, STRIP_FAR_M = 1.6, 6.5


def number(text, name):
    return float(re.search(name + r"\s*=\s*([\d.]+)", text).group(1))


def table(text, name, pattern):
    body = text.split(name + "[]")[1].split("};")[0]
    return re.findall(pattern, body)


def ue(p):
    return 100.0 * np.array([p[0], p[2], p[1]])


def cross(ax, ay, bx, by):
    return ax * by - ay * bx


def main() -> int:
    header = HEADER.read_text(encoding="utf-8")
    fill_mode = "--fill" in sys.argv
    if fill_mode:
        zones = [(w, float(a), float(b), float(n), float(f)) for w, a, b, n, f, _ in
                 table(FILL.read_text(encoding="utf-8"), "FillSites",
                       r'\{TEXT\("(\w+)"\),([\d.]+),([\d.]+),([\d.]+),([\d.]+),(\d)\}')]
    else:
        zones = [(w, float(a), float(b), STRIP_NEAR_M, STRIP_FAR_M) for w, a, b in
                 table(header, "CrowdZones", r'\{TEXT\("(\w+)"\),([\d.]+),([\d.]+)\}')]
    rigs = [(float(s), left == "true") for s, left in table(header, "Rigs", r"\{([\d.]+),(true|false)\}")]
    posts = [(float(s), left == "true") for s, left in table(header, "FlagPosts", r"\{([\d.]+),(true|false)\}")]
    spans = [(float(a), float(b), left == "true") for a, b, left, _ in
             table(header, "SightClear", r"\{([\d.]+),([\d.]+),(true|false),(true|false)\}")]
    rig_window = number(header, "CrowdRigWindow")
    post_window = number(header, "CrowdPostWindow")
    tallest = FILL_TALLEST_M if fill_mode else number(header, "CrowdTallestM")

    frames = json.loads(FRAMES.read_text(encoding="utf-8"))
    length = frames["length"]
    F = np.array(frames["frames"])
    S = F[:, 0]
    cams = json.loads(CAMERAS.read_text(encoding="utf-8"))["cameras"]
    walls = {w["id"]: w for w in frames["venue_barriers"]}

    def at(s):
        s %= length
        i = min(int(np.searchsorted(S, s, side="right")) - 1, len(S) - 1)
        a = F[i]
        b = F[i + 1] if i + 1 < len(S) else F[0]
        end = S[i + 1] if i + 1 < len(S) else length
        f = (s - a[0]) / (end - a[0]) if end > a[0] else 0.0
        pos = a[1:4] + (b[1:4] - a[1:4]) * f
        lat = a[4:7] + (b[4:7] - a[4:7]) * f
        lat /= np.linalg.norm(lat)
        nrm = a[7:10] + (b[7:10] - a[7:10]) * f
        nrm /= np.linalg.norm(nrm)
        return pos, lat, nrm, a[10], a[11]

    def toue(s, t, up):
        p, lat, nrm, _, _ = at(s)
        return ue(p + lat * t + nrm * up)

    def populated(s, left):
        if any(l == left and abs(r - s) < rig_window for r, l in rigs):
            return False
        if any(l == left and abs(p - s) < post_window for p, l in posts):
            return False
        return not any(l == left and a <= s <= b for a, b, l in spans)

    free_mode = "--free" in sys.argv
    if free_mode:
        zones = [(wid, w["stations"][0]["s"], w["stations"][-1]["s"], STRIP_NEAR_M, STRIP_FAR_M)
                 for wid, w in walls.items() if not wid.startswith("pit_")]
    segs = []  # (zone index, wall s, left, A, B, zlo, zhi)
    for zi, (wid, z0, z1, near, far) in enumerate(zones):
        w = walls[wid]
        left = w["side"] == "left"
        st = w["stations"]
        for i in range(1, len(st)):
            s = st[i]["s"]
            if not (z0 <= s <= z1) or (not free_mode and not fill_mode and not populated(s, left)):
                continue
            for d in (near, far):
                ia, ib = ue(st[i - 1]["inward"]) / 100.0, ue(st[i]["inward"]) / 100.0
                pa = ue(st[i - 1]["bottom"]) - 100.0 * d * ia
                pb = ue(st[i]["bottom"]) - 100.0 * d * ib
                segs.append((zi, s, left, pa, pb, min(pa[2], pb[2]) - 50.0, max(pa[2], pb[2]) + tallest * 100.0))
    if not segs:
        print("no crowd strips")
        return 1
    A = np.array([x[3] for x in segs])
    B = np.array([x[4] for x in segs])
    zlo = np.array([x[5] for x in segs])
    zhi = np.array([x[6] for x in segs])
    blocked = np.zeros(len(segs), bool)
    first = {}
    for ci, cam in enumerate(cams):
        for h in EYE_HEIGHTS_M:
            eye = toue(cam["s"], cam["t"], h)
            for ds in np.arange(-BEFORE_M, AFTER_M + 1.0, 10.0):
                cs = cam["s"] + ds
                _, _, _, wl, wr = at(cs)
                for t in np.arange(-wr, wl + 0.01, 2.0):
                    aim = toue(cs, t, TARGET_UP_M)
                    r = aim - eye
                    sv = B - A
                    d = A - eye
                    den = cross(r[0], r[1], sv[:, 0], sv[:, 1])
                    ok = np.abs(den) > 1e-6
                    den = np.where(ok, den, 1.0)
                    T = cross(d[:, 0], d[:, 1], sv[:, 0], sv[:, 1]) / den
                    U = cross(d[:, 0], d[:, 1], r[0], r[1]) / den
                    ok &= (T > 0.0) & (T < 0.999) & (U >= 0.0) & (U <= 1.0)
                    if not ok.any():
                        continue
                    ray_h = eye[2] + (aim[2] - eye[2]) * T
                    hit = ok & (ray_h < zhi) & (ray_h > zlo)
                    for k in np.nonzero(hit & ~blocked)[0]:
                        first[k] = (ci, h, cs % length, t)
                    blocked |= hit
    failures = 0
    for zi, (wid, z0, z1, _, _) in enumerate(zones):
        idx = [k for k, x in enumerate(segs) if x[0] == zi]
        xs = sorted({round(segs[k][1]) for k in idx if blocked[k]})
        if free_mode:
            hit_s = {round(segs[k][1]) for k in idx if blocked[k]}
            free = sorted({round(segs[k][1]) for k in idx} - hit_s)
            runs = []
            for x in free:
                if runs and x - runs[-1][1] <= 3:
                    runs[-1][1] = x
                else:
                    runs.append([x, x])
            print(f"{wid}: free {[(a, b) for a, b in runs if b - a >= 20]}")
            continue
        people = len({round(segs[k][1]) for k in idx})
        if xs:
            failures += 1
            k = next(k for k in idx if blocked[k])
            ci, h, cs, t = first[k]
            runs = []
            for x in xs:
                if runs and x - runs[-1][1] <= 3:
                    runs[-1][1] = x
                else:
                    runs.append([x, x])
            print(f"{wid} {z0:.0f}..{z1:.0f}: blocks rig {ci} at wall s {[tuple(r) for r in runs]} "
                  f"(first: eye {h} m, car s {cs:.0f} t {t:+.0f} m)")
        else:
            print(f"{wid} {z0:.0f}..{z1:.0f}: clear ({people} wall stations populated)")
    if not free_mode:
        print(f"{len(zones)} crowd zones, {len(cams)} rigs:", "OK" if failures == 0 else f"{failures} zones block a rig")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
