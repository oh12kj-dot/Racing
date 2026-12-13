"""Compare two 20 Hz drive_stage_check traces for one change in release policy.

Run summarize_drive_stage.py with the correct lap count first to validate
the two complete runs. Match session configuration, flags, seed and assets.
Only the first discrepancy has an identical prefix. Later differences need
independent review, even when the release decision label recurs.
Use --motion to ignore metadata-only changes and centre the same window on
the first difference in position, speed, heading, steering or pedal samples.
"""
import argparse
import csv
import itertools
from pathlib import Path
import sys


def first_change(stock, trial, motion):
    with stock.open("rb") as a, trial.open("rb") as b:
        header = a.readline()
        if header != b.readline():
            raise ValueError("incompatible columns")
        for old, new in itertools.zip_longest(a, b):
            if old == new:
                continue
            if not old or not new:
                raise ValueError("one trace is a strict prefix of the other")
            fields = header.decode().strip().split(",")
            x = dict(zip(fields, old.decode().strip().split(","), strict=True))
            y = dict(zip(fields, new.decode().strip().split(","), strict=True))
            if any(x[k] != y[k] for k in ("tick", "car", "sec")):
                raise ValueError("unaligned samples")
            if motion and all(x[k] == y[k] for k in
                              ("s", "t", "v", "heading", "steer", "brake", "throttle")):
                continue
            return float(x["sec"]), int(x["car"])
    return None


def window(path, start, index):
    # Inspect the first car whose trace changed and its next few seconds.
    # body_out_m is projected whole-body distance outside, not wheel contact.
    rows = []
    with path.open(newline="") as f:
        reader = csv.reader(f)
        header = next(reader)
        follow, time = header.index("car"), header.index("sec")
        for r in reader:
            if int(r[follow]) != index or float(r[time]) < start:
                continue
            if float(r[time]) >= start + 8:
                break
            rows.append(dict(zip(header, r, strict=True)))
    if len(rows) < 9:
        raise ValueError(f"{path}: less than 0.4 s of follow-up")
    first = rows[0]
    pulse = rows[:10]  # [0, 0.5) s
    return dict(case=path.stem, first_sec=start, car_number=index + 1,
                decision=first["decision"], lateral=first["return_decision"],
                target=first["target_restriction"], target_mps=first["target_mps"],
                brake_peak_05s=max(float(r["brake"]) for r in pulse),
                brake_s_05s=round(sum(float(r["brake"]) for r in pulse) / 20, 4),
                kmh_at_04s=round(3.6 * float(rows[8]["v"]), 2),
                observed_s=len(rows) / 20,
                min_edge_m=min(float(r["edge"]) for r in rows),
                max_body_out_m=max(float(r["body_out_m"]) for r in rows),
                body_out_s=sum(float(r["body_out_m"]) > 0 for r in rows) / 20,
                contact_s=sum(float(r["force_n"]) > 0 for r in rows) / 20)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--motion", action="store_true")
    parser.add_argument("stock", type=Path)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    change = first_change(args.stock, args.trial, args.motion)
    if change is None:
        print(f"{args.stock.stem} and {args.trial.stem}: no difference in selected fields")
    else:
        before = window(args.stock, *change)
        after = window(args.trial, *change)
        writer = csv.DictWriter(sys.stdout, before.keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows([before, after])
