"""Compare matched Aoyama Ring drive_review CSV/log pairs (12-tick export).

A slow pack is an exposure screen, not necessarily an error or a yellow:
the standard CSV has no flag column. Durations count occupied 5 Hz samples.
See docs/rolling-queue-release.md for reproduction and interpretation.
"""

import argparse
import csv
from dataclasses import dataclass, field
from itertools import groupby
import json
import math
from pathlib import Path
from statistics import median

LENGTH = 4139.087
HZ, STRIDE = 60, 12
DT = STRIDE / HZ


@dataclass(frozen=True)
class Car:
    number: int
    station: float
    lateral: float
    speed: float
    eligible: bool
    yielding: bool


def frames(path):
    """Only running cars appear in drive_review. A finisher can disappear, not reappear."""
    with path.open(newline="", encoding="utf-8-sig") as f:
        reader = csv.reader(f)
        names = next(reader, ())
        if not names or names[0] != "tick" or len(set(names)) != len(names):
            raise ValueError(f"{path}: expected drive_review CSV header")
        channels = "car lap s t v heading mode profile restriction attack pit".split()
        indices = [names.index(k) for k in channels]
        previous = set(range(1, 25))
        for n, (tick, rows) in enumerate(groupby(reader, lambda r: int(r[0])), 1):
            if tick != STRIDE * n:
                raise ValueError(f"{path}: expected 12-tick cadence, got tick {tick}")
            laps, on_track = {}, []
            for row in rows:
                if len(row) != len(names):
                    raise ValueError(f"{path}: truncated row at {tick}")
                car, lap, s, t, v, yaw, mode, profile, source, attack, pit = (row[j] for j in indices)
                number = int(car)
                if number not in previous or number in laps:
                    raise ValueError(f"{path}: out-of-sequence car {car} at {tick}")
                laps[number] = int(lap)
                s, t, v, yaw, profile = map(float, (s, t, v, yaw, profile))
                if not all(map(math.isfinite, (s, t, v, yaw, profile))):
                    raise ValueError(f"{path}: invalid observation at {tick}")
                if int(pit):
                    continue
                eligible = profile >= 110 and abs(yaw) < 0.4 and v > 5
                yielding = (eligible and v < 75 and mode == "FreeAir"
                            and source == "EngagementAbort" and attack == "release_yield")
                on_track.append(Car(number, s, t, v, eligible, yielding))
            if n == 1 and set(laps) != previous:
                raise ValueError(f"{path}: expected 24 starters")
            previous = set(laps)
            yield tick, on_track, laps


def groups(cars):
    # Include parallel queues and groups crossing the start/finish seam.
    slow = sorted((c for c in cars if c.eligible and c.speed < 70), key=lambda c: c.station)
    if len(slow) < 4:
        return set()
    wrapped = slow + slow[:3]
    return {tuple(sorted(c.number for c in wrapped[j:j + 4]))
            for j in range(len(slow))
            if all((wrapped[k + 1].station - wrapped[k].station) % LENGTH <= 21
                   for k in range(j, j + 3))}


def lines(cars, *, band=False):
    """Three rolling cars in one lane. A faster intervening car breaks the line."""
    rolling = {c.number for c in cars if c.eligible and
               (40 <= c.speed < 80 if band else c.speed <= 75)}
    if len(rolling) < 3:
        return set()
    next_car = {}
    for c in cars:
        if c.number in rolling:
            ahead = min((other for other in cars if abs(other.lateral - c.lateral) < 1.75
                         and 0.5 < (other.station - c.station) % LENGTH < 20),
                        key=lambda other: (other.station - c.station) % LENGTH, default=None)
            if ahead and ahead.number in rolling:
                next_car[c.number] = ahead.number
    chains = {(back, middle, next_car[middle]) for back, middle in next_car.items()
              if middle in next_car}
    if not band:
        return chains
    # A sensitivity check for the viewer's specific "in the sixties"
    # report. Keep faster intervening cars in the nearest-neighbour scan.
    sixties = {c.number for c in cars if 60 <= c.speed < 70}
    return {chain for chain in chains if sixties.intersection(chain)}


