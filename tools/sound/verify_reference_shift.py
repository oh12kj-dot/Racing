"""Check tentative firing-frequency RPM across a visually identified gear change."""

import argparse
import csv

import numpy as np


def verify_shift(rows, before, after, old_ratio, new_ratio, speed_ratio, tolerance):
    def representative(interval):
        values = [float(row["candidate_rpm"]) for row in rows
                  if interval[0] <= float(row["audio_s"]) <= interval[1]
                  and float(row["candidate_margin_db"]) >= 2
                  and np.isfinite(float(row["candidate_rpm"]))]
        if len(values) < 3:
            raise ValueError("need at least three separated RPM candidates in each interval")
        median = np.median(values)
        spread = np.percentile(values, 90) - np.percentile(values, 10)
        if spread > median * tolerance:
            raise ValueError("RPM candidates vary too much in a shift interval")
        return float(median)

    rpm_before, rpm_after = representative(before), representative(after)
    expected = new_ratio / old_ratio * speed_ratio
    observed = rpm_after / rpm_before
    return rpm_before, rpm_after, expected, observed, abs(observed / expected - 1) <= tolerance


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rpm_csv")
    parser.add_argument("--before", nargs=2, type=float, required=True, metavar=("START", "END"))
    parser.add_argument("--after", nargs=2, type=float, required=True, metavar=("START", "END"))
    parser.add_argument("--ratios", nargs=2, type=float, required=True, metavar=("OLD", "NEW"))
    parser.add_argument("--speed-ratio", type=float, required=True, help="Vehicle speed after / before")
    parser.add_argument("--tolerance", type=float, required=True,
                        help="Relative uncertainty from the recording and displayed speed")
    args = parser.parse_args()
    if not 0 <= args.before[0] < args.before[1] < args.after[0] < args.after[1]:
        parser.error("before and after must be ordered, disjoint time intervals")
    if min(*args.ratios, args.speed_ratio) <= 0 or not 0 < args.tolerance < 1:
        parser.error("ratios must be positive and tolerance must be between zero and one")
    with open(args.rpm_csv, encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))
    try:
        before, after, expected, measured, matches = verify_shift(
            rows, args.before, args.after, *args.ratios, args.speed_ratio, args.tolerance)
    except ValueError as error:
        parser.exit(2, f"{error}\n")
    print(f"rpm_before={before:.1f} rpm_after={after:.1f} ratio_measured={measured:.5f} "
          f"ratio_expected={expected:.5f} shift_ratio_matches={str(matches).lower()}")
    if not matches:
        parser.exit(1)


if __name__ == "__main__":
    main()
