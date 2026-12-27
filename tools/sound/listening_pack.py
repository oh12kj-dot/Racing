"""Assemble a local blind listening pack from manually verified 48 kHz segments.

The JSON manifest maps "cabin" and "track" to takes named "35", "60", "85",
and "full". Each short take maps "reference", "before", and "after" to
objects with "wav" and "start_s". Full takes have only "before" and "after".
Relative WAV paths resolve against the manifest. Reference segments must
already be cleared for use in the local comparison.
"""

import argparse
import json
from pathlib import Path
from random import SystemRandom
from tempfile import TemporaryDirectory
import wave

import numpy as np

from dynamics import integrated_lufs, true_peak_dbtp
from order_analysis import read_pcm


RATE = 48000
TARGET_LUFS = -23


def prepare_clip(audio, normalize):
    """Apply a short edge fade and gain-match without changing the dynamics."""
    result = audio.copy()
    if normalize:
        fade = np.linspace(0, 1, RATE // 100)[:, None]
        result[:len(fade)] *= fade
        result[-len(fade):] *= fade[::-1]
        original_level = integrated_lufs(result, RATE)
        if not np.isfinite(original_level):
            raise ValueError("cannot normalize a silent listening segment")
        result *= 10 ** ((TARGET_LUFS - original_level) / 20)
        final_level = integrated_lufs(result, RATE)
        peak = true_peak_dbtp(result)
        if abs(final_level - TARGET_LUFS) > 0.1 or peak > -1:
            raise ValueError(f"choose a segment that can meet {TARGET_LUFS} LUFS and -1 dBTP using gain only")
    return result


def read_segment(base, take, seconds):
    audio, rate = read_pcm(base / take["wav"])
    start = round(take["start_s"] * RATE)
    end = start + round(seconds * RATE)
    if rate != RATE or start < 0 or end > len(audio):
        raise ValueError(f"invalid {seconds:g}s segment in {take['wav']}")
    return audio[start:end]


def write_pcm(path, audio):
    with wave.open(str(path), "wb") as destination:
        destination.setparams((audio.shape[1], 2, RATE, 0, "NONE", "not compressed"))
        samples = np.clip(np.rint(audio * 32768), -32768, 32767)
        destination.writeframes(samples.astype("<i2").tobytes())


def alternating_pair(reference, candidate):
    """Join two level-matched takes in real/simulation/real/simulation order."""
    clips = [prepare_clip(take, normalize=True) for take in (reference, candidate)]
    stereo = [np.repeat(take, 2, axis=1) if take.shape[1] == 1 else take for take in clips]
    gap = np.zeros((RATE // 3, 2))
    real, simulated = stereo
    return np.concatenate((real, gap, simulated, gap, real, gap, simulated))


def make_pack(manifest, output, seconds):
    if output.exists():
        raise FileExistsError(output)
    plan = json.loads(manifest.read_text(encoding="utf-8-sig"))
    if set(plan) != {"cabin", "track"}:
        raise ValueError("the manifest must supply cabin and track groups")
    random = SystemRandom()
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=output.parent) as temporary:
        staging = Path(temporary) / "listen"
        staging.mkdir()
        key = []
        for perspective, views in plan.items():
            if set(views) != {"35", "60", "85", "full"}:
                raise ValueError(f"{perspective} requires 35, 60, 85, and full")
            for band in ("35", "60", "85"):
                roles = ["reference", "before", "after"]
                takes = views[band]
                if set(takes) != set(roles):
                    raise ValueError(f"{perspective} {band} requires one segment per role")
                random.shuffle(roles)
                for letter, role in zip("ABC", roles):
                    filename = f"{perspective}_{band}_{letter}.wav"
                    audio = read_segment(manifest.parent, takes[role], seconds)
                    write_pcm(staging / filename, prepare_clip(audio, normalize=True))
                    key.append(f"{filename}\t{role}")
            for role in ("before", "after"):
                continuous = read_segment(manifest.parent, views["full"][role], 60)
                write_pcm(staging / f"{perspective}_full_{role}.wav", continuous)
        (staging / "key.txt").write_text("\n".join(key) + "\n", encoding="utf-8")
        staging.rename(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seconds", type=float, default=5)
    args = parser.parse_args()
    if not 4 <= args.seconds <= 6:
        parser.error("short takes must be 4–6 seconds")
    make_pack(args.manifest.resolve(), args.output.resolve(), args.seconds)


if __name__ == "__main__":
    main()
