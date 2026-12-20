"""Check the grass spectator banks (docs/spectator-banks.md) against the broadcast rigs and the venue.

ue/Source/RaceSpectator/VenueSpectatorBanks.h lists each bank (arc length, side, toe/crest/back distance
from the centre line, rise). This tool rebuilds the bank volume offline from assets/tracks/aoyama_ring.frames.json
and a port of the visual terrain (FVenueScene::Build, inside the 155 m clear zone where the backdrop is zero),
then fails when:

  * a fixed rig's line of sight to a car passes through the bank volume: berm + 2.4 m (a standing
    spectator with raised arms) and 4.2 m at the back where the tents and flags stand. Same ray model as
    tools/check_trackside_sight.py: eye 2.9 .. 21 m above the road at the rig, car centre 0.62 m above
    the road, from 400 m before the rig to 180 m past it in 10 m steps, across the road in 2 m steps;
  * a bank is closer than RIG_CLEAR_M to a rig on its own side, closer than ROAD_CLEAR_M to any other
    part of the road (the other legs of a hairpin), or overlaps a marshal hut pad or a flag post;
  * the terrain under a bank is not modelled (outside the clear zone) or the berm would rise more than
    MAX_ABOVE_ROAD_M above the road beside it.

Stated model, not a screen measurement: the people are placed inside the volume by VenueFacilities.cpp.

Usage: py -I tools/check_spectator_banks.py [--verbose]
Needs numpy.
"""
import json
import math
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
HEADER = ROOT / "ue/Source/RaceSpectator/VenueSpectatorBanks.h"
SITES = ROOT / "ue/Source/RaceSpectator/VenueTracksideSites.h"
FRAMES = ROOT / "assets/tracks/aoyama_ring.frames.json"
CAMERAS = ROOT / "assets/tracks/aoyama_ring.cameras.json"

EYE_HEIGHTS_M = (2.9, 7.0, 12.0, 17.0, 21.0)
TARGET_UP_M = 0.62
BEFORE_M, AFTER_M = 400.0, 180.0
PERSON_TOP_M = 2.4
TENT_TOP_M = 4.2         # tent peaks 2.7 m, flag tops 4.1 m
TENT_DEPTH_M = 4.0      # tents stand within this distance of the back of a bank
NEAR_M = 1.0            # a ray passing within this horizontal distance of a volume sample meets it
RIG_CLEAR_M = 9.0       # minimum distance from a bank to a rig on its own side
ROAD_CLEAR_M = 25.0     # minimum distance from a bank to any part of the road beyond its own station
MAX_ABOVE_ROAD_M = 4.5
END_RAMP_M = 9.0
HUTS = ((1105.0, -35.0), (2565.0, -38.0), (3337.0, -34.0))  # BuildMarshalPosts: pad +-8 m along, 0..-6 m across


def ue(p):
    return 100.0 * np.array([p[0], p[2], p[1]])


def smooth(v):
    v = min(max(v, 0.0), 1.0)
    return v * v * (3.0 - 2.0 * v)


def parse_banks():
    text = HEADER.read_text(encoding="utf-8")
    body = text.split("Banks[]")[1].split("};")[0]
    banks = []
    for m in re.finditer(r'\{TEXT\("(\w+)"\),\s*([\d.]+),\s*([\d.]+),\s*(true|false),\s*([\d.]+),\s*([\d.]+),\s*([\d.]+),\s*([\d.]+),\s*(\d+),\s*(\d+)\}', body):
        name, a, b, left, toe, crest, back, rise, people, fill = m.groups()
        banks.append(dict(name=name, From=float(a), To=float(b), left=left == "true", toe=float(toe),
                          crest=float(crest), back=float(back), rise=float(rise), people=int(people), fill=int(fill)))
    ramp = re.search(r"EndRamp\s*=\s*([\d.]+)", text)
    if not ramp or float(ramp.group(1)) != END_RAMP_M:
        raise SystemExit("EndRamp in the header differs from END_RAMP_M")
    return banks


def rise(bank, s, d):
    if s <= bank["From"] or s >= bank["To"] or d <= bank["toe"] or d >= bank["back"]:
        return 0.0
    across = smooth((d - bank["toe"]) / (bank["crest"] - bank["toe"])) if d <= bank["crest"] \
        else smooth((bank["back"] - d) / (bank["back"] - bank["crest"]))
    return bank["rise"] * across * smooth(min(s - bank["From"], bank["To"] - s) / END_RAMP_M)


