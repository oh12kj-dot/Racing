"""Records the sound of S1 and S4, and cuts out only what differs from a base version.
  py -X utf8 tools/check/listen.py PKG OUT [--base PKG] [--seconds 60] [--cases S1,S4]
OUT/<case>/new.wav is the whole mix, voice.txt what was said. With --base also old.wav, and pair_1.wav ...: 12 s of the base,
half a second of silence, the same 12 s of the new one, at the places that differ most. Nothing is played and nothing drawn.
Exit code 0: the same samples as the base (or no base); 3: different, listen to the pairs; 1: a recording failed.
A Development package keeps a fixed step (-benchmark -fps=60), so two recordings of one version are the same.
"""
import argparse
import shutil
import subprocess
import sys
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/diagnostics/course_vfx"))
import scenes  # noqa: E402

CLIP, GAP, PAIRS = 12, .5, 5


def record(pkg, d, case, seconds):
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    exe = next(pkg.glob("RaceSpectator/Binaries/Win64/RaceSpectator*.exe"))
    opts = [o for o in scenes.BASE if o != "-SimAppAudioSilentDeviceCheck"]
    scenes.bench.room()
    subprocess.run([str(exe), "RaceSpectator", f"-UserDir={d / 'user'}", "-nullrhi", "-nosound", "-unattended", "-NoSplash", "-benchmark", "-fps=60", *opts,
                    *scenes.CLASS[case], f"-SimAppPreroll={seconds + 15}", f"-SimAppAudioCapture={d / 'mix.wav'}", f"-SimAppAudioCaptureSeconds={seconds}",
                    f"-SimAppVoiceCastReport={d / 'voice.txt'}", f"-SimAppScript=waitplay:{seconds + 5};quit"], cwd=exe.parent, timeout=900)
    return d / "mix.wav"


def load(p):
    with wave.open(str(p)) as w:
        return w.getframerate(), np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").reshape(-1, w.getnchannels())


def save(p, rate, x):
    with wave.open(str(p), "wb") as w:
        w.setnchannels(x.shape[1])
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(x.astype("<i2").tobytes())


def pairs(old, new, out):
    """(largest difference as part of full scale, clips written)"""
    rate, a = load(old)
    _, b = load(new)
    n = min(len(a), len(b))
    d = np.abs(a[:n].astype(int) - b[:n]).max(1)
    if len(a) == len(b) and not d.any():
        return 0.0, 0
    sec = np.array([np.sqrt(np.mean(d[i:i + rate].astype(float) ** 2)) for i in range(0, n, rate)])
    done, gap = 0, np.zeros((int(GAP * rate), a.shape[1]))
    while done < PAIRS and sec.max() > 0:
        i = int(sec.argmax())
        s = max(0, min(i - CLIP // 2, n // rate - CLIP)) * rate
        done += 1
        save(out / f"pair_{done}_{s // rate:03d}s.wav", rate, np.concatenate([a[s:s + CLIP * rate], gap, b[s:s + CLIP * rate]]))
        sec[max(0, i - CLIP):i + CLIP] = 0
    return float(d.max()) / 32768, done


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pkg", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--base", type=Path)
    ap.add_argument("--seconds", type=int, default=60)
    ap.add_argument("--cases", default="S1,S4")
    o = ap.parse_args()
    jobs = [(o.pkg, "new", c) for c in o.cases.split(",")] + ([(o.base, "old", c) for c in o.cases.split(",")] if o.base else [])
    with ThreadPoolExecutor(4) as pool:
        got = dict(zip([(k, c) for _, k, c in jobs], pool.map(lambda j: record(j[0].resolve(), o.out.resolve() / j[2] / f"{j[1]}-run", j[2], o.seconds), jobs)))
    code = 0
    for (kind, case), wav in got.items():
        if not wav.exists():
            print(f"{case} {kind}: no recording")
            return 1
        d = o.out.resolve() / case
        shutil.copy2(wav, d / f"{kind}.wav")
        shutil.copy2(wav.with_name("voice.txt"), d / f"{kind}-voice.txt") if wav.with_name("voice.txt").exists() else None
    for case in o.cases.split(",") if o.base else []:
        d = o.out.resolve() / case
        most, n = pairs(d / "old.wav", d / "new.wav", d)
        said = [(d / f"{k}-voice.txt").read_bytes() if (d / f"{k}-voice.txt").exists() else b"" for k in ("old", "new")]
        print(f"{case}: {'the same samples' if not n else f'largest difference {most:.1%} of full scale, {n} pairs to listen to'}; "
              f"{'the same words' if said[0] == said[1] else 'DIFFERENT words: compare the voice.txt files'}")
        code = 3 if n or said[0] != said[1] else code
    return code


if __name__ == "__main__":
    sys.exit(main())
