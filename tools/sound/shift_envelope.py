"""Measure engine-envelope cuts and blips around annotated shift times."""

import argparse
import csv
from pathlib import Path

import numpy as np

from dynamics import k_weight
from order_analysis import read_capture_trace, read_pcm


def duration_ms(levels, direction):
    """Return the length of a resolved excursion in 10 ms energy blocks.

    The event is at index 50. Require the excursion to return to its local
    baseline before the search boundary, so a sustained throttle change is
    not reported as a shift effect.
    """
    before = np.median(levels[:25])
    after = np.median(levels[-25:])
    if direction == "up":
        active = levels < min(before, after) - 4
    else:
        active = levels > max(before, after) + 3
    candidates = np.flatnonzero(active[42:68]) + 42
    if not len(candidates):
        return None
    pivot = candidates[np.argmin(abs(candidates - 50))]
    left = np.flatnonzero(~active[:pivot])
    right = np.flatnonzero(~active[pivot + 1:]) + pivot + 1
    if not len(left) or not len(right) or left[-1] < 25 or right[0] > 75:
        return None
    frames = right[0] - left[-1] - 1
    return 10 * frames if frames >= 2 else None


def analyze_shift(audio, rate, time, direction):
    start = round((time - 0.5) * rate)
    stop = start + rate
    if start < 0 or stop > len(audio):
        return None
    weighted = k_weight(audio[start:stop], rate)
    blocks = weighted.reshape(100, rate // 100, audio.shape[1])
    rms = np.sqrt(np.mean(np.sum(blocks**2, axis=2), axis=1))
    levels = 20 * np.log10(np.maximum(rms, 1e-10))
    return duration_ms(levels, direction)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine_wav", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--trace", type=Path, required=True)
    parser.add_argument("--car", type=int, required=True)
    parser.add_argument("--max-range", type=float)
    args = parser.parse_args()
    audio, rate = read_pcm(args.engine_wav)
    with args.output.open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(["audio_s", "direction", "gear_from", "gear_to", "duration_ms", "result"])
        for line in read_capture_trace(args.trace).splitlines():
            if not line.startswith("shift "):
                continue
            shift = dict(item.split("=", 1) for item in line.split()[1:])
            if int(shift["car"]) != args.car:
                continue
            if args.max_range is not None and float(shift["dist"]) > args.max_range:
                continue
            duration = analyze_shift(audio, rate, float(shift["audio_s"]), shift["dir"])
            writer.writerow([shift["audio_s"], shift["dir"], shift["from"], shift["to"],
                             duration, "resolved" if duration is not None else "unresolved"])


if __name__ == "__main__":
    main()
