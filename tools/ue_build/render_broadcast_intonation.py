"""Re-voice the broadcast clips of a Kokoro speech bank with Chatterbox for livelier delivery.

Team radio is copied unchanged. File names, clip count and manifest layout stay the same, so the game and the
packager need no change. Every line is checked (transcript and duration against the Kokoro take) and retried;
a line that never passes keeps its Kokoro audio and is listed in intonation-report.json.

Build tools (not shipped): Python 3.12, chatterbox-tts, torch with CUDA, transformers, FFmpeg.
Chatterbox is MIT licensed; its output carries Resemble AI's inaudible Perth watermark.

  python render_broadcast_intonation.py --bank <kokoro bank> --out <new folder> [--only file,file] [--limit N]
"""
from __future__ import annotations
import argparse
import difflib
import hashlib
import json
import re
import shutil
import sys
import time
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver_bios  # noqa: E402
import render_race_speech as base  # noqa: E402  (NumPy only at import)

RATE = base.RATE
# (exaggeration, cfg_weight) per delivery: the "other voice, strong" listening sample the user chose.
DELIVERY = {"calm": (.5, .5), "up": (.8, .4), "hot": (1.3, .3)}
HOT = {"RaceGreen", "RaceGreenWet", "LeadChange", "LeadChangeHot", "RaceFinish", "RaceFinishClose", "RaceFinishHot",
       "CastSpin", "CastMoment", "CastOffTrack", "CastContact", "CastPass", "CastPassFront", "CastPassFrontHot",
       "CastFinalLapClose", "CastFinalLapHot", "CastWinner", "CastLaunchGain", "CastBattleHot", "CastPressureHot", "CastGapDownHot", *base.OPENING_NAMES}
UP = {"CastPitEntry", "CastLeadPressure", "CastPackBattle", "CastClosing", "CastFinalLap", "CastFastestLap",
      "CastOffTrackMinor", "CastSlowCar", "CastRetiredGravel", "CastRetired", "CastBackUnderway", "CastUpInto",
      "CastAskBattle", "CastAskLate", "CastOnAirBattle", "CastLeadPit", "CastYellow", "CastGridPair"}
ATTEMPTS = 6
# The female presenter is delivered a little stronger than the male one (listening choice "+0.3", 2026-12-19).
FEMALE_EXAGGERATION, FEMALE_CFG = .3, -.05
MIN_SIMILARITY = .8
# Spellings the recognizer uses for a correctly said name.
SOUNDS_LIKE = {"Byrne.": "burn", "Ireland.": "island"}
DURATION_RANGE = (.6, 1.75)


def longest_s(entry: dict) -> float | None:
    """Absolute length limits of the backstory parts (docs/driver-backstories.md 2.4); the game drops longer ones."""
    if "bio_pool" in entry:
        return driver_bios.MAX_PRESENTER_S
    if "bio_note_kind" in entry:
        return driver_bios.MAX_ANALYST_S
    if entry.get("cue") == base.CUE_NAMES.index("CastBio"):
        return driver_bios.MAX_LEAD_S
    return None


def delivery_of(entry: dict, line: dict) -> str:
    if "callout_number" in entry or "callout_surname" in entry:
        return "up"
    if "cast_slot" in entry or "bio_pool" in entry or "bio_note_kind" in entry:
        return "calm"
    name = base.CUE_NAMES[entry["cue"]]
    energy = "hot" if name in HOT else "up" if name in UP else "calm"
    if line["role"] != base.CAST:  # the analyst answers a step below the presenter
        energy = "up" if energy == "hot" else "calm"
    return energy


def read_wav(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as w:
        assert w.getframerate() == RATE and w.getnchannels() == 1, path
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32) / 32767.


NUMBERS = ["zero"] + base.NUMBER_WORDS


def plain(text: str) -> str:
    text = text.lower()
    text = re.sub(r"\bp\s*(\d+)", r"p \1", text)
    text = re.sub(r"\d+", lambda m: base.spoken_number(int(m[0])) if int(m[0]) < 60 else m[0], text)
    return re.sub(r"[^a-z]", "", text)


