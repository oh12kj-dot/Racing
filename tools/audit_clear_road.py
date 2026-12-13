"""Detect queues at green-flag speed limits and compare the front battle.

Use the GT3 24-car preset of drive_stage_check, with its optional line CSV.
Durations are counts of 20 Hz samples divided by 20, not unique events.
Contact kNs sum individual sampled loads, not physics integrator impulses. An adjacent car may occupy
a lane even when nobody is further up the road; report that separately.
An EngagementAbort + release_yield frame excludes local yellow, pit and
higher-priority avoidance by construction (see driver.rs). Other causes
are screens only; the standard trace has no explicit yellow flag column.
"""
import argparse
import csv
import math
from pathlib import Path
from statistics import median
import sys


def profiles(path):
    length = 0.0
    lines = [[] for _ in range(5)]
    with path.open(newline="") as f:
        for r in csv.DictReader(f):
            length = length or float(r["length"])
            index = int(r["car"])
            if not 0 <= index < 5 or length <= 0 or float(r["length"]) != length:
                raise ValueError(f"{path}: inconsistent profile")
            line = lines[index]
            if float(r["station"]) != min(len(line), length):
                raise ValueError(f"{path}: missing or reordered profile station")
            line.append(float(r["profile_v"]))
    if any(len(a) != math.ceil(length) + 1 for a in lines):
        raise ValueError("expected a one-metre profile for each of the five GT3 variants")
    return lines, length


def frames(path):
    with path.open(newline="") as f:
        rows = csv.reader(f)
        names = next(rows, [])
        channels = "tick sec car position lap s v edge heading force_n incident pit run stops leadgap decision target_restriction".split()
        columns = [names.index(k) for k in channels]
        frame = []
        first = None
        for n, row in enumerate(rows):
            if len(row) != len(names):
                raise ValueError(f"{path}: truncated row {n+2}")
            tick, sec, car, pos, lap, s, v, edge, yaw, force, incident, pit, run, stops, gap, decision, source = (
                row[i] for i in columns
            )
            if n == 0:
                first = int(tick)
            numeric = sec, s, v, edge, yaw, force, gap
            if not all(math.isfinite(float(field)) for field in numeric):
                raise ValueError(f"{path}: invalid observation at {tick}")
            if int(car) != n % 24 or int(tick) != first + 3 * (n // 24):
                raise ValueError(f"{path}: incorrect car order or cadence at {tick}")
            frame.append((int(pos), int(lap), float(s), float(v), float(edge),
                          float(yaw), float(force), int(incident), int(pit),
                          int(run), int(stops), float(gap), decision, source))
            if len(frame) == 24:
                yield float(sec), frame
                frame = []
        if frame or first is None:
            raise ValueError(f"{path}: empty trace or incomplete last frame")


def audit(path, laps, lines, length, details):
    exposed = strict = other = close = 0
    force = impulse = edge_samples = 0
    race_gap, lead_swaps = [], 0
    prev = winner = None
    first = [None] * 24
    finished = {}
    for sec, frame in frames(path):
        # Count stopped cars on-track; exclude pit-lane and retired cars.
        active = {i: r for i, r in enumerate(frame) if not r[8] and not r[9] and r[1] <= laps}
        for i, r in enumerate(frame):
            if r[8] in (2, 3) and first[i] is None:
                first[i] = r[1]
            if r[1] > laps:
                finished.setdefault(i, sec)
                if r[0] == 1 and winner is None:
                    winner = i + 1
        leaders = sorted((r[0], i, r) for i, r in active.items() if r[0] in (1, 2))
        if sec >= 30 and len(leaders) == 2 and leaders[0][2][10] == leaders[1][2][10]:
            (_, leader, p), (_, _, q) = leaders
            race_gap.append((p[2] - q[2]) % length)
            lead_swaps += prev is not None and prev != leader
            prev = leader
        else:
            prev = None
        for i, r in active.items():
            _, _, s, v, edge, yaw, f, incident, _, _, _, gap, decision, source = r
            force += f > 0
            impulse += f / 20
            edge_samples += edge < 0
            if sec <= 15:
                continue
            close += abs(v) < 16.67 and gap < 20 and not (3300 <= s < 3400)
            if incident or edge <= .2 or f > 0 or abs(yaw) >= .28 or not 9 <= v <= 20.5:
                continue
            profile = lines[(0, 1, 2, 3, 4, 2)[i % 6]][int(s % length)]
            if profile < 35:
                continue
            ahead = rear = length
            tail = 0
            for j, a in active.items():
                if j == i:
                    continue
                ds = (a[2] - s + length / 2) % length - length / 2
                if ds >= 0:
                    ahead = min(ahead, ds)
                else:
                    rear = min(rear, -ds)
                    tail += -65 <= ds < -.5 and a[3] < 25
            if ahead <= 30 or tail < 2:
                continue
            confirmed = decision == "release_yield" and source == "EngagementAbort"
            exposed += confirmed
            strict += confirmed and rear > 5
            other += not confirmed
            if details:
                details.writerow([path.stem, sec, i + 1, round(v * 3.6, 1), round(profile * 3.6, 1),
                                  round(ahead, 2), round(rear, 2), tail, decision, source])
    stops_ok = sum((stops == 0 and p is None) if laps == 5 else (stops == 1 and p in (3, 4, 5))
                   for p, stops in zip(first, (r[10] for r in frame)))
    finish_times = sorted(finished.values())
    return dict(case=path.stem, duration=sec, finished=len(finished), correct_pits=stops_ok,
                clear_release_s=exposed / 20, no_adjacent_release_s=strict / 20,
                other_screen_s=other / 20, close_slow_ex_hairpin_s=close / 20,
                contact_car_s=force / 20, sampled_kNs=round(impulse / 1000, 2),
                centre_out_car_s=edge_samples / 20, winner=winner or "",
                lead_swaps=lead_swaps, lead_median_m=round(median(race_gap), 2) if race_gap else "",
                lead_under_20m_s=sum(x < 20 for x in race_gap) / 20,
                finish_gap_s=round(finish_times[1] - finish_times[0], 2) if len(finish_times) > 1 else "")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("laps", type=int, choices=(5, 8))
    parser.add_argument("lines", type=Path, help="matching dry/wet line profile from drive_stage_check")
    parser.add_argument("traces", nargs="+", type=Path)
    parser.add_argument("--details", type=Path, help="new output CSV for individual samples")
    args = parser.parse_args()
    lines, length = profiles(args.lines)
    details = args.details.open("x", newline="") if args.details else None
    try:
        out = csv.writer(details) if details else None
        if out:
            out.writerow("case sec number kmh profile_kmh ahead_m rear_m followers decision cap".split())
        for n, path in enumerate(args.traces):
            result = audit(path, args.laps, lines, length, out)
            if n == 0:
                writer = csv.DictWriter(sys.stdout, result, lineterminator="\n")
                writer.writeheader()
            writer.writerow(result)
    finally:
        if details:
            details.close()
