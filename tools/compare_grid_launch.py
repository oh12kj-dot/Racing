"""Match native drive_review 60 Hz starts by preset, seed and car, not position.

    python tools/compare_grid_launch.py old new G5-42 G8-44213 W5-42
    python tools/compare_grid_launch.py old new G5-42 --cars

Both tags must have full-rate CSVs from the same grid. Only the first 17 s
are read. The rest of the race still needs a separate review.
"""

import argparse
import csv
from collections import Counter, defaultdict
from dataclasses import dataclass, field
import math
from pathlib import Path
import re
from statistics import median

HZ = 60
CARS = 24
FRAMES = 17 * HZ
MARKS = (0.1, 20, 50, 100)


@dataclass
class Car:
    start: tuple = ()
    previous: float = 0.0
    times: dict = field(default_factory=dict)
    brake: Counter = field(default_factory=Counter)
    peak: float = 0.0
    handover: int = 0
    end_seen: bool = False
    peak_yield: float = 0.0
    peak_at: float = 0.0

    def observe(self, tick, row):
        v, brake, hit, position, lateral = (float(row[k]) for k in ("v", "br", "hit", "s", "t"))
        if not all(math.isfinite(x) for x in (v, brake, hit, position, lateral)):
            raise ValueError(f"non-finite reading at tick {tick}")
        if tick == 1:
            self.start = (position, lateral)
        for kmh in MARKS:
            if kmh not in self.times and self.previous < kmh <= v:
                self.times[kmh] = (tick - (v - kmh) / (v - self.previous)) / HZ
        self.previous = v
        # Exclude holding the grid brake before movement. Preserve the
        # restriction that set the target, not the last pedal-rate limiter.
        if 0.1 in self.times and 100 not in self.times and brake > 0.1:
            self.brake[row["restriction"]] += 1
        self.peak = max(self.peak, hit / 1000)
        # The end of the 340 m brake test is not the end of the merge.
        # Include late activations, but never count the pre-line wrap as
        # a car already past the far edge of the observation window.
        if 280 <= position <= 430:
            self.handover += 1
            if row["restriction"] == "StartYield" and brake > self.peak_yield:
                self.peak_yield, self.peak_at = brake, position
        elif self.handover and position > 430:
            self.end_seen = True


def read(path):
    cars = [Car() for _ in range(CARS)]
    with path.open(newline="", encoding="utf-8-sig") as stream:
        rows = csv.DictReader(stream)
        for tick in range(1, FRAMES + 1):
            for number, car in enumerate(cars, 1):
                row = next(rows, None)
                if not row or (int(row["tick"]), int(row["car"])) != (tick, number):
                    raise ValueError(f"{path}: expected tick {tick}, car {number}; "
                                     "use CSV_STEP=1 and at least 17 s")
                car.observe(tick, row)
    missing = [i for i, car in enumerate(cars, 1) if 100 not in car.times]
    if missing:
        raise ValueError(f"{path}: did not reach 100 km/h by 17 s: {missing}")
    return cars


def summary(tag, cars):
    t = sorted(car.times[100] for car in cars)
    brake = Counter()
    for car in cars:
        brake.update(car.brake)
    reasons = ", ".join(f"{k}={n/HZ:.2f}" for k, n in brake.most_common())
    times = " ".join(f"t{k}={median(c.times[k] for c in cars):.3f}" for k in MARKS)
    print(f"  {tag} {times} p95={t[math.ceil(.95*len(t))-1]:.3f} max={t[-1]:.3f} "
          f"brake={sum(brake.values())/HZ:.2f} car-s ({reasons or 'none'}) "
          f"peak={max(c.peak for c in cars):.2f} kN")


def handover(tag, cars):
    watched = sum(car.handover > 0 for car in cars)
    passed = sum(car.end_seen for car in cars)
    braked = sum(car.peak_yield > 0.1 for car in cars)
    second = cars[1]
    peak = f"{second.peak_yield:.3f} at {second.peak_at:.1f}m" if second.peak_yield else "none"
    if not second.handover:
        peak = "not observed"
    elif not second.end_seen:
        peak += " (partial)"
    print(f"  {tag} entered={watched} cleared={passed} StartYield>10%={braked} "
          f"car #2 peak={peak}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("before")
    ap.add_argument("after")
    ap.add_argument("runs", nargs="+", metavar="PRESET-SEED")
    ap.add_argument("--directory", type=Path, default=Path("target/exp"))
    ap.add_argument("--cars", action="store_true", help="also print individual results")
    ap.add_argument("--handover", action="store_true",
                    help="include observed 280-430 m StartYield brakes within the same 17 s")
    args = ap.parse_args()
    if len(set(args.runs)) != len(args.runs):
        ap.error("duplicate run")
    groups = defaultdict(list)
    for run in args.runs:
        if not re.fullmatch(r"(?:[FGW][58]|R5)-(?:0|[1-9][0-9]*)", run):
            ap.error(f"invalid run: {run}")
        try:
            before, after = (read(args.directory / f"{tag}-{run}.csv")
                             for tag in (args.before, args.after))
        except (OSError, ValueError, TypeError, KeyError, csv.Error) as err:
            ap.error(str(err))
        if args.handover:
            print(f"{run} handover (partial if cleared < {CARS}):")
            handover(args.before, before)
            handover(args.after, after)
        for i, (a, b) in enumerate(zip(before, after), 1):
            if a.start != b.start:
                ap.error(f"{run} #{i}: different starting coordinates")
            groups[run[0]].append((run, i, a, b))
            if args.cars or a.peak > 0 or b.peak > 0:
                print(f"{run} #{i} 100={a.times[100]:.3f}->{b.times[100]:.3f}s "
                      f"peak={a.peak:.2f}->{b.peak:.2f} kN")
    for preset, pairs in groups.items():
        print(f"{preset}: {len(pairs)} matched starts")
        summary(args.before, [a for _, _, a, _ in pairs])
        summary(args.after, [b for _, _, _, b in pairs])
        deltas = [b.times[100] - a.times[100] for _, _, a, b in pairs]
        run, number, _, _ = pairs[deltas.index(max(deltas))]
        print(f"  faster={sum(d < 0 for d in deltas)} slower={sum(d > 0 for d in deltas)} "
              f"median delta={median(deltas):+.3f}s max delta={max(deltas):+.3f}s "
              f"({run} #{number})")


if __name__ == "__main__":
    main()
