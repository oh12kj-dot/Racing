"""Find a contiguous simulation take that fits a reference RPM and load trace.

Supply CSV columns audio_s,rpm,load,gear for the reference take. Trim the CSV
to a single, manually checked maneuver and use timestamps relative to the WAV.
This tool reports a candidate timestamp. It never stretches or retunes audio.
"""

import argparse
import csv
from pathlib import Path

import numpy as np

from listening_pack import alternating_pair, read_segment, write_pcm
from order_analysis import read_taps


def match_take(reference, taps, cabin, allow_gear_difference=False):
    """Match every reference point using nearby tap samples from a single take."""
    if len(reference) < 2 or not np.isfinite(reference).all():
        raise ValueError("reference needs at least two finite telemetry rows")
    time, rpm, load, gear = reference.T
    if np.any(np.diff(time) <= 0) or np.any(rpm <= 0) or np.any((load < 0) | (load > 1)):
        raise ValueError("invalid reference RPM, load, or timeline")
    if np.any(gear < 1) or np.any(gear != np.floor(gear)):
        raise ValueError("reference must have a positive integer gear")

    timeline = taps[:, 0]
    starts = timeline[timeline <= timeline[-1] - (time[-1] - time[0])]
    query = starts[:, None] + time - time[0]
    right = np.searchsorted(timeline, query)
    right = np.minimum(right, len(timeline) - 1)
    left = np.maximum(right - 1, 0)
    nearest = np.where(query - timeline[left] < timeline[right] - query, left, right)
    samples = taps[nearest]
    rpm_error = np.abs(samples[:, :, 7] / rpm - 1)
    load_error = np.abs(samples[:, :, 3] - load)
    valid = (
        (np.abs(samples[:, :, 0] - query) <= 0.015)
        & (rpm_error <= 0.04)
        & (load_error <= 0.12)
        & ((samples[:, :, 5] >= 0.5) == cabin)
    )
    if not allow_gear_difference:
        valid &= samples[:, :, 4] == gear

    # A cut or seek can leave a hole between two otherwise good reference points.
    gaps = np.r_[0, np.cumsum(np.diff(timeline) > 0.015)]
    continuous = gaps[right[:, -1]] == gaps[left[:, 0]]
    average_error = np.mean(rpm_error / 0.04 + load_error / 0.12, axis=1)
    eligible = np.flatnonzero(np.all(valid, axis=1) & continuous)
    if len(eligible) == 0:
        return None
    i = eligible[np.argmin(average_error[eligible])]
    return starts[i], 100 * np.max(rpm_error[i]), np.max(load_error[i]), samples[i, :, 4]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--car", type=int, required=True)
    parser.add_argument("--view", choices=("cabin", "exterior"), required=True)
    parser.add_argument("--allow-gear-difference", action="store_true")
    parser.add_argument("--listen", nargs=3, type=Path,
                        metavar=("REFERENCE_WAV", "CAPTURE_WAV", "OUTPUT_WAV"))
    args = parser.parse_args()
    with args.reference.open(newline="", encoding="utf-8-sig") as source:
        reference = np.asarray([
            [float(row[field]) for field in ("audio_s", "rpm", "load", "gear")]
            for row in csv.DictReader(source)
        ])
    result = match_take(reference, read_taps(args.trace, args.car),
                        args.view == "cabin", args.allow_gear_difference)
    if result is None:
        parser.exit(1, "No contiguous take met the RPM, load and gear constraints.\n")
    start, rpm_pct, load, gears = result
    print(f"start_s={start:.3f} max_rpm_error_pct={rpm_pct:.2f} "
          f"max_load_error={load:.3f} gears={','.join(str(int(g)) for g in np.unique(gears))}")
    if args.listen:
        real, capture, output = args.listen
        if output.exists():
            parser.error(f"output already exists: {output}")
        duration = reference[-1, 0] - reference[0, 0]
        pair = alternating_pair(
            read_segment(Path.cwd(), {"wav": real, "start_s": reference[0, 0]}, duration),
            read_segment(Path.cwd(), {"wav": capture, "start_s": start}, duration),
        )
        output.parent.mkdir(parents=True, exist_ok=True)
        write_pcm(output, pair)


if __name__ == "__main__":
    main()
