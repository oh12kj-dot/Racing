
from __future__ import annotations

"""Audit matched native Race Spectator English-voice traces without audio assets.

Usage: python tools/ue_build/check_voice_semantics.py --baseline old_cast.txt old_radio.txt --candidate new_cast.txt new_radio.txt
Each pair of files should describe the same seed, replay interval, and camera.
"""

import argparse
import collections
import math
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIELDS = re.compile(r"(\w+)=(-?\d+(?:\.\d+)?)")


def cue_indices():
    source = (ROOT / "ue/Source/RaceSpectator/RaceAudio.h").read_text(encoding="utf-8")
    enum = re.search(r"enum class ECall\s*:\s*uint8\s*\{(.*?)\}", source, re.S)[1]
    enum = re.sub(r"//[^\n]*", "", enum)
    return {name.strip(): index for index, name in enumerate(enum.split(","))}


def read(path, end):
    data = collections.defaultdict(list)
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        token = line.split(maxsplit=1)
        if not token or token[0] not in {"voice_cast", "voice_story", "voice_fact"}:
            continue
        event = {k: float(v) if "." in v else int(v) for k, v in FIELDS.findall(line)}
        if event["tick"] <= end:
            data[token[0]].append(event)
    return data


def summary(data, mode, indices, end=160 * 60):
    events = [e for e in data["voice_cast"] if e["mode"] == mode]
    cues = collections.Counter(e["cue"] for e in events)
    opening = [e["tick"] for e in events]
    boundaries = opening[1:] + [end]
    # Capture duration ends at the next accepted call if the clip was interrupted.
    # The clip includes planned pauses and squelch; this is not a PCM speech VAD.
    played = [max(0.0, min(e["samples"]/48000, (next_tick-e["tick"])/60))
              for e, next_tick in zip(events, boundaries)]
    quiet = [opening[0]/60] if opening else [end/60]
    quiet += [(next_tick-e["tick"])/60-sec for e, next_tick, sec in zip(events, boundaries, played)]
    subjects = {e["car"] for e in events if e["car"] > 0}
    most = {name: cues[k] for name, k in indices.items() if cues[k]}
    return dict(
        events=len(events),
        distinct_cues=len(cues),
        distinct_subjects=len(subjects),
        scheduled_clip_s=round(sum(e["samples"] for e in events) / 48000, 1),
        occupied_audio_s=round(sum(played), 1),
        longest_between_calls_s=round(max((b - a for a, b in zip(opening, opening[1:])), default=0) / 60, 1),
        longest_without_clip_s=round(max(quiet), 1),
        replies=sum(e["reply"] > 0 for e in events),
        story_pairs=len({tuple(sorted((e["car"], e["opponent"]))) for e in data["voice_story"]}),
        numeric_gap_facts=len(data["voice_fact"]),
        cues=most,
    )


def gap_slot(seconds):
    # Same nonnegative rounding and bank slots as FRaceAudio::GapSlot.
    tenths = math.floor(seconds * 10 + 0.5)
    return 24 + min(29, max(2, tenths)) - 2 if tenths < 30 else 52 + min(9, max(3, math.floor(seconds + 0.5))) - 3


def validate(data, mode, indices, *, require_story=False):
    events = [e for e in data["voice_cast"] if e["mode"] == mode]
    assert events, f"missing mode {mode} speech"
    assert not any(e["samples"] <= 0 or not math.isfinite(e["rms"]) or e["rms"] <= 0.0 for e in events)
    if mode == 2:
        for group in (
            ("CastQuiet", "CastQuietWet", "CastQuietLate"),
            ("CastFormat5", "CastFormat8"),
            ("CastPitWindow",),
            ("CastFinalLap", "CastFinalLapClose"),
        ):
            assert sum(e["cue"] in {indices[n] for n in group} for e in events) <= 1, ("repeated one-shot", group)
    if mode == 1:
        directive = {indices[n] for n in ("RadioPush", "RadioSave")}
        assert not [e for e in events if e["reply"] > 0 and e["cue"] not in directive]
        assert not [e for e in events if e["cue"] == indices["RadioDefend"]]
    cast = {(e["tick"], e["car"], e["cue"]) for e in events}
    story_names = {
        (1, 1): "RadioClosing", (1, 3): "RadioAlongside", (1, 4): "RadioClear",
        (2, 1): "CastClosing", (2, 2): "CastLeadPressure", (2, 3): "CastPackBattle", (2, 4): "CastLeadClear",
    }
    for e in data["voice_story"]:
        assert e["car"] > 0 and e["opponent"] > 0 and e["car"] != e["opponent"] and e["gap_m"] >= 0
        assert (e["tick"], e["car"], indices[story_names[e["mode"], e["beat"]]]) in cast
    if require_story and mode == 2:
        assert data["voice_story"], "matched live-camera probe had no battlefield analysis"
    heard = {}
    for e in data["voice_fact"]:
        assert e["direction"] in (-1, 1) and e["car"] != e["opponent"] and 0.15 <= e["gap_s"] < 9.5
        cue = indices["RadioNumGapAhead" if e["direction"] == -1 else "RadioNumGapBehind"]
        assert (e["tick"], e["car"], cue) in cast
        key = e["car"], e["direction"]
        previous = heard.get(key)
        if previous and previous["opponent"] == e["opponent"] and previous["tick"] <= e["tick"]:
            assert gap_slot(previous["gap_s"]) != gap_slot(e["gap_s"]), ("identical spoken gap", previous, e)
            assert e["tick"] - previous["tick"] >= 12 * 60, ("repeated gap arrived too early", previous, e)
            # Logs round to 1 ms; allow 1 ms tolerance at the numeric threshold.
            assert abs(e["gap_s"] - previous["gap_s"]) + .001 >= max(.30, previous["gap_s"]*.30)
        heard[key] = e


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--baseline", nargs=2, type=pathlib.Path, required=True, metavar=("CAST", "RADIO"))
    cli.add_argument("--candidate", nargs=2, type=pathlib.Path, required=True, metavar=("CAST", "RADIO"))
    cli.add_argument("--seconds", type=float, default=160)
    cli.add_argument("--require-story", action="store_true")
    args = cli.parse_args()
    indices = cue_indices()
    for mode, mode_name, before, after in zip((2, 1), ("broadcast", "radio"), args.baseline, args.candidate):
        print(mode_name)
        for label, path in (("baseline", before), ("candidate", after)):
            data = read(path, int(args.seconds * 60))
            print(label, summary(data, mode, indices, int(args.seconds * 60)))
            if label == "candidate":
                validate(data, mode, indices, require_story=args.require_story)


if __name__ == "__main__":
    main()

