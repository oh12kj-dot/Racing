"""Where do the broadcast cameras spend their time, and what stands beside the road there?

Usage: py -I exposure.py sight1.csv [sight2.csv ...]   (CSVs from -SimAppSightReport, tools/camera_sight_report.py)

Exposure = seconds a car in each 100 m bin of arc length s is on air (trackside, chase or heli shots; onboard
is not recorded). 'Before' and 'after' list the s ranges that carry a catch fence, tyre wall, guard rail or a
flag post on the right (outer) and left (infield) barrier. The tables mirror VenueBarrierDress.inl,
VenueFastRail.inl and VenueTracksideSites.h; the rig windows (70 m on the rig's own side) and the SightClear
spans that drop fence (F1 fix, CLEAR_L) apply to added fence only. Banner-only spans do not change the fence tables.
"""
import csv
import sys
from collections import Counter

L = 4139.087
BIN = 100
RIGS = [(60, 0), (290, 1), (520, 1), (750, 1), (980, 0), (1210, 1), (1440, 0), (1670, 1), (1900, 1), (2130, 1),
        (2360, 0), (2590, 1), (2820, 0), (3050, 1), (3280, 0), (3510, 1), (3740, 1)]  # (s, left)
# (from, to) per side. Old = before this change.
OLD_R = [(3640, L), (0, 520), (980, 1270), (1430, 1600), (1825, 1995), (2320, 2500), (2820, 2920), (1475, 1560),
         (2340, 2400), (2850, 2900), (3300, 3355)]
OLD_L = [(3580, L), (0, 420), (1980, 2090), (3510, 3580), (3525, 3565)]
NEW_R_ADD = [(1270, 1430), (1600, 1825), (3180, 3300), (3355, 3440), (560, 980), (3235, 3300), (3355, 3395)]
NEW_L_ADD = [(1430, 1980), (3180, 3510)]
# Added fence dropped because a rig looks through it (VenueTracksideSites.h SightClear, bBannerOnly == false), per side.
CLEAR_R = []
CLEAR_L = [(1477, 1578), (3244, 3450)]
POSTS = [(640, 0), (900, 1), (1330, 0), (1360, 1), (1560, 0), (1560, 1), (1780, 1), (1760, 0), (1960, 0), (2010, 1),
         (2290, 1), (2640, 0), (3190, 0), (3200, 1), (3430, 0), (3430, 1)]


def covered(s, spans, left, windowed):
    clear = CLEAR_L if left else CLEAR_R
    for a, b in spans:
        if a <= s < b and not (windowed and (any(rl == left and abs(rs - s) < 70 for rs, rl in RIGS)
                                             or any(ca <= s < cb for ca, cb in clear))):
            return True
    return False


def side(s, old, add, left):
    return covered(s, old, left, False) or covered(s, add, left, True)


def post_near(s, left):
    return any(pl == left and abs(ps - s) < 60 for ps, pl in POSTS)


def main():
    tot = Counter()
    total = 0.0
    for path in sys.argv[1:]:
        for r in csv.DictReader(open(path)):
            if r["kind"] not in ("trackside", "chase", "heli"):
                continue
            s = float(r["car_s"])
            if s < 0:
                continue
            dt = float(r["dt"])
            tot[int(s // BIN) % (int(L // BIN) + 1)] += dt
            total += dt
    rows = []
    for b in range(int(L // BIN) + 1):
        e = tot.get(b, 0.0) / total * 100
        # sample the bin at 10 m steps; a bin is 'dressed' on a side when most samples are
        def share(old, add, left, use_new):
            n = 0
            for k in range(10):
                s = b * BIN + k * 10 + 5
                ok = covered(s, old, left, False) or (use_new and (covered(s, add, left, True) or post_near(s, left)))
                n += ok
            return n / 10
        rows.append((b * BIN, e, share(OLD_R, NEW_R_ADD, 0, False), share(OLD_L, NEW_L_ADD, 1, False),
                     share(OLD_R, NEW_R_ADD, 0, True), share(OLD_L, NEW_L_ADD, 1, True)))
    print("bin(s)  exposure%   before R   L      after R   L")
    for s, e, br, bl, ar, al in rows:
        print(f"{s:5d}   {e:6.2f}       {br:4.1f}  {bl:4.1f}      {ar:4.1f}  {al:4.1f}")
    for label, ri, li in (("before", 2, 3), ("after", 4, 5)):
        # exposure-weighted mean share of the two barriers that carry furniture; and time with neither dressed
        mean = sum(r[1] * (r[ri] + r[li]) / 2 for r in rows) / sum(r[1] for r in rows)
        bare = sum(r[1] for r in rows if r[ri] < 0.3 and r[li] < 0.3)
        print(f"{label}: exposure-weighted dressed share of the two barriers {mean * 100:.1f}%; "
              f"exposure in bins with both barriers mostly bare {bare:.1f}%")
    print(f"total on-air seconds counted: {total:.0f}")


if __name__ == "__main__":
    main()