@dataclass
class Episodes:
    live: dict = field(default_factory=dict)
    peak: tuple = (0, 0, ())
    occupied: int = 0

    def add(self, tick, groups):
        self.live = {group: self.live.get(group, tick) for group in groups}
        self.occupied += bool(groups)
        for group, start in self.live.items():
            elapsed = tick - start + STRIDE
            if elapsed > self.peak[0] or (elapsed == self.peak[0] and group < self.peak[2]):
                self.peak = elapsed, start, group

    def report(self):
        elapsed, start, group = self.peak
        return (f"longest={elapsed / HZ:.1f}s start={start / HZ:.1f}s cars={group} "
                f"any={self.occupied * DT:.1f}s")


def summary(path, until):
    lines = path.with_suffix(".log").read_text(encoding="utf-8-sig").splitlines()
    records = [dict(field.split("=", 1) for field in line.split())
               for line in lines if line.startswith("m=")]
    if until is not None:
        records = [r for r in records if float(r["t"]) == until]
    if not records or not any(line.startswith("order ") for line in lines):
        raise ValueError(f"{path}: expected a complete log with the requested checkpoint")
    result = records[-1]
    if until is None and result["m"].endswith("8"):
        order = next(line for line in lines if line.startswith("order "))
        laps, stops = order.split(" pits ")[1].split(" stops ")
        laps, stops = json.loads(laps), json.loads(stops)
        if len(laps) != 24 or len(stops) != 24:
            raise ValueError(f"{path}: incomplete pit records")
        result["window"] = str(sum(3 <= lap <= 5 and count == 1
                                   for lap, count in zip(laps, stops)))
    return result


def audit(path, record):
    end = round(float(record["t"]) * HZ)
    pack, line, band = Episodes(), Episodes(), Episodes()
    yield_samples, last = 0, 0
    lap_start, lap_times = {}, {}
    for tick, cars, laps in frames(path):
        if tick > end:
            break
        last = tick
        # First complete flying lap, before the mandatory stop window.
        for number, lap in laps.items():
            if lap == 2:
                lap_start.setdefault(number, tick)
            if lap == 3 and number in lap_start:
                lap_times.setdefault(number, (tick - lap_start[number]) / HZ)
        if tick < 45 * HZ:
            continue
        pack.add(tick, groups(cars))
        line.add(tick, lines(cars))
        band.add(tick, lines(cars, band=True))
        yield_samples += sum(c.yielding and not any(
            0 < (other.station - c.station) % LENGTH < 30 for other in cars
        ) for c in cars)
    if not last or end - last > STRIDE:
        raise ValueError(f"{path}: missing CSV tail")
    print(f"{path.stem}: clear_yield={yield_samples * DT:.1f}car-s")
    print("  pack4", pack.report())
    print("  line3", line.report())
    if lap_times:
        print(f"  lap2_median={median(lap_times.values()):.1f}s n={len(lap_times)}")
    keys = "m seed t win chk dnf stops passes bad spin fastslow slowlead stuck hitTicks hard peak centreOff"
    if "window" in record:
        keys += " window"
    print("  " + " ".join(f"{k}={record[k]}" for k in keys.split()))
    print("  band60", band.report())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stock", type=Path)
    parser.add_argument("trial", type=Path)
    parser.add_argument("--until", type=float, help="exact shared log checkpoint, seconds from green")
    args = parser.parse_args()
    old, new = summary(args.stock, args.until), summary(args.trial, args.until)
    if any(old[k] != new[k] for k in ("m", "seed")):
        parser.error("class, laps, conditions and seed must match")
    audit(args.stock, old)
    audit(args.trial, new)