class Terrain:
    """Port of FVenueScene::Build/Height inside the clear zone (D < 155 m, where the backdrop is zero)."""
    STEP = 1400.0

    def __init__(self, F):
        self.ref = np.array([ue(F[i, 1:4]) for i in range(0, len(F), 8)])
        lo, hi = self.ref.min(0), self.ref.max(0)
        self.ox, self.oy = lo[0] - 66000.0, lo[1] - 66000.0
        self.cache = {}

    def node(self, i, j):
        key = (i, j)
        if key not in self.cache:
            x, y = self.ox + i * self.STEP, self.oy + j * self.STEP
            ds = (self.ref[:, 0] - x) ** 2 + (self.ref[:, 1] - y) ** 2
            m = int(np.argmin(ds))
            d = math.sqrt(ds[m])
            road = self.ref[m, 2]
            near = ds < 64000000.0
            env = np.min(self.ref[near, 2] - 86.0 + 0.30 * np.maximum(0.0, np.sqrt(ds[near]) - 3300.0)) if near.any() else 1e300
            u = min(max((d - 3300.0) / 15500.0, 0.0), 1.0)
            blend = u * u * (3.0 - 2.0 * u)
            rolling = 100.0 * (14.0 + 10.0 * math.sin(x / 39500.0 + y / 62000.0) + 8.0 * math.sin(y / 19400.0 - x / 34700.0)
                               + 2.6 * math.sin(x / 8900.0 + y / 11700.0))
            h = min(env, (road - 86.0) + (rolling - (road - 86.0)) * blend)
            self.cache[key] = float(np.float32(h)) if d < 15500.0 else float("nan")
        return self.cache[key]

    def height(self, x, y):
        u, v = (x - self.ox) / self.STEP, (y - self.oy) / self.STEP
        i, j = math.floor(u), math.floor(v)
        a, b = u - i, v - j
        sw, se, nw, ne = self.node(i, j), self.node(i + 1, j), self.node(i, j + 1), self.node(i + 1, j + 1)
        return sw + (se - sw) * a + (ne - se) * b if b <= a else sw + (ne - nw) * a + (nw - sw) * b


