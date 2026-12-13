"""Summarize complete 20 Hz drive_stage_check traces, with sibling stderr .txt files.

Usage: python tools/summarize_drive_stage.py 5 target/stock.csv target/trial.csv
Crossing the line at launch is not a racing lap. Do not mix laps, weather,
assets or sampling cadence between two arms. Force samples are per car, not
unique collisions. Positions and car indices are deliberately kept separate.
"""
import argparse
import csv
import math
from pathlib import Path
import re
import sys


def summarize(path, laps):
    log = path.with_suffix(".txt").read_text(encoding="utf-8-sig")
    match = re.search(r"seed=(\d+) sec=([\d.]+) passed=(\d+)", log)
    if not match:
        raise ValueError(f"{path}: missing end-of-run record")
    seed, duration, passes = match.groups()
    finished, retired, stops, deep, yaw = ([0] * 24 for _ in range(5))
    starts = contact = slow = excursions = lost = peak = 0
    front = {}
    pit_laps = {}
    with path.open(newline="") as file:
        reader = csv.reader(file)
        cols = next(reader)
        fields = "tick sec car position lap run pit stops s v heading edge force_n brake target_restriction"
        indices = [cols.index(name) for name in fields.split()]
        for n, row in enumerate(reader):
            if len(row) != len(cols):
                raise ValueError(f"{path}: incomplete row {n + 2}")
            tick, sec, car, pos, lap, run, pit, count, s, v, heading, edge, force, brake, source = (
                row[i] for i in indices
            )
            i = int(car)
            if n == 0:
                first = int(tick)
            if i != n % 24 or int(tick) != first + 3 * (n // 24):
                raise ValueError(f"{path}: missing car or non-20 Hz cadence at row {n + 2}")
            t, speed, angle, margin, load = map(float, (sec, v, heading, edge, force))
            if not all(map(math.isfinite, (t, speed, angle, margin, load, float(s), float(brake)))):
                raise ValueError(f"{path}: non-finite row {n + 2}")
            stops[i] = int(count)
            if pit in ("2", "3"):
                pit_laps.setdefault(i, int(lap))
            finished[i] |= int(lap) > laps
            retired[i] = run != "0" and not finished[i]
            if finished[i] or retired[i] or pit != "0":
                deep[i] = yaw[i] = 0
                continue
            if t == 21.0 and pos in ("1", "2"):
                front[pos] = float(s)
            if source == "StartYield":
                starts += float(brake)
            contact += load > 0
            peak = max(peak, load)
            if t <= 15.0:
                continue
            slow += abs(speed) < 2
            deep[i] = deep[i] + 1 if margin < -0.5 else 0
            yaw[i] = yaw[i] + 1 if abs(angle) > 0.55 and speed > 8 else 0
            excursions += deep[i] == 6
            lost += yaw[i] == 5
    if n % 24 != 23 or abs(t - float(duration)) > 0.005:
        raise ValueError(f"{path}: truncated trace or mismatched log")
    return dict(case=path.stem, seed=seed, seconds=duration, crossed=sum(finished),
                retired=sum(retired), total_stops=sum(stops), one_stop=stops.count(1),
                observed_lane_laps="/".join(map(str, sorted(set(pit_laps.values())))),
                passes=passes, gap21_m=round(front["1"] - front["2"], 2),
                start_yield_brake_s=round(starts / 20, 3), low_car_s=slow / 20,
                deep=excursions, heading_losses=lost, contact_car_s=contact / 20,
                peak_kn=round(peak / 1000, 1))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("laps", type=int, choices=(5, 8))
    parser.add_argument("traces", type=Path, nargs="+")
    args = parser.parse_args()
    for index, trace in enumerate(args.traces):
        result = summarize(trace, args.laps)
        if not index:
            output = csv.DictWriter(sys.stdout, result.keys(), lineterminator="\n")
            output.writeheader()
        output.writerow(result)
