"""Compare 24-car Aoyama drive_review starts (12-tick CSV, through green +45s).

Strip occupancy is measured as each car crosses the same station. Two-wide
exposure instead counts simultaneous samples. Neither is a contact count or
an official pass; see the corresponding drive_review log for those.
"""

import argparse
from collections import Counter
from itertools import combinations
from pathlib import Path

from audit_release_queue import DT, HZ, frames

STATIONS = (280, 500, 550, 600, 650, 700, 800)
END = 45 * HZ


def column(samples):
    lateral = samples.values()
    return max(sum(y <= t < y + 1.5 for t in lateral) for y in lateral)


def report(path):
    crossings = {s: {} for s in STATIONS}
    previous = {}
    held = Counter()
    counts = Counter()
    sustained = set()
    in_line = 0
    for tick, field, _ in frames(path):
        if len(field) != 24:
            raise ValueError(f"{path}: expected all cars at tick {tick}")
        for car in field:
            before = previous.get(car.number)
            if before and before.station < car.station:
                for station, samples in crossings.items():
                    if before.station < station <= car.station:
                        u = (station - before.station) / (car.station - before.station)
                        t = before.lateral + u * (car.lateral - before.lateral)
                        samples.setdefault(car.number, t)
            previous[car.number] = car
        next_held = Counter()
        active = (c for c in field if 280 <= c.station <= 900 and c.speed > 75)
        for a, b in combinations(active, 2):
            ds = abs(a.station - b.station)
            dy = abs(a.lateral - b.lateral)
            in_line += ds < 20 and dy <= 1.5
            if ds < 4.5 and 2.15 < dy < 7.5:
                pair = tuple(sorted((a.number, b.number)))
                counts[pair] += 1
                next_held[pair] = held[pair] + 1
                if next_held[pair] >= 3:
                    sustained.add(pair)
        held = next_held
        if tick == END:
            break
    else:
        raise ValueError(f"{path}: missing the end of the 45 s opening")
    if not all(len(row) == 24 for row in crossings.values()):
        raise ValueError(f"{path}: incomplete crossings between 280 and 800 m")
    strip = [column(crossings[s]) for s in STATIONS[1:]]
    print(path.stem, "strip500..800", *strip,
          "side_pair_s", round(sum(counts.values()) * DT, 1),
          "sustained_pairs", len(sustained),
          "in_line_pair_s", round(in_line * DT, 1))
    print("  side exposure:", " ".join(
        f"{a}/{b}={counts[a, b] * DT:.1f}s" for a, b in sorted(sustained)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", nargs="+", type=Path)
    for source in parser.parse_args().csv:
        report(source)
