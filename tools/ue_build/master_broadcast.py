"""Master the broadcast clips of a speech bank: presence/air EQ, a soft limiter and a true-peak ceiling.

Usage (Chatterbox venv has numpy and scipy):
  py -I master_broadcast.py --bank <in> --out <out> [--measure]

Team radio (manifest radio=true) is copied unchanged: its band-limited sound is deliberate. Clip length, file names and
the manifest are unchanged, so timings and subtitles stay valid. The bank's loudness spread is already tight
(docs/broadcast-mix.md); this only fills in the 3-8 kHz region that the synthesis leaves thin and keeps peaks under
the ceiling.
"""
from __future__ import annotations
import argparse, json, shutil, wave
from pathlib import Path
import numpy as np
from scipy import signal

SR = 48000
CEILING_DB = -3.0   # true peak
KNEE_DB = -9.0      # the soft limiter starts here


def shelf(fc, gain_db, q=.7071):
    a = 10 ** (gain_db / 40); w = 2 * np.pi * fc / SR; c, s = np.cos(w), np.sin(w); al = s / (2 * q)
    b = [a * ((a + 1) + (a - 1) * c + 2 * np.sqrt(a) * al), -2 * a * ((a - 1) + (a + 1) * c),
         a * ((a + 1) + (a - 1) * c - 2 * np.sqrt(a) * al)]
    d = [(a + 1) - (a - 1) * c + 2 * np.sqrt(a) * al, 2 * ((a - 1) - (a + 1) * c), (a + 1) - (a - 1) * c - 2 * np.sqrt(a) * al]
    return np.array(b) / d[0], np.array(d) / d[0]


def peaking(fc, gain_db, q):
    a = 10 ** (gain_db / 40); w = 2 * np.pi * fc / SR; al = np.sin(w) / (2 * q); c = np.cos(w)
    b = [1 + al * a, -2 * c, 1 - al * a]; d = [1 + al / a, -2 * c, 1 - al / a]
    return np.array(b) / d[0], np.array(d) / d[0]


FILTERS = [peaking(3200, 1.2, .9), peaking(5200, 1.5, .8), shelf(7000, 1.5)]


def master(x):
    y = x
    for b, a in FILTERS:
        y = signal.lfilter(b, a, y)
    # Soft limiter above the knee.
    k = 10 ** (KNEE_DB / 20); top = 10 ** (CEILING_DB / 20)
    over = np.abs(y) > k
    y = np.where(over, np.sign(y) * (k + (top - k) * np.tanh((np.abs(y) - k) / (top - k))), y)
    # True-peak ceiling by 4x oversampling.
    tp = np.abs(signal.resample_poly(y, 4, 1)).max()
    if tp > top:
        y = y * (top / tp)
    return y


def read(path):
    with wave.open(str(path)) as w:
        assert w.getframerate() == SR and w.getnchannels() == 1
        return np.frombuffer(w.readframes(w.getnframes()), np.int16).astype(np.float64) / 32768


def write(path, x):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes((np.clip(x, -1, 1) * 32767).round().astype(np.int16).tobytes())


def stats(x):
    X = np.abs(np.fft.rfft(x * np.hanning(len(x)))) ** 2; fr = np.fft.rfftfreq(len(x), 1 / SR)
    tp = np.abs(signal.resample_poly(x, 4, 1)).max()
    return dict(hf=X[fr >= 4000].sum() / X.sum(), rms=20 * np.log10(np.sqrt((x ** 2).mean()) + 1e-9), tp=20 * np.log10(tp + 1e-9))


def main():
    p = argparse.ArgumentParser(); p.add_argument("--bank", type=Path, required=True); p.add_argument("--out", type=Path, required=True)
    p.add_argument("--measure", action="store_true"); a = p.parse_args()
    manifest = json.loads((a.bank / "speech-manifest.json").read_text(encoding="utf-8"))
    a.out.mkdir(parents=True, exist_ok=True)
    before, after = [], []
    for e in manifest:
        src, dst = a.bank / e["file"], a.out / e["file"]
        if e["radio"]:
            shutil.copyfile(src, dst); continue
        x = read(src)
        if len(x) < SR // 20:
            shutil.copyfile(src, dst); continue
        y = master(x)
        before.append(stats(x)); after.append(stats(y))
        write(dst, y)
    shutil.copyfile(a.bank / "speech-manifest.json", a.out / "speech-manifest.json")
    for extra in a.bank.glob("*.json"):
        if extra.name != "speech-manifest.json":
            shutil.copyfile(extra, a.out / extra.name)
    def line(name, rows):
        hf = np.array([r["hf"] for r in rows]); rms = np.array([r["rms"] for r in rows]); tp = np.array([r["tp"] for r in rows])
        print(f"{name}: clips={len(rows)} hf>4k mean={hf.mean():.3f} rms mean={rms.mean():.1f} p5={np.percentile(rms,5):.1f} "
              f"p95={np.percentile(rms,95):.1f} truepeak max={tp.max():.2f} dBTP")
    line("before", before); line("after", after)


if __name__ == "__main__":
    main()
