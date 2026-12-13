"""Summarize complete 20 Hz drive_stage_check traces, with sibling stderr .txt files.

Usage: python tools/summarize_drive_stage.py 5 target/stock.csv target/trial.csv
Crossing the line at launch is not a racing lap. Do not mix laps, weather,
assets or sampling cadence between two arms. Force samples are per car, not
unique collisions. Positions and car indices are deliberately kept separate.
Close/slow time is a proxy, not a judgement that a pass was available.
Its second column excludes the Aoyama 3300-3399 m hairpin. Whole-body
excursions use projected extent, not wheel contact. All three exclude
the first 15 seconds, pit phases and inactive cars.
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
    close = away = outside = 0
    reverse_legs = [0] * 24
    reversing = [False] * 24
    reverse_min = math.inf
    reverse_peak = reverse_blocked = reverse_contact = 0
    front = {}
    pit_laps = {}
    with path.open(newline="") as file:
        reader = csv.reader(file)
        cols = next(reader)
        fields = "tick sec car position lap run pit stops s v heading edge force_n brake target_restriction"
        indices = [cols.index(name) for name in fields.split()]
        gap_col = cols.index("leadgap") if "leadgap" in cols else None
        body_col = cols.index("body_out_m") if "body_out_m" in cols else None
        has_reverse = {"gear", "body_out_m", "gate"} <= set(cols)
        if has_reverse:
            gear, body_out, gate = (cols.index(k) for k in ("gear", "body_out_m", "gate"))
        n = -1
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
            if has_reverse:
                old, reversing[i] = reversing[i], int(row[gear]) < 0
                if reversing[i]:
                    reverse_legs[i] += int(not old)
                    reverse_min = min(reverse_min, float(row[body_out]))
                    reverse_peak = max(reverse_peak, -speed)
                    reverse_blocked += row[gate] == "true" and float(row[cols.index("throttle")]) > 0
                    reverse_contact += load > 0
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
            if gap_col is not None and abs(speed) < 16.67 and float(row[gap_col]) < 20:
                close += 1
                away += not (3300 <= float(s) < 3400)
            if body_col is not None:
                outside += float(row[body_col]) > 0
            deep[i] = deep[i] + 1 if margin < -0.5 else 0
            yaw[i] = yaw[i] + 1 if abs(angle) > 0.55 and speed > 8 else 0
            excursions += deep[i] == 6
            lost += yaw[i] == 5
    if n < 0 or n % 24 != 23 or abs(t - float(duration)) > 0.005:
        raise ValueError(f"{path}: truncated trace or mismatched log")
    # Gear is the command, not inferred from a negative speed at a standstill.
    reverse = "/".join(f"#{i + 1}:{legs}" for i, legs in enumerate(reverse_legs) if legs)
    return dict(case=path.stem, seed=seed, seconds=duration, crossed=sum(finished),
                retired=sum(retired), total_stops=sum(stops), one_stop=stops.count(1),
                observed_lane_laps="/".join(map(str, sorted(set(pit_laps.values())))),
                passes=passes, gap21_m=round(front["1"] - front["2"], 2),
                start_yield_brake_s=round(starts / 20, 3), low_car_s=slow / 20,
                deep=excursions, heading_losses=lost, contact_car_s=contact / 20,
                peak_kn=round(peak / 1000, 1),
                reverse_legs=(reverse or "none") if has_reverse else "not_recorded",
                min_outside_m=round(reverse_min, 3) if reverse else "",
                max_back_mps=round(reverse_peak, 3) if reverse else "",
                blocked_power_samples=reverse_blocked if reverse else "",
                back_contact_samples=reverse_contact if reverse else "",
                close_slow_car_s=close / 20 if gap_col is not None else "",
                close_slow_away_hairpin_car_s=away / 20 if gap_col is not None else "",
                whole_body_out_car_s=outside / 20 if body_col is not None else "")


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
