"""Audit GT3 wet seed 42, #10 and #12; no simulator or source changes.

Pass drive_stage_check CSV files in baseline-first order. Arbitrary paths
are fine; verify identical seed, vehicle, weather and menu settings yourself.
Only the first 142 s from green are needed for this local regression gate.
Analysis only, not evidence a full race is safe.
"""
import argparse
import csv
import math
from pathlib import Path
import sys

CARS = 24
HZ = 20
WINDOWS = ((0, 80), (80, 100), (100, 120), (120, 142))
SLOW = 16.67
MOTION = "s t v heading steer throttle brake".split()


def frames(path):
    # Times are absolute from green. Some traces start at 0.05 instead of 0.00.
    with path.open(newline="", encoding="utf-8-sig") as stream:
        rows = csv.DictReader(stream)
        previous = None
        frame = []
        for row in rows:
            if None in row or None in row.values():
                raise ValueError(f"{path}: malformed row {rows.line_num}")
            t = float(row["sec"])
            tick = int(row["tick"])
            if not math.isfinite(t) or int(row["car"]) != len(frame):
                raise ValueError(f"{path}: non-finite time or incorrect car sequence at {tick}")
            if not frame:
                if previous is None:
                    if t not in (0, 1 / HZ):
                        raise ValueError(f"{path}: trace does not start at green")
                elif tick != previous[0] + 3 or abs(t - previous[1] - 1 / HZ) > 1e-5:
                    raise ValueError(f"{path}: expected 20 Hz at {tick}")
                previous = (tick, t)
            if (tick, t) != previous:
                raise ValueError(f"{path}: split frame at {tick}")
            if not all(math.isfinite(float(row[k])) for k in MOTION + ["edge", "force_n"]):
                raise ValueError(f"{path}: invalid kinematics at {tick}")
            frame.append(row)
            if len(frame) == CARS:
                if t >= WINDOWS[-1][1]:
                    return
                yield t, frame
                frame = []
        raise ValueError(f"{path}: need a complete trace through {WINDOWS[-1][1]} s")


def window(case, start, stop):
    return dict(case=case, start_s=start, end_s=stop, frames=0, contact_car_samples=0,
                outside_car_samples=0, below_16_67_car_samples=0,
                min_centre_margin_m=math.inf, peak_force_n=0.0,
                pair_equal_force_samples=0, pair_first_force_s="",
                first_clear_5m_s="", release_yield_samples=0,
                avoidance_brake_samples=0)


def summarise(path, case, baseline):
    stats = [window(case, *bounds) for bounds in WINDOWS]
    i = 0
    first = None
    was_behind = False
    for t, frame in frames(path):
        if t >= WINDOWS[i][1]:
            i += 1
        result = stats[i]
        result["frames"] += 1
        for r in frame:
            force, edge, speed = (float(r[k]) for k in ("force_n", "edge", "v"))
            result["contact_car_samples"] += force > 0
            result["outside_car_samples"] += edge < 0
            result["below_16_67_car_samples"] += speed < SLOW
            result["min_centre_margin_m"] = min(result["min_centre_margin_m"], edge)
            result["peak_force_n"] = max(result["peak_force_n"], force)
            if first is None:
                key = (r["tick"], r["car"])
                motion = tuple(r[k] for k in MOTION)
                if key not in baseline:
                    if case != "reference":
                        raise ValueError(f"{path}: ticks do not match baseline")
                    baseline[key] = motion
                elif motion != baseline[key]:
                    first = (t, int(r["car"]) + 1)
        # A synchronous nonzero force of identical magnitude is a pair proxy,
        # not a collision ID. A single contact can appear in multiple samples.
        a, b = frame[9], frame[11]
        if float(a["force_n"]) > 0 and a["force_n"] == b["force_n"]:
            if not result["pair_equal_force_samples"]:
                result["pair_first_force_s"] = t
            result["pair_equal_force_samples"] += 1
        if a["decision"] == "release_yield":
            result["release_yield_samples"] += 1
        if b["target_restriction"] == "BrakingAvoidanceGap":
            result["avoidance_brake_samples"] += 1
        # Only the documented encounter, before the start/finish wrap. Require
        # a behind -> ahead crossing, not an unrelated car half a lap away.
        if t == 100:
            was_behind = -60 < float(b["s"]) - float(a["s"]) < 0
        if 100 <= t < 120 and was_behind and not result["first_clear_5m_s"]:
            if 5 < float(b["s"]) - float(a["s"]) < 60:
                result["first_clear_5m_s"] = t
    if case != "reference":
        print(f"{case}: first sampled motion change (s, car #): {first}", file=sys.stderr)
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("trials", type=Path, nargs="*")
    parser.add_argument("--fail-regression", action="store_true",
                        help="exit 1 for any window with more contact, outside or slow samples")
    args = parser.parse_args()
    baseline = {}
    reference = summarise(args.reference, "reference", baseline)
    writer = csv.DictWriter(sys.stdout, reference[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(reference)
    failed = False
    for path in args.trials:
        if path.stem == "reference":
            raise ValueError("the trial name 'reference' is reserved")
        trial = summarise(path, path.stem, baseline)
        writer.writerows(trial)
        for a, b in zip(reference, trial):
            for field in ("contact_car_samples", "outside_car_samples", "below_16_67_car_samples"):
                if b[field] > a[field]:
                    failed = True
                    print(f"{path.stem} {a['start_s']}-{a['end_s']} s: {field} "
                          f"{a[field]} -> {b[field]}", file=sys.stderr)
    return int(args.fail_regression and failed)


if __name__ == "__main__":
    sys.exit(main())
