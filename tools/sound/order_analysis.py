"""Measure engine orders from a PCM capture and a synchronized RPM trajectory."""

import argparse
import csv
from pathlib import Path
import wave

import numpy as np


def read_pcm(path):
    """Read mono or stereo signed 16-bit PCM; preserve the microphone channels."""
    with wave.open(str(path), "rb") as source:
        if source.getsampwidth() != 2 or source.getnchannels() not in (1, 2):
            raise ValueError("expected 16-bit mono or stereo PCM")
        samples = np.frombuffer(source.readframes(source.getnframes()), dtype="<i2")
        return samples.reshape(-1, source.getnchannels()).astype(np.float64) / 32768, source.getframerate()


def read_capture_trace(path):
    """Decode UE's text output, including UTF-16 when a report contains Japanese."""
    content = path.read_bytes()
    encoding = "utf-16" if content.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    return content.decode(encoding)


def read_taps(path, car):
    """Read the version of the trace written by FRaceAudio capture."""
    lines = (line.split()[1:] for line in read_capture_trace(path).splitlines()
             if line.startswith("engine_tap "))
    rows = [dict(field.split("=", 1) for field in fields) for fields in lines]
    keys = ("audio_s", "rpm", "dop", "load", "gear", "cabin", "range", "recorded_rpm")
    selected = np.asarray([[float(row[key]) for key in keys] for row in rows if int(row["car"]) == car])
    if len(selected) < 2 or np.any(np.diff(selected[:, 0]) <= 0):
        raise ValueError(f"missing or nonmonotonic engine_tap for car {car}")
    return selected


def crank_cycles(rpm, rate):
    revolutions_per_sample = np.asarray(rpm, dtype=np.float64) / (60 * rate)
    if len(revolutions_per_sample) < 2 or np.any(revolutions_per_sample <= 0):
        raise ValueError("a positive RPM is required throughout the analysis window")
    increments = (revolutions_per_sample[:-1] + revolutions_per_sample[1:]) / 2
    return np.r_[0, np.cumsum(increments)]


def angular_spectrum(audio, rpm, rate, turns):
    angular_samples = 128
    cycles = crank_cycles(rpm, rate)
    if len(audio) != len(cycles) or cycles[-1] < turns:
        raise ValueError("the window must contain enough samples for the requested crank turns")
    first_angle = (cycles[-1] - turns) / 2
    angles = first_angle + np.arange(turns * angular_samples) / angular_samples
    resampled = np.column_stack([np.interp(angles, cycles, channel) for channel in audio.T])
    transform = np.fft.rfft(resampled * np.hanning(len(angles))[:, None], axis=0)
    return np.mean(np.abs(transform) ** 2, axis=1)


def order_metrics(power, cylinders, turns):
    orders = np.arange(1, 3 * cylinders + 1) / 2
    firing_index = cylinders - 1
    selected = power[np.rint(orders * turns).astype(int)]
    firing_power = selected[firing_index]
    if firing_power <= np.finfo(float).eps:
        raise ValueError("no firing-order energy")
    ratio = selected / firing_power
    dbr = 10 * np.log10(np.maximum(ratio, 1e-12))
    low_ratio_db = 10 * np.log10(max(float(np.sum(ratio[:firing_index])), 1e-12))
    return orders, dbr, low_ratio_db


def order_spectrum(audio, rpm, rate, cylinders, turns=8):
    """Resample to crank angle and compare .5 orders to the firing order."""
    if turns < 2 or turns % 2 or not 1 <= cylinders <= 42:
        raise ValueError("unsupported cylinder count or analysis window")
    return order_metrics(angular_spectrum(audio, rpm, rate, turns), cylinders, turns)


def time_spectrum(audio, rate):
    centered = audio - np.mean(audio, axis=0)
    spectrum = np.fft.rfft(centered * np.hanning(len(audio))[:, None], axis=0)
    magnitudes = np.sqrt(np.mean(np.abs(spectrum) ** 2, axis=1))
    return np.fft.rfftfreq(len(audio), 1 / rate), magnitudes


def centroid_hz(audio, rate):
    frequencies, magnitudes = time_spectrum(audio, rate)
    keep = (frequencies >= 100) & (frequencies <= 12000)
    weight = np.sum(magnitudes[keep])
    return float(frequencies[keep] @ magnitudes[keep] / weight) if weight else np.nan


def peak_near(frequencies, magnitudes, expected, tolerance=0.08):
    """Quadratic interpolation of the strongest peak within the search band."""
    candidates = np.flatnonzero(np.abs(frequencies / expected - 1) <= tolerance)
    candidates = candidates[(candidates > 0) & (candidates + 1 < len(frequencies))]
    if len(candidates) == 0:
        return np.nan
    index = candidates[np.argmax(magnitudes[candidates])]
    left, center, right = np.log(np.maximum(magnitudes[index - 1:index + 2], 1e-20))
    curvature = left + right - 2 * center
    if curvature >= 0 or center < max(left, right):
        return np.nan
    offset = np.clip((left - right) / (2 * curvature), -0.5, 0.5)
    return float(frequencies[index] + offset * (frequencies[1] - frequencies[0]))