def similarity(a: str, b: str) -> float:
    return difflib.SequenceMatcher(None, plain(a), plain(b), autojunk=False).ratio()


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--bank", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--only", help="comma separated file names (pilot run)")
    p.add_argument("--attempts", type=int, default=ATTEMPTS, help="tries per line; failed lines are tried again")
    a = p.parse_args()
    manifest = json.loads((a.bank / "speech-manifest.json").read_text(encoding="utf-8-sig"))
    broadcast = [e for e in manifest if not e["radio"]]
    only = set(a.only.split(",")) if a.only else None
    if only:
        broadcast = [e for e in broadcast if e["file"] in only]
    a.out.mkdir(parents=True, exist_ok=True)
    cache = a.out / "_takes"
    cache.mkdir(exist_ok=True)

    import torch
    import torchaudio
    from chatterbox.tts import ChatterboxTTS
    from transformers import pipeline

    model = ChatterboxTTS.from_pretrained(device="cuda")
    asr = pipeline("automatic-speech-recognition", model="openai/whisper-base.en", device="cuda")

    def transcribe(x: np.ndarray) -> str:
        y = torchaudio.functional.resample(torch.from_numpy(x.copy()), RATE, 16000).numpy()
        y = np.concatenate([np.zeros(3200, np.float32), y, np.zeros(3200, np.float32)])
        return asr({"raw": y, "sampling_rate": 16000})["text"]

    # Voices: the male presenter is Chatterbox's own voice; every other role keeps its identity by taking the
    # synthetic Kokoro take as the reference. No recording of a real person is used.
    references: dict[tuple, list] = {}
    for e in manifest:
        if e["radio"] or "cue" not in e:
            continue
        x = None
        for line in e["lines"]:
            key = (line["role"], line["female"])
            parts = references.setdefault(key, [])
            if sum(len(v) for v in parts) < 11 * RATE:
                x = read_wav(a.bank / e["file"]) if x is None else x
                parts += [x[line["start"]:line["end"]], np.zeros(RATE // 4, np.float32)]
    conds = {(base.CAST, False): model.conds}
    for key, parts in sorted(references.items()):
        if key == (base.CAST, False):
            continue
        path = cache / f"ref-{key[0]}-{int(key[1])}.wav"
        base.write_wav(path, np.concatenate(parts))
        model.prepare_conditionals(str(path), exaggeration=.5)
        conds[key] = model.conds

    report = {"passed": 0, "retried": 0, "fallback": []}
    done: dict[str, np.ndarray] = {}

    def revoice(entry: dict, line: dict, kokoro: np.ndarray) -> tuple[np.ndarray, bool]:
        energy = delivery_of(entry, line)
        limit = longest_s(entry)
        say = line.get("say", line["text"])
        key = hashlib.sha1((f"{line['role']}|{line['female']}|{say}|{energy}" + (f"|{limit}" if limit else "") + ("|f3" if line["female"] and energy != "calm" else "")).encode()).hexdigest()[:16]
        meta = cache / f"{key}.json"
        if key in done:
            return done[key], True
        if meta.is_file() and (a.attempts == ATTEMPTS or json.loads(meta.read_text(encoding="utf-8"))["passed"]):
            info = json.loads(meta.read_text(encoding="utf-8"))
            if not info["passed"] and a.attempts == ATTEMPTS:
                report["fallback"].append(info)
                return kokoro, False
            report["passed"] += 1
            done[key] = read_wav(cache / f"{key}.wav")
            return done[key], True
        heard_kokoro = transcribe(kokoro)
        model.conds = conds[(line["role"], line["female"])]
        exaggeration, cfg = DELIVERY[energy]
        if line["female"] and energy != "calm":
            exaggeration, cfg = min(2., exaggeration + FEMALE_EXAGGERATION), max(.05, cfg + FEMALE_CFG)
        best = None
        for attempt in range(a.attempts):
            torch.manual_seed(int(key[:8], 16) + attempt)
            # A wild take is retried with less intensity; the last tries read it straighter.
            ease = max(0, attempt % 6 - 2)
            wav = model.generate(say, exaggeration=max(.5, exaggeration - .2 * ease), cfg_weight=min(.5, cfg + .07 * ease))
            raw = wav[0].cpu().numpy().astype("<f4")
            try:
                x = base.filtered(raw.tobytes(), model.sr, line["role"])
            except RuntimeError:
                continue
            ratio = len(x) / max(1, len(kokoro))
            heard = transcribe(x)
            score = max(similarity(heard, say), similarity(heard, line["text"]), similarity(heard, heard_kokoro),
                        similarity(heard, SOUNDS_LIKE.get(say, say)))
            # An exact transcript may simply be said faster than Kokoro (a one-word name, say).
            shortest = .45 if score >= .95 else DURATION_RANGE[0]
            ok = score >= MIN_SIMILARITY and shortest <= ratio <= DURATION_RANGE[1] and len(x) / RATE <= (limit or 99.)
            if best is None or (ok, score) > (best[0], best[1]):
                best = (ok, score, x, heard, ratio, attempt)
            if ok:
                break
        passed = bool(best and best[0])
        info = dict(say=say, role=line["role"], female=line["female"], energy=energy, passed=passed,
                    score=round(best[1], 2) if best else 0, heard=best[3] if best else "",
                    ratio=round(best[4], 2) if best else 0, attempt=best[5] if best else -1)
        if passed:
            if energy == "calm":
                best = best[:2] + (best[2] * .85,) + best[3:]
            base.write_wav(cache / f"{key}.wav", best[2])
            done[key] = best[2]
            report["passed"] += 1
            report["retried"] += int(best[5] > 0)
        else:
            report["fallback"].append(info)
        meta.write_text(json.dumps(info, ensure_ascii=False), encoding="utf-8")
        return (best[2] if passed else kokoro), passed

    began = time.time()
    for n, entry in enumerate(broadcast, start=1):
        source = read_wav(a.bank / entry["file"])
        chunks, position, previous_end, lines = [], 0, None, []
        for line in entry["lines"]:
            if previous_end is not None:
                chunks.append(np.zeros(line["start"] - previous_end, np.float32))
                position += len(chunks[-1])
            previous_end = line["end"]
            x, revoiced = revoice(entry, line, source[line["start"]:line["end"]])
            lines.append(dict(line, start=position, end=position + len(x),
                              voice=f"chatterbox:{'default' if (line['role'], line['female']) == (base.CAST, False) else line['voice']}"
                              if revoiced else line["voice"]))
            chunks.append(x)
            position += len(x)
        y = np.concatenate(chunks)
        assert len(y) / RATE < 9.8, (entry["file"], len(y) / RATE)
        base.write_wav(a.out / entry["file"], y)
        entry.update(frames=len(y), lines=lines)
        if n % 50 == 0 or n == len(broadcast):
            print(f"{n}/{len(broadcast)} {time.time() - began:.0f}s fallback={len(report['fallback'])}", flush=True)
    (a.out / "intonation-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    if only:
        return
    for entry in manifest:
        if entry["radio"]:
            shutil.copy2(a.bank / entry["file"], a.out / entry["file"])
    (a.out / "speech-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    print("done", len(manifest), "clips; lines passed", report["passed"], "fallback", len(report["fallback"]))


if __name__ == "__main__":
    main()
