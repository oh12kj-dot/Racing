"""Do the fences and banners added by the trackside-furniture pass stand in a fixed rig's line of sight?

docs/trackside-furniture.md section 2 keeps added fence clear of a broadcast rig on the rig's OWN side
(+-70 m, banners +-100 m). A rig can also look across the track or across the hairpin island at cars whose
line passes through added fence on the OPPOSITE bank (review finding F1: rig 14 over the hairpin island),
or along its own bank at a car beyond the 70 m window. This tool reproduces that geometry offline (the same
wall-top model as docs/evidence/camera-sightline/sight_offline.py, reading
assets/tracks/aoyama_ring.frames.json) and fails when a rig->car ray meets added furniture that the
SightClear table in VenueTracksideSites.h does not clear.

Model (stated, not measured on a screen):
  * rig eye at the rig's lateral position: 2.9 m (LowFixed) or 7 m (LongLens), plus the director's mast lift up
    to the 14 m cap (RigLiftCapCm 1400), so 2.9 .. 21 m;
  * target = a car centre (0.62 m) on the road, s from 400 m before the rig to 180 m past it (the rig's
    selection window, the 120 m RigLost distance and the 60 m prediction overshoot), 10 m steps, across the
    road width in 2 m steps;
  * BANNER (opaque): blocked when the ray crosses a banner's footprint at a height within the banner (wall
    top + 2.3..3.15 m, +-0.2 m), at any distance. Banners hang on the added zones AND on the pre-existing
    catch-fence zones (CatchZones[], review R1: rig 9 vs the banner at infield_perimeter 2012 m);
  * FENCE (cables and pickets) on the bank OPPOSITE the rig: blocked when the ray crosses a fence bay below
    the fence top (wall top + 3.4 m) within FENCE_NEAR_M of the rig, where posts fill the foreground.
    Fence on the rig's own bank beyond the 70 m window, any fence beyond FENCE_NEAR_M, and the fence of the
    pre-existing zones are a thin background mesh like the existing catch fences and are not audited
    (docs/trackside-furniture.md section 4).
  * clearance: a crossing is cleared when a SightClear span covers it with MARGIN_M to spare (the frame of
    a 200 mm lens is wider than the ray to the car). A span with bBannerOnly clears banners only.

Usage: py -I tools/check_trackside_sight.py            # check; exit 1 when a ray meets uncleared furniture
       py -I tools/check_trackside_sight.py --derive    # also print the spans that would be needed
       py -I tools/check_trackside_sight.py --no-spans  # ignore the SightClear table (the state before F1)
       py -I tools/check_trackside_sight.py --examples  # list each crossing with the eye height and car position that cause it
Needs numpy.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
HEADER = ROOT / "ue/Source/RaceSpectator/VenueTracksideSites.h"
DRESS = ROOT / "ue/Source/RaceSpectator/VenueBarrierDress.inl"
FRAMES = ROOT / "assets/tracks/aoyama_ring.frames.json"
CAMERAS = ROOT / "assets/tracks/aoyama_ring.cameras.json"

EYE_HEIGHTS_M = (2.9, 7.0, 12.0, 17.0, 21.0)
TARGET_UP_M = 0.62
BEFORE_M, AFTER_M = 400.0, 180.0
FENCE_TOP_M = 3.4
GAP_M = 3.5           # bay length in DressCatchFences
RIG_WINDOW_M = 70.0   # same-side fence window around a rig
BANNER_WINDOW_M = 100.0
BANNER_LO_M, BANNER_HI_M, BANNER_PAD_M = 2.3, 3.15, 0.2
FENCE_NEAR_M = 120.0
MARGIN_M = 12.0


def ue(p):
    return 100.0 * np.array([p[0], p[2], p[1]])


def parse_zones(text, name):
    """Zones of one FCatchZone table. `CatchZones[]` does not match inside `CatchZonesAdded[]`."""
    body = text.split(name + "[]")[1].split("};")[0]
    return [(w, float(a), float(b)) for w, a, b in re.findall(r'\{TEXT\("(\w+)"\),([\d.]+),([\d.]+)\}', body)]


def parse_clear_spans(text):
    if "SightClear[]" not in text:
        return []
    body = text.split("SightClear[]")[1].split("};")[0]
    return [(float(a), float(b), left == "true", only == "true")
            for a, b, left, only in re.findall(r"\{([\d.]+),([\d.]+),(true|false),(true|false)\}", body)]


def cross(ax, ay, bx, by):
    return ax * by - ay * bx


def main() -> int:
    derive = "--derive" in sys.argv
    frames = json.loads(FRAMES.read_text(encoding="utf-8"))
    length = frames["length"]
    F = np.array(frames["frames"])  # s x y z latx laty latz nrmx nrmy nrmz wl wr curv
    S = F[:, 0]
    cams = json.loads(CAMERAS.read_text(encoding="utf-8"))["cameras"]
    dress = DRESS.read_text(encoding="utf-8")
    # Added zones carry fence AND banners; the pre-existing zones keep their fence (not audited, like any
    # existing catch fence) but DressCatchFences also hangs banners on them (review R1).
    zones = [(w, a, b, True) for w, a, b in parse_zones(dress, "CatchZonesAdded")] \
        + [(w, a, b, False) for w, a, b in parse_zones(dress, "CatchZones")]
    spans = [] if "--no-spans" in sys.argv else parse_clear_spans(HEADER.read_text(encoding="utf-8"))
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

    def cleared(s, left, banner):
        return any(a + MARGIN_M <= s <= b - MARGIN_M and l == left and (banner or not only)
                   for a, b, l, only in spans)

    def dropped(s, left, banner):
        """DressCatchFences drops a bay (or, for a banner-only span, its banner) whose middle lies in a span."""
        return any(a <= s <= b and l == left and (banner or not only) for a, b, l, only in spans)

    # Furniture records: (kind, wall s, left, A, B), A/B = 2D+height of the wall top at the two ends.
    items = []
    for wid, z0, z1, added in zones:
        w = walls[wid]
        left = w["side"] == "left"
        side = "left" if left else "right"
        st = w["stations"]
        ss = np.array([x["s"] for x in st])
        tops = np.array([ue(x["top"]) for x in st])
        lo, hi = max(z0, ss[0] + 1.0), min(z1, ss[-1] - 1.0)
        s = lo
        while s < hi:
            mid = s + GAP_M * 0.5
            near = [c["s"] for c in cams if c["side"] == side and abs(c["s"] - mid) < RIG_WINDOW_M]
            if not (added and near):  # only an added bay is left open near a rig; an existing bay always stands
                bay = int((s - lo) // GAP_M)
                banner = (bay % 4 == 1 and s + GAP_M < hi - 6.0 and s > lo + 6.0
                          and not any(c["side"] == side and abs(c["s"] - mid) < BANNER_WINDOW_M for c in cams))
                i0 = int(np.searchsorted(ss, s))
                i1 = int(np.searchsorted(ss, min(s + GAP_M, hi)))
                for i in range(max(i0, 1), min(i1 + 1, len(ss))):
                    if added:
                        items.append(("fence", float(ss[i]), left, mid, tops[i - 1], tops[i]))
                    if banner and s + 0.25 <= ss[i] <= s + GAP_M - 0.25:
                        items.append(("banner", float(ss[i]), left, mid, tops[i - 1], tops[i]))
            s += GAP_M

    kind = np.array([it[0] == "banner" for it in items])
    ws = np.array([it[1] for it in items])
    wleft = np.array([it[2] for it in items])
    wmid = np.array([it[3] for it in items])
    A = np.array([it[4] for it in items])
    B = np.array([it[5] for it in items])
    live = np.array([not dropped(m, l, bool(k)) for m, l, k in zip(wmid, wleft, kind)])

    found = {}  # (rig, left, kind) -> list of crossing wall s
    why = {}    # (rig, left, kind, crossing wall s) -> first (eye height m, car s, car lateral t m, distance rig->crossing m)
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
                    top = A[:, 2] + sv[:, 2] * U
                    ray_h = eye[2] + (aim[2] - eye[2]) * T
                    dist_m = T * np.hypot(r[0], r[1]) / 100.0
                    opposite = wleft != (cam["side"] == "left")
                    fence_hit = ok & ~kind & opposite & (ray_h < top + FENCE_TOP_M * 100.0) & (dist_m < FENCE_NEAR_M)
                    banner_hit = ok & kind & (ray_h > top + (BANNER_LO_M - BANNER_PAD_M) * 100.0) \
                        & (ray_h < top + (BANNER_HI_M + BANNER_PAD_M) * 100.0)
                    for name, hit in (("fence", fence_hit), ("banner", banner_hit)):
                        for k in np.nonzero(hit & live)[0]:
                            found.setdefault((ci, bool(wleft[k]), name), []).append(float(ws[k]))
                            why.setdefault((ci, bool(wleft[k]), name, round(float(ws[k]))), (h, cs, t, float(dist_m[k])))

    failures = 0
    needed = {}  # (left, banner_only) -> crossing s
    for (ci, left, name), crossings in sorted(found.items()):
        xs = sorted(set(round(x) for x in crossings))
        uncleared = [x for x in xs if not cleared(x, left, name == "banner")]
        needed.setdefault((left, name == "banner"), []).extend(xs)
        print(f"rig {ci:2d} (s={cams[ci]['s']:.0f} {cams[ci]['side']}) {name:6s} on the {'left ' if left else 'right'} bank "
              f"at wall s {min(xs):.0f}..{max(xs):.0f} m: {len(uncleared)} of {len(xs)} crossing points not cleared")
        if uncleared:
            failures += 1
        if "--examples" in sys.argv:
            for x in xs:
                h, cs, tt, dm = why[(ci, left, name, x)]
                print(f"    wall s {x:.0f}: eye {h:.1f} m, car s {cs % length:.0f} t {tt:+.0f} m, crossing {dm:.0f} m from the rig"
                      + ("" if x in uncleared else " (cleared)"))
    if derive:
        for (left, banner_only), xs in sorted(needed.items()):
            xs = sorted(set(xs))
            runs, a, prev = [], xs[0], xs[0]
            for x in xs[1:]:
                if x - prev > 2 * MARGIN_M:
                    runs.append((a, prev))
                    a = x
                prev = x
            runs.append((a, prev))
            print("left " if left else "right", "banner-only" if banner_only else "fence+banner", "spans:",
                  [(r[0] - MARGIN_M, r[1] + MARGIN_M) for r in runs])
    print(f"{len(cams)} rigs, {len(items)} fence/banner records, {len(spans)} SightClear spans:",
          "OK" if failures == 0 else f"{failures} rig/bank/kind groups meet uncleared furniture")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