def candidate_reference_rpm(audio, rate, cylinders, rpm_min, rpm_max):
    """Return an unverified RPM candidate and a margin against competing peaks.

    The margin measures separation in this window, not verification against the
    car. Match the resulting trace to telemetry or visible gear/RPM evidence.
    """
    frequencies, magnitudes = time_spectrum(audio, rate)
    step = frequencies[1]
    low, high = np.array([rpm_min, rpm_max]) * cylinders / 120
    candidates = frequencies[(frequencies >= low) & (frequencies <= high)]
    if len(candidates) == 0 or not np.any(magnitudes > 0):
        return np.nan, np.nan
    harmonics = np.arange(1, 5)
    levels = np.interp(candidates[:, None] * harmonics, frequencies, magnitudes, right=0)
    # Reward a firing peak supported by its harmonics, while preferring the
    # fundamental over an overtone with no evidence at its own harmonics.
    scores = levels @ np.array([1.0, 0.65, 0.42, 0.24])
    best = int(np.argmax(scores))
    nearest = peak_near(frequencies, magnitudes, candidates[best],
                        tolerance=1.4 * step / candidates[best])
    disjoint = np.abs(candidates - candidates[best]) > max(3 * step, candidates[best] * 0.06)
    alternative = np.max(scores[disjoint], initial=0)
    margin = 20 * np.log10(max(scores[best], 1e-20) / max(alternative, 1e-20))
    estimate = nearest * 120 / cylinders
    return (estimate if rpm_min <= estimate <= rpm_max else np.nan), float(margin)


def analyze_capture(audio, rate, taps, cylinders, window_s=0.25, hop_s=0.05,
                    max_range=None, end_s=None):
    window = int(window_s * rate)
    timeline = taps[:, 0]
    last = len(audio) if end_s is None else min(len(audio), round(end_s * rate))
    for start in range(0, last - window + 1, int(hop_s * rate)):
        times = (start + np.arange(window)) / rate
        if times[0] < timeline[0] or times[-1] > timeline[-1]:
            continue
        before = np.searchsorted(timeline, times[0], side="right") - 1
        after = np.searchsorted(timeline, times[-1], side="left")
        if np.any(np.diff(timeline[before:after + 1]) > 0.015):
            continue
        middle = len(times) // 2
        nearest = before + np.argmin(np.abs(timeline[before:after + 1] - times[middle]))
        _, _, _, load, gear, cabin, distance, _ = taps[nearest]
        if max_range is not None and distance > max_range:
            continue
        sample_rpm = np.interp(times, timeline, taps[:, 1])
        dop = np.interp(times, timeline, taps[:, 2])
        if np.any(sample_rpm <= 0) or np.any(dop <= 0):
            continue
        sample_audio = audio[start:start + window]
        try:
            turns = 8
            spectrum = angular_spectrum(sample_audio, sample_rpm * dop, rate, turns)
            _, orders, irregularity = order_metrics(spectrum, cylinders, turns)
        except ValueError:
            continue
        firing_order = cylinders / 2
        order_axis = np.arange(len(spectrum)) / turns
        measured = peak_near(order_axis, np.sqrt(spectrum), firing_order,
                             tolerance=max(0.08, 1 / (turns * firing_order)))
        observed = measured * sample_rpm[middle] / 60
        recorded = np.interp(times[middle], timeline, taps[:, 7])
        recorded_error = 100 * (observed / (recorded * cylinders / 120) - 1) if recorded > 0 else np.nan
        yield (times[middle], sample_rpm[middle], recorded, load, gear, cabin, distance,
               centroid_hz(sample_audio, rate), irregularity, observed,
               100 * (measured / firing_order - 1), recorded_error, *orders)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wav", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cylinders", type=int, required=True)
    parser.add_argument("--trace", type=Path)
    parser.add_argument("--car", type=int)
    parser.add_argument("--rpm-min", type=float, default=800)
    parser.add_argument("--rpm-max", type=float, default=8000)
    parser.add_argument("--max-range", type=float, help="Ignore capture windows farther than this distance in metres")
    parser.add_argument("--end-s", type=float, help="Limit capture measurements to this end time in seconds")
    args = parser.parse_args()
    if (args.trace is None) != (args.car is None):
        parser.error("--trace and --car must be supplied together")
    if not 1 <= args.cylinders <= 42 or not 0 < args.rpm_min < args.rpm_max:
        parser.error("cylinders must be 1–42 and RPM limits must be positive and increasing")
    if args.max_range is not None and (args.trace is None or args.max_range <= 0):
        parser.error("--max-range requires a capture trace and a positive distance")
    if args.end_s is not None and (args.trace is None or args.end_s <= 0):
        parser.error("--end-s requires a capture trace and a positive time")
    audio, rate = read_pcm(args.wav)
    with args.output.open("w", encoding="utf-8", newline="") as destination:
        writer = csv.writer(destination)
        if args.trace:
            writer.writerow(["audio_s", "rpm", "recorded_rpm", "load", "gear", "cabin", "range_m", "centroid_hz",
                             "below_firing_db", "pitch_hz", "pitch_error_pct", "recorded_pitch_error_pct",
                             *(f"order_{i / 2:g}_db" for i in range(1, 3 * args.cylinders + 1))])
            writer.writerows(analyze_capture(audio, rate, read_taps(args.trace, args.car), args.cylinders,
                                            max_range=args.max_range, end_s=args.end_s))
        else:
            writer.writerow(["audio_s", "candidate_rpm", "candidate_margin_db", "centroid_hz"])
            size, hop = rate // 4, rate // 20
            for start in range(0, len(audio) - size + 1, hop):
                block = audio[start:start + size]
                estimate, margin = candidate_reference_rpm(block, rate, args.cylinders, args.rpm_min, args.rpm_max)
                writer.writerow(((start + size / 2) / rate, estimate, margin, centroid_hz(block, rate)))


if __name__ == "__main__":
    main()
