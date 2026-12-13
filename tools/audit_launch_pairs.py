"""Audit 20 Hz drive_stage_check launch decisions, using future rows as labels only.

python tools/audit_launch_pairs.py target/stock_8.csv target/candidate_8.csv

The lane handover is observed at 20 Hz, not at its exact controller tick.
"rear" means the closing car would reach the nominal bumper position within
1.5 s at current speed but was outside the old instantaneous screen. It does
*not* establish the runtime decision, which uses delayed perceptions. The
future margin label is the maximum of the two signed axis gaps, minimized
over synchronized samples. It is neither mesh clearance nor a collision count.
"""
import argparse
import csv
import itertools
import json
import math
from pathlib import Path
import sys

STEP = 0.05
LOOK = 30
LAST_SEC = 39
STYLES = ("crest", "flare", "ridge", "mesa", "ion", "ridge")


def read(path):
    assets = Path(__file__).resolve().parents[1] / "assets" / "vehicles"
    profiles = [json.loads((assets / f"gt3_{name}.spec.json").read_bytes())["dimensions"]
                for name in STYLES]
    frames = []
    with path.open(newline="") as f:
        rows = csv.DictReader(f)
        for sec, group in itertools.groupby(rows, key=lambda r: float(r["sec"])):
            cars = list(group)
            if not frames:
                start = sec
            if abs(start + len(frames) * STEP - sec) > 0.001:
                raise ValueError(f"{path}: unexpected cadence at {sec}")
            if [int(c["car"]) for c in cars] != list(range(24)):
                raise ValueError(f"{path}: not a complete 24-car grid at {sec}")
            for i, c in enumerate(cars):
                dims = profiles[i % len(profiles)]
                for name in ("s", "t", "heading", "v", "brake", "force_n"):
                    c[name] = float(c[name])
                    if not math.isfinite(c[name]):
                        raise ValueError(f"{path}: non-finite {name} at {sec}")
                cos, sin = abs(math.cos(c["heading"])), abs(math.sin(c["heading"]))
                c["length"] = dims["length"]
                c["hl"] = 0.5 * (dims["length"] * cos + dims["width"] * sin)
                c["hw"] = 0.5 * (dims["width"] * cos + dims["length"] * sin)
            frames.append((sec, cars))
            if sec >= LAST_SEC + STEP * LOOK:
                return frames
    raise ValueError(f"{path}: incomplete launch window")


def rear_encounters(window, index):
    ego = window[0][1][index]
    for j, other in enumerate(window[0][1]):
        gap = ego["s"] - other["s"]
        closure = other["v"] - ego["v"]
        if closure <= 3 or gap <= ego["length"] + 0.2 * ego["v"]:
            continue
        ttc = (gap - ego["hl"] - other["hl"]) / closure
        if ttc > STEP * LOOK:
            continue
        nearest = math.inf
        for _, field in window:
            a, b = field[index], field[j]
            x = abs(a["s"] - b["s"]) - a["hl"] - b["hl"]
            y = abs(a["t"] - b["t"]) - a["hw"] - b["hw"]
            nearest = min(nearest, max(x, y))
        yield j + 1, nearest


def summarize(path):
    frames = read(path)
    merges = target = pulses = rear = close = 0
    selected = []
    brake = [0.0] * 24
    for k, (sec, cars) in enumerate(frames):
        if sec > LAST_SEC:
            break
        for i, car in enumerate(cars):
            if car["target_restriction"] == "StartYield":
                brake[i] += STEP * car["brake"]
            if sec < 2 or car["path_kind"] != "StartMerge":
                continue
            if frames[k - 1][1][i]["path_kind"] != "HeldStart":
                continue
            merges += 1
            window = frames[k:k + LOOK + 1]
            if car["target_restriction"] == "StartYield":
                target += 1
                selected.append(i + 1)
                pulses += any(field[i]["brake"] > 0.4 and
                              field[i]["target_restriction"] == "StartYield"
                              for _, field in window)
            for _, minimum in rear_encounters(window, i):
                rear += 1
                close += minimum < 0.30
    return dict(case=path.stem, merges=merges, yield_at_merge=target,
                yielding_numbers="/".join(map(str, selected)), brake_pulses=pulses,
                yield_brake_s=round(sum(brake), 3), number_2_s=round(brake[1], 3),
                fast_rear=rear, near_both_axes=close)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", type=Path, nargs="+")
    for n, trace in enumerate(parser.parse_args().traces):
        result = summarize(trace)
        if n == 0:
            writer = csv.DictWriter(sys.stdout, result.keys(), lineterminator="\n")
            writer.writeheader()
        writer.writerow(result)