def main() -> int:
    verbose = "--verbose" in sys.argv
    frames = json.loads(FRAMES.read_text(encoding="utf-8"))
    length = frames["length"]
    F = np.array(frames["frames"])
    S = F[:, 0]
    cams = json.loads(CAMERAS.read_text(encoding="utf-8"))["cameras"]
    posts = [(float(s), left == "true") for s, left in
             re.findall(r"\{([\d.]+),(true|false)\}", SITES.read_text(encoding="utf-8").split("FlagPosts[]")[1].split("};")[0])]
    banks = parse_banks()
    terrain = Terrain(F)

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

    def toue(s, t, up=0.0):
        p, lat, nrm, _, _ = at(s)
        return ue(p + lat * t + nrm * up)

    centre = np.array([ue(F[i, 1:4]) for i in range(0, len(F), 2)])
    centre_s = F[::2, 0]
    ok = True

    # Volume samples: x, y, top (cm).
    samples = []
    for bank in banks:
        sign = 1.0 if bank["left"] else -1.0
        worst_above, nan = -1e9, 0
        for s in np.arange(bank["From"], bank["To"] + 0.01, 0.5):  # 0.5 m of road is up to 1.6 m of bank at the hairpin
            road_z = toue(s, 0.0)[2]
            for d in np.arange(bank["toe"], bank["back"] + 0.01, 1.0):
                p = toue(s, sign * d)
                g = terrain.height(p[0], p[1])
                if not math.isfinite(g):
                    nan += 1
                    continue
                top = g + 100.0 * rise(bank, s, d)
                worst_above = max(worst_above, (top - road_z) / 100.0)
                extra = TENT_TOP_M if d >= bank["back"] - TENT_DEPTH_M else PERSON_TOP_M
                samples.append((p[0], p[1], top + 100.0 * extra, bank["name"], s, d))
                # The bank must stay clear of every other part of the road.
                dist = np.sqrt(((centre[:, 0] - p[0]) ** 2 + (centre[:, 1] - p[1]) ** 2)) / 100.0
                far = np.abs(((centre_s - s + length / 2) % length) - length / 2) > 60.0
                if far.any() and dist[far].min() < ROAD_CLEAR_M + 8.0:
                    ok = False
                    print(f"FAIL {bank['name']} s={s:.0f} d={d:.0f} is {dist[far].min() - 8.0:.1f} m from another part of the road")
        if nan:
            ok = False
            print(f"FAIL {bank['name']}: {nan} samples outside the modelled terrain")
        if worst_above > MAX_ABOVE_ROAD_M:
            ok = False
            print(f"FAIL {bank['name']}: top of the berm {worst_above:.2f} m above the road")
        print(f"{bank['name']}: s {bank['From']:.0f}..{bank['To']:.0f} {'left' if bank['left'] else 'right'}, "
              f"{bank['toe']:.0f}..{bank['back']:.0f} m out, berm top at most {worst_above:.2f} m above the road, {bank['people']} animated + {bank['fill']} still people")
        for cam in cams:
            if (cam["side"] == "left") == bank["left"]:
                rig = toue(float(cam["s"]), float(cam["t"]))
                own = [(x, y) for x, y, _, name, *_ in samples if name == bank["name"]]
                gap = min(math.hypot(x - rig[0], y - rig[1]) for x, y in own) / 100.0
                if gap < RIG_CLEAR_M:
                    ok = False
                    print(f"FAIL {bank['name']} is {gap:.1f} m from rig {cam['id']} on its side")
                elif verbose and gap < 40.0:
                    print(f"  {bank['name']} is {gap:.1f} m from rig {cam['id']}")
        for s_post, left in posts:
            if left == bank["left"] and bank["From"] - 3 <= s_post <= bank["To"] + 3:
                # Flag posts stand 3.6 m behind the wall (about 20..26 m out): they must stay in front of the toe.
                if bank["toe"] < 32.0:
                    ok = False
                    print(f"FAIL {bank['name']} toe is within reach of the flag post at {s_post:.0f}")
        for s_hut, t_hut in HUTS:
            if (t_hut > 0) == bank["left"] and bank["From"] - 8 <= s_hut <= bank["To"] + 8 and bank["toe"] < abs(t_hut) + 6.0 + 1.5:
                ok = False
                print(f"FAIL {bank['name']} toe overlaps the marshal hut pad at {s_hut:.0f}")

    if not samples:
        print("no banks")
        return 1
    V = np.array([(x, y, z) for x, y, z, *_ in samples])

    crossings = 0
    for cam in cams:
        rs, rt = float(cam["s"]), float(cam["t"])
        road = toue(rs, 0.0)
        base = toue(rs, rt)
        for eye_m in EYE_HEIGHTS_M:
            eye = base.copy()
            eye[2] = road[2] + 100.0 * eye_m
            for ds in np.arange(-BEFORE_M, AFTER_M + 0.1, 10.0):
                s = rs + ds
                _, _, _, wl, wr = at(s)
                for t in np.arange(-wr, wl + 0.01, 2.0):
                    car = toue(s, t, TARGET_UP_M)
                    d2 = car[:2] - eye[:2]
                    n2 = float(d2 @ d2)
                    if n2 < 1.0:
                        continue
                    rel = V[:, :2] - eye[:2]
                    u = rel @ d2 / n2
                    inside = (u > 0.0) & (u < 1.0)
                    if not inside.any():
                        continue
                    off = np.abs(rel[:, 0] * d2[1] - rel[:, 1] * d2[0]) / math.sqrt(n2)
                    ray_z = eye[2] + (car[2] - eye[2]) * u
                    hit = inside & (off < 100.0 * NEAR_M) & (ray_z < V[:, 2])
                    if hit.any():
                        crossings += 1
                        k = int(np.argmax(hit))
                        ok = False
                        if verbose or crossings <= 12:
                            _, _, _, name, bs, bd = samples[k]
                            print(f"FAIL rig {cam['id']} eye {eye_m:.1f} m -> car s={s % length:.0f} t={t:+.0f} meets {name} "
                                  f"at s={bs:.0f} d={bd:.0f} (ray {ray_z[k] / 100:.2f} m, volume top {V[k, 2] / 100:.2f} m)")
    print(f"{len(banks)} banks, {len(V)} volume samples, {crossings} blocked rig rays:", "OK" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
