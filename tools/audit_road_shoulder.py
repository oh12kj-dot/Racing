"""Check 45 s desktop start traces from sim-session's drive_review, stride 3.

Compares actual lateral use and sustained on-track gains, not grid order or
the app's classified passes. See docs/road-grid-shoulder.md for definitions.
"""
import argparse
import csv
from collections import defaultdict
from itertools import combinations, groupby
import math
from pathlib import Path
from typing import NamedTuple


class Sample(NamedTuple):
    s: float
    t: float
    speed: float
    clean: bool


def read(path):
    log = path.with_suffix(".log").read_text(encoding="utf-8-sig").splitlines()
    summary = [dict(kv.split("=", 1) for kv in line.split()) for line in log if line.startswith("m=")]
    if not summary or not any(r.startswith("order ") for r in log) or float(summary[-1]["t"]) != 45:
        raise ValueError(f"{path}: expected a completed 45-second trace")
    impacts = defaultdict(list)
    for line in log:
        if line.startswith("impact "):
            _, when, car, *_ = line.split()
            impacts[int(car)].append(float(when))
    cars = [[] for _ in range(24)]
    with path.open(encoding="utf-8-sig", newline="") as stream:
        grouped = groupby(csv.DictReader(stream), lambda r: int(r["tick"]))
        for i, (tick, rows) in enumerate(grouped, 1):
            seen = set()
            for row in rows:
                car = int(row["car"])
                if tick != 3 * i or not 1 <= car <= len(cars) or car in seen:
                    raise ValueError(f"{path}: bad tick or car at {tick}/{car}")
                seen.add(car)
                s, t, speed, yaw, paint, force = (float(row[k]) for k in ("s", "t", "v", "heading", "paint", "hit"))
                if not all(math.isfinite(x) for x in (s, t, speed, yaw, paint, force)):
                    raise ValueError(f"{path}: non-finite telemetry at {tick}/{car}")
                # Before crossing the grid line, cars wrap near the end of the circuit.
                if s > 3000:
                    s -= 4139.087
                clean = (speed > 40 and not int(row["pit"]) and abs(yaw) < 0.39 and paint >= 0 and force == 0
                         and not any(abs(tick / 60 - at) <= .105 for at in impacts[car]))
                cars[car - 1].append(Sample(s, t, speed, clean))
            if len(seen) != 24:
                raise ValueError(f"{path}: missing car at {tick}")
    if any(len(trace) != 900 for trace in cars):
        raise ValueError(f"{path}: expected 900 samples per car")
    return summary[-1], cars


def density(cars, station):
    def crossing(trace):
        for a, b in zip(trace, trace[1:]):
            if a.s < station <= b.s:
                return a.t + (b.t - a.t) * (station - a.s) / (b.s - a.s)
        raise ValueError(f"not every car reached {station} m")
    positions = [crossing(trace) for trace in cars]
    return max(sum(y <= t <= y + 1.5 for t in positions) for y in positions)


def pair_time(a, b):
    near = (380 <= x.s < 995 and 380 <= y.s < 995 and min(x.speed, y.speed) > 40
            and abs(x.s - y.s) < 4.55 and 2.2 < abs(x.t - y.t) < 7 for x, y in zip(a, b))
    counts = (len(list(group)) for valid, group in groupby(near) if valid)
    return sum(n for n in counts if n >= 6) / 20


def clean_gains(a, b):
    """Require a real clearance on each side of a crossing. Reject a quick reversal."""
    a, b = a[3::4], b[3::4]  # match the 5 Hz full-race screen
    gap = [x.s - y.s for x, y in zip(a, b)]
    for i in range(15, len(a) - 15):
        if (gap[i] >= 0) == (gap[i - 1] >= 0) or abs(gap[i] - gap[i - 1]) > 12:
            continue
        if not 0 <= a[i].s < 995 or not 2.15 < abs(a[i].t - b[i].t) < 7:
            continue
        if not all(a[k].clean and b[k].clean for k in range(i - 5, i + 6)):
            continue
        sign = 1 if gap[i] > gap[i - 1] else -1
        before = [-sign * z for z in gap[i - 15:i]]
        after = [sign * z for z in gap[i:i + 15]]
        if (min(before + after) >= -.01
                and any(min(before[j:j + 3]) > 5 for j in range(13))
                and any(min(after[j:j + 5]) > 5 for j in range(11))):
            yield i


def measure(path):
    record, cars = read(path)
    bands = [density(cars, station) for station in range(500, 701, 25)]
    seconds = sum(pair_time(a, b) for a, b in combinations(cars, 2))
    gains = sum(1 for a, b in combinations(cars, 2) for _ in clean_gains(a, b))
    return (record["m"], record["seed"]), (bands[4], sum(bands) / len(bands), seconds, gains,
                                          int(record["hitTicks"]), int(record["hard"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stock", type=Path)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    ref, before = measure(args.stock)
    case, after = measure(args.trial)
    if ref != case:
        parser.error("preset and seed must match")
    print(*ref, "band600 mean500:700 pair_seconds_380:995 clean_gains hit_ticks hard_car_ticks")
    for label, numbers in (("stock", before), ("trial", after)):
        print(label, *(f"{n:.2f}" if isinstance(n, float) else n for n in numbers))
