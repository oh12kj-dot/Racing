"""K-weighted 400 ms windows and four-times interpolated peak for 48 kHz PCM."""

import argparse
from pathlib import Path

import numpy as np

from order_analysis import read_pcm, read_taps


# BS.1770 K-weighting coefficients at 48 kHz, in ascending delay order.
K_STAGES = (
    ((1.53512485958697, -2.69169618940638, 1.19839281085285),
     (1.0, -1.69065929318241, 0.73248077421585)),
    ((1.0, -2.0, 1.0), (1.0, -1.99004745483398, 0.99007225036621)),
)


def k_weight(audio, rate):
    """Filter mono or stereo audio, starting from zero filter state."""
    if rate != 48000:
        raise ValueError("K weighting coefficients require 48000 Hz input")
    # At 48 kHz both stages' impulse responses decay below -160 dB in 0.1 s.
    padding = rate // 10
    block_size = 32768
    fft_size = 65536
    delay = np.exp(-2j * np.pi * np.arange(fft_size // 2 + 1) / fft_size)
    response = np.ones_like(delay)
    for numerator, denominator in K_STAGES:
        response *= np.polynomial.polynomial.polyval(delay, numerator)
        response /= np.polynomial.polynomial.polyval(delay, denominator)
    padded = np.pad(audio, ((padding, 0), (0, 0)))
    filtered = np.empty_like(audio, dtype=np.float64)
    for start in range(0, len(audio), block_size):
        count = min(block_size, len(audio) - start)
        samples = padded[start:start + padding + count]
        spectrum = np.fft.rfft(samples, n=fft_size, axis=0)
        result = np.fft.irfft(spectrum * response[:, None], n=fft_size, axis=0)
        filtered[start:start + count] = result[padding:padding + count]
    return filtered


def loudness_blocks(audio, rate):
    """Return centers and K-weighted mean square in 400 ms blocks, 100 ms apart."""
    window, hop = rate * 4 // 10, rate // 10
    starts = np.arange(0, len(audio) - window + 1, hop)
    weighted = k_weight(audio, rate)
    integral = np.r_[0, np.cumsum(np.sum(weighted**2, axis=1))]
    return (starts + window / 2) / rate, (integral[starts + window] - integral[starts]) / window


def loudness_lufs(energy):
    levels = np.full(np.shape(energy), -np.inf, dtype=np.float64)
    positive = np.asarray(energy) > 0
    levels[positive] = -0.691 + 10 * np.log10(np.asarray(energy)[positive])
    return levels


def integrated_lufs(audio, rate):
    """Gate 400 ms blocks at -70 LUFS and at 10 LU below their mean."""
    _, power = loudness_blocks(audio, rate)
    absolute = power[loudness_lufs(power) >= -70]
    if not len(absolute):
        return -np.inf
    retained = absolute[absolute >= np.mean(absolute) / 10]
    return float(loudness_lufs(np.mean(retained)))


def true_peak_dbtp(audio):
    """Estimate the PCM true peak by 4× band-limited interpolation."""
    half_width = 32
    taps = np.arange(-half_width, half_width + 1)
    peak = np.max(np.abs(audio), initial=0.0)
    for phase in (0.25, 0.5, 0.75):
        offset = taps - phase
        weights = np.sinc(offset) * np.sinc(offset / (half_width + 1))
        weights /= np.sum(weights)
        for channel in audio.T:
            if not len(channel):
                continue
            reconstructed = np.convolve(channel, weights, mode="full")
            peak = max(peak, np.max(np.abs(reconstructed[half_width:half_width + len(channel)])))
    return float(20 * np.log10(peak)) if peak else -np.inf


def load_loudness(audio, rate, taps, limiter, max_range=None):
    """Measure full 400 ms blocks within one RPM band and throttle state."""
    centers, energy = loudness_blocks(audio, rate)
    levels = loudness_lufs(energy)
    times = taps[:, 0]
    rows = []
    for center in (limiter * 0.35, limiter * 0.60, limiter * 0.85):
        levels_by_load = [[], []]
        for time, level in zip(centers, levels):
            lo = np.searchsorted(times, time - 0.2, side="right") - 1
            hi = np.searchsorted(times, time + 0.2, side="left")
            if lo < 0 or hi >= len(times) or not np.isfinite(level):
                continue
            window = taps[lo:hi + 1]
            if np.any(np.diff(window[:, 0]) > 0.015):
                continue
            if np.any(abs(window[:, 7] - center) > limiter * 0.04):
                continue
            if max_range is not None and np.any(window[:, 6] > max_range):
                continue
            if np.all(window[:, 3] >= 0.8):
                levels_by_load[0].append(level)
            if np.all(window[:, 3] <= 0.1):
                levels_by_load[1].append(level)
        take, lift = levels_by_load
        difference = np.median(take) - np.median(lift) if take and lift else np.nan
        rows.append((center, len(take), len(lift), difference))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wav", type=Path)
    parser.add_argument("--trace", type=Path)
    parser.add_argument("--car", type=int)
    parser.add_argument("--limiter-rpm", type=float)
    parser.add_argument("--max-range", type=float)
    args = parser.parse_args()
    matched = (args.trace, args.car, args.limiter_rpm)
    if any(value is not None for value in matched) and any(value is None for value in matched):
        parser.error("specify --trace, --car, and --limiter-rpm together")
    if args.limiter_rpm is not None and args.limiter_rpm <= 0:
        parser.error("--limiter-rpm must be positive")
    if args.max_range is not None and (args.trace is None or args.max_range <= 0):
        parser.error("--max-range requires a capture trace and positive distance")
    audio, rate = read_pcm(args.wav)
    clipped = np.count_nonzero((audio == -1) | (audio == 32767 / 32768))
    print(f"integrated_lufs={integrated_lufs(audio, rate):.2f}")
    print(f"true_peak_dbtp={true_peak_dbtp(audio):.2f}")
    print(f"full_scale_samples={clipped}")
    if args.trace is not None:
        taps = read_taps(args.trace, args.car)
        for rpm, load, lift, delta in load_loudness(audio, rate, taps, args.limiter_rpm, args.max_range):
            print(f"rpm={rpm:.0f} load_blocks={load} lift_blocks={lift} load_minus_lift_lu={delta:.2f}")


if __name__ == "__main__":
    main()
