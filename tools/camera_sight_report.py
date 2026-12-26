"""Summarises -SimAppSightReport CSVs (docs/camera-sightline.md).

Usage: py -I tools/camera_sight_report.py base.csv [fixed.csv ...] [--moments N] [--until SECONDS]

Each row is one rendered frame of the camera on air. need_car / need_car2 are the extra eye height [cm] the
wall/hill model says is still missing to see the car (0 = in view); a frame is "hidden" when either is > 0.
"""
import argparse
import csv
from collections import defaultdict

# EBroadcastRig order: Traditional, LowFixed, LongLens, PitObservation, Grid, PitService
RIG = {"0": "traditional", "1": "low_fixed", "2": "long_lens", "3": "pit_obs", "4": "grid", "5": "pit_service"}


def load(path):
    rows = []
    with open(path, newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            rows.append(
                dict(
                    t=float(r["race_s"]),
                    dt=float(r["dt"]),
                    start=float(r["shot_start"]),
                    kind=r["kind"],
                    rig_kind=RIG.get(r["rig_kind"], r["rig_kind"]),
                    rig=int(r["rig"]),
                    car=int(r["car"]),
                    car2=int(r["car2"]),
                    need=max(float(r["need_car"]), float(r["need_car2"])),
                    lift=float(r["lift_cm"]),
                )
            )
    return rows


def summarise(rows, label, hidden_cm=1.0):
    by = defaultdict(lambda: [0.0, 0.0, 0.0, 0])  # seconds, hidden s, hidden>100cm s, frames
    shots = defaultdict(lambda: [0.0, 0.0, 0.0, "", 0])  # key -> total, hidden, longest span, kind, pair
    span = defaultdict(float)
    for r in rows:
        key = (r["kind"], r["rig_kind"] if r["kind"] == "trackside" else "-")
        b = by[key]
        b[0] += r["dt"]
        b[3] += 1
        hid = r["need"] > hidden_cm
        if hid:
            b[1] += r["dt"]
        if r["need"] > 100.0:
            b[2] += r["dt"]
        sk = (round(r["start"], 3), r["car"], r["car2"])
        s = shots[sk]
        s[0] += r["dt"]
        s[3] = r["kind"]
        s[4] = 1 if r["car2"] >= 0 else 0
        if hid:
            s[1] += r["dt"]
            span[sk] += r["dt"]
            s[2] = max(s[2], span[sk])
        else:
            span[sk] = 0.0
    print(f"== {label}: {len(rows)} frames, {sum(v[0] for v in by.values()):.1f} race s, {len(shots)} shots")
    print(f"{'kind':10} {'rig':12} {'sec':>8} {'hidden s':>9} {'hidden %':>9} {'>100cm s':>9}")
    for k in sorted(by):
        s, h, h100, _ = by[k]
        print(f"{k[0]:10} {k[1]:12} {s:8.1f} {h:9.1f} {100*h/s if s else 0:9.2f} {h100:9.1f}")
    tr = [v for k, v in shots.items() if v[3] == "trackside"]
    pair = [v for v in tr if v[4]]
    print(
        f"trackside shots: {len(tr)} (pair {len(pair)}); with hidden time {sum(1 for v in tr if v[1] > 0)}; "
        f"with >=1 s hidden span {sum(1 for v in tr if v[2] >= 1.0)}; "
        f"pair shots with hidden time {sum(1 for v in pair if v[1] > 0)}; "
        f"longest hidden span {max([v[2] for v in tr] + [0]):.2f} s"
    )
    return by, shots


def mast(rows, limit_cm=100.0, window_s=0.5):
    """A fixed rig's eye must not move part-way through a shot. Per fixed-rig trackside shot: the rise of the eye above
    where it stood at the cut (lift_cm), and the largest rise within any window_s. Returns the shots over limit_cm."""
    shots = {}
    for r in rows:
        if r["kind"] == "trackside" and r["rig_kind"] in ("low_fixed", "long_lens"):
            shots.setdefault((r["start"], r["rig_kind"], r["rig"], r["car"], r["car2"]), []).append(r)
    out = []
    for k, v in shots.items():
        first = v[0]["lift"]
        total = max(x["lift"] for x in v) - first
        win, j = 0.0, 0
        for i in range(len(v)):
            while v[i]["t"] - v[j]["t"] > window_s:
                j += 1
            win = max(win, v[i]["lift"] - min(x["lift"] for x in v[j : i + 1]))
        if total > limit_cm or win > limit_cm:
            out.append((k, first, total, win, next(x["t"] for x in v if x["lift"] > first + limit_cm) - k[0] if total > limit_cm else 0.0))
    return len(shots), out


def moments(rows, n):
    """Longest hidden runs of trackside frames: (start race_s, length s, rig_kind, rig, car, car2, peak need cm)."""
    runs, cur = [], None
    for r in rows:
        hid = r["kind"] == "trackside" and r["need"] > 1.0
        if hid and cur and cur["car"] == r["car"] and cur["car2"] == r["car2"] and r["t"] - cur["end"] < 0.5:
            cur["end"] = r["t"]
            cur["len"] += r["dt"]
            cur["peak"] = max(cur["peak"], r["need"])
        elif hid:
            cur = dict(t0=r["t"], end=r["t"], len=r["dt"], rig_kind=r["rig_kind"], rig=r["rig"], car=r["car"],
                       car2=r["car2"], peak=r["need"])
            runs.append(cur)
        else:
            cur = None
    runs.sort(key=lambda x: -x["len"])
    return runs[:n]


if __name__ == "__main__":
    # argparse instead of filtering sys.argv by value: the old filter also
    # dropped a CSV whose name equalled the --moments/--until value.
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("csv", nargs="*", help="-SimAppSightReport CSV files")
    cli.add_argument("--moments", type=int, default=12, help="longest hidden runs and rises to list (default 12)")
    cli.add_argument("--until", type=float, default=None, help="only rows up to this race time [s]")
    opts = cli.parse_args()
    n = opts.moments
    until = opts.until
    for p in opts.csv:
        rows = load(p)
        if until is not None:  # compare runs over the same window (a run may overshoot waitplay)
            rows = [r for r in rows if r["t"] <= until]
        summarise(rows, p)
        print("longest hidden runs (race_s, len s, rig kind, rig, car, car2, peak need cm):")
        for m in moments(rows, n):
            print(f"  {m['t0']:8.2f} {m['len']:5.2f} {m['rig_kind']:11} {m['rig']:3} {m['car']:3} {m['car2']:3} {m['peak']:7.0f}")
        total, rises = mast(rows)
        print(f"fixed-rig shots {total}; eye rises more than 100 cm part-way through the shot: {len(rises)}"
              f" (largest {max([x[2] for x in rises] + [0]):.0f} cm, largest in 0.5 s {max([x[3] for x in rises] + [0]):.0f} cm)")
        for k, first, tot, win, after in sorted(rises, key=lambda x: -x[2])[:n]:
            print(f"  shot {k[0]:8.2f} {k[1]:10} rig {k[2]:2} cars {k[3]:2} {k[4]:3}: {first:.0f} -> +{tot:.0f} cm, {win:.0f} cm in 0.5 s, from {after:.1f} s into the shot")
        print()
