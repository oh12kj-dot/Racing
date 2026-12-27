"""Stage 1 cause tables from the drive_review CSV and the metrics of tools/driving_metrics.py.

    py tools/driving_causes.py ARM_DIR [-j JOBS]

Classifies every M2 queue frame (why the car did not pull out, and what set its speed), every
needless brake of M3 and what held the lateral position on lap 1. Rules: docs/driving/causes.md.
"""
import argparse
import json
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

import driving_metrics as dm

WAIT = {"held_up_evidence", "assess_dwell", "follow_dwell", "pressure_entered", "attack_dwell"}
ENTRY = {"commit_gap", "measured_advantage", "insufficient_run", "commit_window"}
GATE_T = {"traffic", "two_wide", "bailout", "ownership"}


def why_not(d, k, c):
    """What kept car c behind on frame k."""
    a, lane = d["attack"][k, c], d["pathKind"][k, c] == "Lane"
    if d["avoid"][k, c] == "BrakeOnly":
        return "avoid-brake-only+lane" if lane else "avoid-brake-only"
    if d["avoid"][k, c] == "Lateral":
        return "avoid-lateral"
    if d["blue"][k, c] or a == "suppressed":
        return "suppressed-other"
    if lane or a == "path_in_motion":
        return "other-path-owner"
    if a in WAIT:
        return "waiting-time"
    if a == "no_dive_or_tow_straight":
        return "no-lateral-option-here"
    if a in ENTRY:
        return "entry-" + a
    if a == "geometry":
        return "gate-G"
    if a in GATE_T:
        return "gate-T-" + a
    if a.startswith(("attack", "setup", "alongside", "complete", "pass")):
        return "attacking"
    if a.startswith("abort"):
        return "aborting"
    return "no-follow-mode" if a == "no_lead" else "other-" + a


def brake_cause(d, x):
    """The rule that asked for the needless brake x (first match wins)."""
    c, k = x["car"] - 1, x["i"]
    r, src = x["restriction"], x["br_source"]
    if r == "StartYield":
        return "start-yield"
    if r in ("EngagementAbort", "AbortFeasibility", "LeadBraking") or src == "OverlapSafety":
        return "engagement-abort"
    if r == "GreenPreparation" or src == "GreenPreparation":
        return "green-preparation"
    if r == "StaleTraffic":
        return "stale-view"
    p = int(d["rpeer"][k, c]) - 1
    if p < 0:
        p = int(d["lead"][k, c]) - 1
    if p < 0:
        return "no-peer-" + r
    # Truth of the car named by the pedal, at the moment the brake began.
    ds = d["s"][k, p] - d["s"][k, c]
    ds -= dm.LAP_M * np.round(ds / dm.LAP_M)
    aside = abs(d["lane"][k, p] - d["lane"][k, c]) - d["hw"][k, p] - d["hw"][k, c]
    if not np.isfinite(ds) or ds < 0 or aside > 0.3:
        base = "peer-not-in-lane"
    elif d["v"][k, p] - d["pv"][k, c] > 7.2:
        base = "delayed-view"  # the peer is really 2 m/s or more faster than it looked
    else:
        base = "peer-in-lane"
    law = {"TrafficSafety": "safety", "FollowingGap": "gap-law",
           "BrakingAvoidanceGap": "avoid-gap"}.get(r, "pedal")
    lane = "+lane" if d["pathKind"][k, c] == "Lane" else ""
    return f"{base}:{law}{lane}"


def one(args):
    path, m = args
    d = dm.load(path / "race.csv")
    d["lane"] = dm.line_offset(d)
    n = len(d["time"])
    frames, pedal, near = Counter(), Counter(), []
    for c, t0, dur, _ in m["m2"]["episodes"]:
        c -= 1
        a = int(round((t0 - d["time"][0]) / dm.DT))
        for k in range(a, min(a + int(round(dur / dm.DT)), n)):
            why = why_not(d, k, c)
            frames[why] += 1
            pedal[d["restriction"][k, c]] += 1
            if why.startswith("avoid-brake"):
                p = int(d["rpeer"][k, c]) - 1
                if p >= 0:
                    near.append((d["v"][k, c] - d["v"][k, p]) / 3.6)
    never = Counter()
    for c, _, t0, dur, _ in m["m2"]["never"]:
        a = int(round((t0 - d["time"][0]) / dm.DT))
        k = range(a, min(a + int(round(dur / dm.DT)), n))
        never[Counter(why_not(d, i, c - 1) for i in k).most_common(1)[0][0]] += 1
    brakes = Counter()
    lost = Counter()
    for x in m["m3"]["items"]:
        b = brake_cause(d, x)
        brakes[b] += 1
        lost[b] += x["lost"]
    lateral = Counter()
    with np.errstate(invalid="ignore"):
        lap1 = (d["time"] <= 60)[:, None] & (d["pit"] == 0)
    for k, c in zip(*np.nonzero(lap1)):
        kind, target = d["pathKind"][k, c], d["latTarget"][k, c]
        lateral["on-the-line" if kind == "-" or (kind != "Lane" and abs(target) < 0.3)
                else "lane-to-line" if kind == "Lane" and abs(target) < 0.3
                else "lane-held" if kind == "Lane" else "offset-" + d["owner"][k, c]] += 1
    return [dict(x) for x in (frames, pedal, never, brakes, lost, lateral)] + [near]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("arm", type=Path)
    p.add_argument("-j", type=int, default=6)
    a = p.parse_args()
    metrics = json.loads((a.arm / "metrics.json").read_text())
    jobs = [(a.arm / k, m) for k, m in metrics.items()]
    with ProcessPoolExecutor(a.j) as pool:
        res = list(pool.map(one, jobs))
    modes = sorted({p.parent.name for p, _ in jobs})
    names = ["M2: why not pulled out [car s per race]", "M2: speed set by [car s per race]",
             "M2: faster but never tried, main reason [n per race]", "M3: needless brakes [n per race]",
             "M3: speed lost [m/s per race]", "Lap 1, first 60 s: lateral position [share]"]
    for i, name in enumerate(names):
        print("\n" + name.ljust(44) + "".join(m.rjust(8) for m in modes))
        table = {}
        for m in modes:
            rs = [r[i] for r, (p, _) in zip(res, jobs) if p.parent.name == m]
            tot = Counter()
            for r in rs:
                tot.update(r)
            scale = {0: 0.1, 1: 0.1}.get(i, 1.0) / len(rs)
            if i == 5:
                scale = 100 / sum(tot.values())
            for k, x in tot.items():
                table.setdefault(k, {})[m] = x * scale
        for k, row in sorted(table.items(), key=lambda q: -sum(q[1].values())):
            print("  " + k.ljust(42) + "".join(f"{row.get(m, 0):8.1f}" for m in modes))
    print("\nbrake-only avoidance in the queue: real closing speed on the named car [m/s]")
    for m in modes:
        x = np.array([q for r, (p, _) in zip(res, jobs) if p.parent.name == m for q in r[6]])
        x = x[np.isfinite(x)]
        if len(x):
            print(f"  {m}: median {np.median(x):.2f}, share closing above 2 m/s {np.mean(x > 2):.2f}")


if __name__ == "__main__":
    main()
