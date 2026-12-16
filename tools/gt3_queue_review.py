#!/usr/bin/env python3
"""Report deterministic GT3 connected slow-train exposure from native replays.

An episode is a symptom, not a verdict that a spin or contact is a bug.
"""
import argparse
from collections import Counter
import csv
import math
from itertools import groupby
from pathlib import Path
import re

HZ = 60
STRIDE = 12
CARS = 24


def replay_status(path, mode, seed):
    """Require real, complete logs from the requested mode and seed."""
    log = path.with_suffix(".log").read_text(encoding="utf-8")
    if not re.search(r"^order \[", log, flags=re.M):
        raise ValueError(f"{path}: missing final order; replay may be incomplete")
    summary = [dict(w.split("=", 1) for w in s.split())
               for s in log.splitlines() if s.startswith("m=")]
    final = summary[-1]
    if final["m"] != mode or int(final["seed"]) != seed:
        raise ValueError(f"{path}: expected {mode}/{seed}, got {final['m']}/{final['seed']}")
    return final


def groups(rows, speed):
    """Return cars in chains of three or more along adjacent lateral strips."""
    slow = sorted(
        (r for r in rows if float(r["v"]) < speed
         and float(r["profile"]) > 110 and int(r["pit"]) == 0),
        key=lambda r: float(r["s"]),
    )
    chain = []
    chains = []
    for r in slow:
        if chain:
            last = chain[-1]
            if (float(r["s"]) - float(last["s"]) > 20
                    or abs(float(r["t"]) - float(last["t"])) >= 2.5):
                if len(chain) >= 3:
                    chains.append(chain)
                chain = []
        chain.append(r)
    if len(chain) >= 3:
        chains.append(chain)
    return [r for chain in chains for r in chain]


def audit(path, after, through, speeds):
    selected = {v: {} for v in speeds}
    ticks = set(range((math.floor(after * HZ / STRIDE) + 1) * STRIDE,
                      math.floor(through * HZ) + 1, STRIDE))
    if not ticks:
        raise ValueError("requested interval has no 5 Hz sample")
    with path.open(newline="", encoding="utf-8-sig") as f:
        reader = csv.DictReader(f)
        for tick, rows in groupby(reader, key=lambda r: int(r["tick"])):
            if tick % STRIDE or not (after * HZ < tick <= through * HZ):
                continue
            if tick not in ticks:
                raise ValueError(f"{path}: duplicate or unexpected sampled tick {tick}")
            ticks.remove(tick)
            frame = list(rows)
            if len(frame) != CARS or len({r["car"] for r in frame}) != CARS:
                raise ValueError(f"{path}: incomplete sampled field at tick {tick}")
            for speed in speeds:
                in_chain = groups(frame, speed)
                if in_chain:
                    selected[speed][tick] = in_chain
    if ticks:
        raise ValueError(f"{path}: {len(ticks)} missing samples; first tick {min(ticks)}")
    return selected


def summarize(selected):
    if not selected:
        return 0.0, 0.0, []
    windows = []
    for tick in selected:
        if not windows or tick != windows[-1][-1] + STRIDE:
            windows.append([])
        windows[-1].append(tick)
    episodes = []
    for episode in windows:
        rows = [r for tick in episode for r in selected[tick]]
        caps = Counter(r["restriction"] for r in rows)
        free_release = sum(r["attack"] == "release_yield" and r["lead"] == "0"
                           and float(r["safe"]) == float("inf") for r in rows)
        # CSV is a 5 Hz sample; intervening hard contacts are in the .log.
        peak = max(float(r["hit"]) for r in rows)
        episodes.append((episode[0] / HZ, len(episode) * STRIDE / HZ, caps,
                         free_release, peak, sorted({int(r["car"]) for r in rows})))
    return len(selected) * STRIDE / HZ, max(e[1] for e in episodes), episodes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", nargs="+", type=Path)
    parser.add_argument("--mode", choices=["G5", "G8"], default="G5")
    parser.add_argument("--seed", type=int, default=40493)
    parser.add_argument("--after", type=float, default=45)
    parser.add_argument("--through", type=float, default=135)
    parser.add_argument("--max-total-under70", type=float,
                        help="opt-in threshold; values are elapsed seconds, not car-seconds")
    args = parser.parse_args()
    fail = False
    try:
        for path in args.csv:
            status = replay_status(path, args.mode, args.seed)
            if float(status["t"]) < args.through:
                raise ValueError(f"{path}: only {status['t']}s, expected through {args.through}s")
            result = audit(path, args.after, args.through, (70, 80))
            print(f"{path.stem} {args.mode}/{args.seed} +{args.after:g}..{args.through:g}s "
                  f"finish={status['chk']} stops={status['stops']} invalid={status['bad']} "
                  f"hard={status['hard']} peak_kN={status['peak']} spins={status['spin']}")
            for speed, selected in result.items():
                total, longest, episodes = summarize(selected)
                print(f"  under{speed}: train={total:.1f}s longest={longest:.1f}s")
                if speed == 70 and args.max_total_under70 is not None:
                    fail |= total > args.max_total_under70
                for start, length, caps, free_release, peak, cars in episodes:
                    print(f"    +{start:.1f} {length:.1f}s cars={cars} "
                          f"caps={dict(caps)} free_release_samples={free_release} "
                          f"sample_peak_N={peak:.0f}")
    except (KeyError, IndexError, ValueError) as error:
        parser.error(str(error))
    return int(fail)


if __name__ == "__main__":
    raise SystemExit(main())
