"""Measure fixed-camera pass-by timing and Doppler from an app capture."""

import argparse
import csv
from pathlib import Path

import numpy as np

from dynamics import loudness_blocks, loudness_lufs
from order_analysis import read_capture_trace, read_pcm


def pass_windows(times, ranges):
    """Use complete visits inside 60 m with at least 10 m clearance."""
    near = np.flatnonzero(ranges <= 60)
    for run in np.split(near, np.flatnonzero(np.diff(near) > 1) + 1):
        if not len(run) or run[0] == 0 or run[-1] == len(ranges) - 1:
            continue
        closest = run[np.argmin(ranges[run])]
        if ranges[closest] < 10 or times[run[-1]] - times[run[0]] < 0.3:
            continue
        yield run, closest


def doppler_comparison(times, ranges, samples, order_times, audio_ratio):
    step = 0.1
    radial = (np.interp(samples + step, times, ranges) - np.interp(samples - step, times, ranges)) / (2 * step)
    theory = 343 / (343 + radial)
    if samples[0] < order_times[0] or samples[-1] > order_times[-1]:
        return np.nan, np.nan
    observed = np.interp(samples, order_times, audio_ratio)
    return theory[0] / theory[1], observed[0] / observed[1]


def envelope(audio, rate, start, stop):
    margin = 3
    first = max(0, round((start - margin) * rate))
    last = min(len(audio), round((stop + margin) * rate))
    time, power = loudness_blocks(audio[first:last], rate)
    time += first / rate
    levels = loudness_lufs(power)
    near = np.flatnonzero((time >= start) & (time <= stop))
    if not len(near):
        return np.nan, np.nan
    peak = near[np.argmax(levels[near])]
    if not np.isfinite(levels[peak]):
        return np.nan, np.nan
    below = levels < levels[peak] - 10
    attack = np.flatnonzero(below[:peak])
    decay = np.flatnonzero(below[peak:])
    rise = time[peak] - time[attack[-1]] if len(attack) else np.nan
    fall = time[peak + decay[0]] - time[peak] if len(decay) else np.nan
    return rise, fall


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine_wav", type=Path)
    parser.add_argument("orders", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--trace", type=Path, required=True)
    parser.add_argument("--car", type=int, required=True)
    parser.add_argument("--cylinders", type=int, required=True)
    args = parser.parse_args()
    audio, rate = read_pcm(args.engine_wav)
    fields = ("audio_s", "range", "dop")
    records = (dict(item.split("=", 1) for item in line.split()[1:])
               for line in read_capture_trace(args.trace).splitlines() if line.startswith("engine_tap "))
    taps = np.asarray([[float(row[key]) for key in fields] for row in records if int(row["car"]) == args.car])
    if len(taps) < 2:
        parser.error("no fixed-camera tap sequence found")
    times, ranges, applied_doppler = taps.T
    with args.orders.open(newline="", encoding="utf-8") as source:
        items = list(csv.DictReader(source))
    order_data = np.asarray([[float(row[key]) for key in ("audio_s", "pitch_hz", "recorded_rpm")] for row in items])
    if len(order_data) < 2:
        parser.error("no measured firing pitches found")
    order_times, pitch, rpm = order_data.T
    # order_analysis removes the applied Doppler. Restore the apparent pitch
    # and divide by the undopplered firing frequency of the recorded RPM.
    ratio = np.full_like(rpm, np.nan)
    np.divide(pitch * np.interp(order_times, times, applied_doppler),
              rpm * args.cylinders / 120, out=ratio, where=rpm > 0)
    with args.output.open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(["near_start_s", "closest_s", "near_end_s", "closest_m", "rise_s", "fall_s",
                         "doppler_ratio_expected", "doppler_ratio_measured", "doppler_error_pct"])
        for run, closest in pass_windows(times, ranges):
            start, stop = times[run[[0, -1]]]
            points = times[run[[len(run) // 5, len(run) * 4 // 5]]]
            rise, fall = envelope(audio, rate, start, stop)
            expected, observed = doppler_comparison(times, ranges, points, order_times, ratio)
            writer.writerow([start, times[closest], stop, ranges[closest], rise, fall,
                             expected, observed, 100 * (observed / expected - 1)])


if __name__ == "__main__":
    main()
