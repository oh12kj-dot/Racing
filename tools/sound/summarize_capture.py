"""Summarize measured engine order windows in the six RPM and throttle bands."""

import argparse
import csv
from pathlib import Path

import numpy as np


def summarize(columns, limiter, max_range=None):
    order_keys = [key for key in columns if key.startswith("order_")]
    rpm = columns["recorded_rpm"]
    load = columns["load"]
    near = np.isfinite(rpm) if max_range is None else columns["range_m"] <= max_range
    for proportion in (0.35, 0.60, 0.85):
        center = round(limiter * proportion)
        band = near & (abs(rpm - center) <= limiter * 0.04)
        for label, throttle in (("load", load >= 0.8), ("lift", load <= 0.1)):
            selected = band & throttle
            count = np.count_nonzero(selected)
            if not count:
                yield [center, label, count, *("" for _ in range(3 + len(order_keys)))]
                continue
            orders = np.median([columns[key][selected] for key in order_keys], axis=1)
            strongest = np.argsort(-orders, kind="stable")[:5]
            top = " ".join(order_keys[index][6:-3] for index in strongest)
            centroid = np.median(columns["centroid_hz"][selected])
            irregularity = np.median(columns["below_firing_db"][selected])
            yield [center, label, count, round(centroid, 2), round(irregularity, 2), top, *np.round(orders, 2)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("orders", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--limiter-rpm", type=float, required=True)
    parser.add_argument("--max-range", type=float, help="Limit a fixed-view measurement to this distance in metres")
    args = parser.parse_args()
    if args.limiter_rpm <= 0 or (args.max_range is not None and args.max_range <= 0):
        parser.error("limiter and range must be positive")
    with args.orders.open(encoding="utf-8", newline="") as source:
        reader = csv.DictReader(source)
        keys = reader.fieldnames
        rows = list(reader)
    columns = {key: np.asarray([float(row[key]) for row in rows]) for key in keys}
    with args.output.open("w", encoding="utf-8", newline="") as destination:
        writer = csv.writer(destination)
        writer.writerow(["rpm_center", "load_class", "window_count", "median_centroid_hz",
                         "median_below_firing_db", "top_five_orders",
                         *(key for key in keys if key.startswith("order_"))])
        writer.writerows(summarize(columns, args.limiter_rpm, args.max_range))


if __name__ == "__main__":
    main()
