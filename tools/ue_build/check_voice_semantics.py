"""Audit matched native Race Spectator English-voice traces without audio assets.

Usage: python tools/ue_build/check_voice_semantics.py --baseline old_cast.txt old_radio.txt --candidate new_cast.txt new_radio.txt
Each pair of files should describe the same seed, replay interval, and camera.
"""

from __future__ import annotations

import argparse
import collections
import json
import math
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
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
        if token and token[0] == "venue_pa":
            pa = re.search(r"tick=(-?\d+) cue=(\w+)",line)
            if pa and int(pa[1])<=end:data["venue_pa"].append(dict(tick=int(pa[1]),cue=pa[2]))
            continue
        if not token or token[0] not in {"voice_cast", "voice_story", "voice_fact", "voice_filler", "voice_note", "voice_compose", "voice_vis",
                                         "voice_insert", "voice_bio", "voice_where", "voice_corner", "voice_yield", "voice_topic",
                                         "voice_replay", "voice_replay_end", "voice_history_reset",
                                         # docs/commentary/design-contract.md
                                         "voice_topic_score", "voice_predict", "voice_storyline", "voice_project",
                                         "voice_strategy", "voice_strategy_v2", "voice_corner_compare", "voice_driver_of_day", "voice_heard_saved", "voice_silence",
                                         # docs/commentary/design-contract-2.md
                                         "voice_intensity", "voice_grid", "voice_grid_cut",
                                         "voice_series", "voice_series_state", "voice_series_past", "voice_series_pair", "voice_series_order",
                                         "voice_steward", "voice_steward_fact", "voice_steward_contact", "voice_steward_config", "voice_steward_seal", "voice_steward_result", "voice_steward_camera"}:
            continue
        event = {k: float(v) if "." in v else int(v) for k, v in FIELDS.findall(line)}
        if token[0] == "voice_cast" and event.get("replay", 0):
            data["replay_cast"].append(event)   # video ticks, not live ticks: outside every live-broadcast rule
        elif event.get("tick", 0) <= end:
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


def slot_seconds(slot):
    return (slot - 24 + 2) / 10 if slot < 52 else float(slot - 52 + 3)


NUMBER_CUES = ("RadioNumPosition", "RadioNumGapAhead", "RadioNumGapBehind", "RadioNumGapAheadDown",
               "RadioNumGapAheadUp", "RadioNumGapBehindDown", "RadioNumGapBehindUp",
               "RadioAskGapAhead")   # docs/commentary/design-contract.md: the driver asks, the number follows
NO_REPLY = ("Box", "ServiceDone", "StoppedAhead", "Retired", "RadioAlongside", "RadioClear", "RadioLane",
            "RadioRejoin", "RadioDefend") + NUMBER_CUES
SAFETY = ("StoppedAhead", "RadioAlongside", "RadioClear")


def validate_radio(data, indices):
    """Invariants that hold for every radio trace, whatever happens in the race."""
    events = [e for e in data["voice_cast"] if e["mode"] == 1]
    ids = lambda names: {indices[n] for n in names}
    assert not [e for e in events if e["cue"] == indices["RadioDefend"]]
    gaps = [e["tick"] for e in events if e["cue"] in ids(NUMBER_CUES[1:])]
    assert all(b - a >= 35 * 60 for a, b in zip(gaps, gaps[1:])), ("gap read-outs too close", gaps)
    replies = [e for e in events if e["reply"] > 0]
    assert not [e for e in replies if e["cue"] in ids(NO_REPLY)], "reply on a call the driver must not answer"
    assert all(b["tick"] - a["tick"] >= 20 * 60 for a, b in zip(replies, replies[1:])), "replies too close"
    safety = [e["tick"] for e in events if e["cue"] in ids(SAFETY)]
    assert not [e for e in replies for t in safety if 0 < e["tick"] - t < 6 * 60], "reply straight after a safety call"
    fillers = data["voice_filler"]
    assert all(b["tick"] - a["tick"] >= 25 * 60 for a, b in zip(fillers, fillers[1:])), "fillers too close"
    assert sum(e["cue"] == indices["RadioEncourage"] for e in fillers) <= 3
    for e in fillers:
        own, rival, cue = e["own_s"], e["rival_s"], e["cue"]
        if cue == indices["RadioQuickerThanAhead"]:
            assert e["pos"] > 1 and own <= rival - .199
        elif cue == indices["RadioAheadQuicker"]:
            assert e["pos"] > 1 and own >= rival + .299
        elif cue == indices["RadioBehindQuicker"]:
            assert rival <= own - .199
        elif cue == indices["RadioBehindLostTime"]:
            assert rival >= own + .299
        elif cue == indices["RadioLapImproved"]:
            assert own <= rival - .249
        elif cue == indices["RadioLapConsistent"]:
            assert abs(own - rival) <= .151
        elif cue == indices["RadioTyresGood"]:
            assert abs(e["temp_f"] - e["window"]) <= 8.05 and abs(e["temp_r"] - e["window"]) <= 8.05
        elif cue == indices["RadioTyresHot"]:
            assert (e["temp_f"] + e["temp_r"]) / 2 > e["window"] + 11.9


def acceptance(data, indices):
    """Targets of the radio-variety contract for the standard 5-lap cabin run."""
    events = [e for e in data["voice_cast"] if e["mode"] == 1]
    ids = lambda names: {indices[n] for n in names}
    numbers = [e for e in events if e["cue"] in ids(NUMBER_CUES)]
    gaps = [e for e in events if e["cue"] in ids(NUMBER_CUES[1:])]
    fillers = [e for e in events if indices["RadioThreeToGo"] <= e["cue"] <= indices["RadioEncourage"]]
    replies = [e for e in events if e["reply"] > 0]
    total = sum(e["samples"] for e in events)
    green = next((e["tick"] for e in events if e["cue"] in ids(("RadioGreen", "RadioGreenWet"))), 0)
    flags = ids(("RadioFlag", "RadioFlagWin", "RadioFlagPodium", "RadioFlagGained", "RadioFlagLost"))
    finish = next((e["tick"] for e in events if e["cue"] in flags), events[-1]["tick"])
    starts = [e["tick"] for e in events if green + 25 * 60 <= e["tick"] <= finish]
    quiet = max((b - a for a, b in zip(starts, starts[1:])), default=0) / 60
    checks = [
        ("1 gap read-outs 3-10", len(gaps), 3 <= len(gaps) <= 10),
        ("2 number share of calls <=40%", round(len(numbers) / len(events), 3), len(numbers) <= .4 * len(events)),
        ("2 number share of speech <=50%", round(sum(e["samples"] for e in numbers) / total, 3),
         sum(e["samples"] for e in numbers) <= .5 * total),
        ("3 fillers >=5 with >=3 cues", (len(fillers), len({e["cue"] for e in fillers})),
         len(fillers) >= 5 and len({e["cue"] for e in fillers}) >= 3),
        ("4 replies >=4 and <=50% of others", (len(replies), len(events) - len(numbers)),
         4 <= len(replies) <= .5 * (len(events) - len(numbers))),
        ("5 longest quiet <=70 s", round(quiet, 1), quiet <= 70),
    ]
    for name, value, ok in checks:
        print(f"{'PASS' if ok else 'FAIL'} {name}: {value}")
    print("cues", dict(sorted(collections.Counter(e["cue"] for e in events).items())))
    print("calls", len(events), "speech_s", round(total / 48000, 1))
    return all(ok for _, _, ok in checks)


# Broadcast lines that name one car (FRaceAudio::NamesCar plus the liveliness cues).
NAMED_CUES = ("LeadChange", "CastPitEntry", "CastPass", "CastLeadPressure", "CastPackBattle", "CastLeadClear",
              "CastFinalLap", "CastLeadPit", "CastClosing", "CastPitCompareRejoin", "CastPitCompareResult",
              "CastPassFront", "CastFinalLapClose", "CastFastestLap", "CastLaunchGain", "CastSpin", "CastMoment",
              "CastOffTrack", "CastOffTrackMinor", "CastSlowCar", "CastRetiredGravel", "CastRetired",
              "CastBackUnderway", "CastDownTo", "CastUpInto", "CastLeadingBy", "CastGapChasing", "CastBigMover",
              "CastFastestRecap", "CastWinner", "LeadChangeHot", "CastPassFrontHot", "CastFinalLapHot", "CastOnAirBattle",
              # docs/commentary-common-gaps.md
              "CastContact", "CastAskBattle", "CastAskLate", "CastRecapTime", "CastStopTime", "CastFromNation", "CastTeam",
              "CastStartedFrom", "CastBio",
              # docs/commentary/design-contract-2.md
              "CastCornerGain", "CastCornerLose", "CastStraightBehind", "CastStraightAhead", "CastBrakeLater",
              "CastUndercut", "CastOvercut", "CastPitSame", "CastFresherTyres", "CastPacePush", "CastPaceSave",
              "CastBattleCalm", "CastBattleHot", "CastPressureCalm", "CastPressureHot",
              "CastSeriesRivals", "CastSeriesTraded", "CastSeriesProvisional",
              "CastStewardReview", "CastStewardWarning", "CastStewardFive", "CastStewardTen")
# The battle on screen and the pressure on the leader, by how excited the talk is (0 calm, 1 plain, 2 hot).
BATTLE_CUES = ("CastBattleCalm", "CastOnAirBattle", "CastBattleHot")
PRESSURE_CUES = ("CastPressureCalm", "CastLeadPressure", "CastPressureHot")


def broadcast_metrics(data, indices):
    """Measurements of one full broadcast trace (docs/broadcast-liveliness.md soft targets)."""
    events = [e for e in data["voice_cast"] if e["mode"] == 2 and e["tick"] >= 0]   # the time before the race is apart
    assert events, "no broadcast speech"
    ids = {indices[n] for n in NAMED_CUES if n in indices}
    green = next((e["tick"] for e in events if e["cue"] in {indices["RaceGreen"], indices["RaceGreenWet"]}), events[0]["tick"])
    finish = next((e["tick"] for e in events if e["cue"] in {indices["RaceFinish"], indices["RaceFinishClose"], indices["RaceFinishHot"]}),
                  events[-1]["tick"])
    end = events[-1]["tick"] + events[-1]["samples"] / 800
    spans = []
    for e, following in zip(events, events[1:] + [None]):
        stop = e["tick"] + e["samples"] / 800  # 48 kHz samples -> 60 Hz ticks
        spans.append((e["tick"], min(stop, following["tick"]) if following else stop))
    covered = lambda a, b: sum(max(0.0, min(y, b) - max(x, a)) for x, y in spans)
    silence = max((following[0] - previous[1] for previous, following in zip(spans, spans[1:])
                   if previous[1] >= green and following[0] <= finish), default=0) / 60
    named = [e for e in events if e["cue"] in ids and e["car"] > 0]
    on_air = [e for e in named if e["car"] in (e.get("air_car"), e.get("air_car2"))]
    notes = data["voice_note"]
    return dict(
        calls=len(events),
        speech_share=round(covered(green, end) / max(1, end - green), 3),
        worst_60s_share=round(max(covered(t, t + 3600) / 3600 for t, _ in spans), 3),
        longest_silence_s=round(silence, 1),
        named_calls=len(named),
        on_air_share=round(len(on_air) / max(1, len(named)), 3),
        notes={k: sum(n["kind"] == k for n in notes) for k in range(8)},
        on_air_major_notes=sum(n["air"] and not n["minor"] and n["kind"] < 3 for n in notes),
        bios=len(data["voice_bio"]),
        radio_inserts=sum(e.get("insert", 0) > 0 for e in events),
        surname_only=sum(e.get("named", 0) == 1 for e in events),
        phases={p: sum(e.get("phase", -1) == p for e in events) for p in range(3)},
        topics=dict(sorted(collections.Counter(int(t["topic"]) for t in data["voice_topic"]).items())),
        yields=len(data["voice_yield"]),
        replays=dict(sorted(collections.Counter(int(r["outcome"]) for r in data["voice_replay"]).items())),
        replay_lines=len(data["replay_cast"]),
        # A replay that starts while a live line is being said cuts it (docs/commentary/notes.md, 2026-12-24).
        lines_cut_by_replay=sum(any(e["tick"] <= r["live"] * 60 < e["tick"] + e["samples"] / 800 - 1 for e in events)
                                for r in data["voice_replay"]),
        replays_ended_before_their_line=sum(not r["played"] for r in data["voice_replay_end"] if not r.get("recap", 0)),
        history_resets=dict(sorted(collections.Counter(int(r["reason"]) for r in data["voice_history_reset"]).items())),
        cues=dict(sorted(collections.Counter(e["cue"] for e in events).items())),
    )


# Call classes of docs/screen-match.md (M3).
MATCH_CLASSES = {
    "pass": ("CastPass", "CastPassFront", "CastPassFrontHot", "CastUpInto"),
    "lead": ("LeadChange", "LeadChangeHot", "CastLeadPit"),
    "fastest": ("CastFastestLap",), "launch": ("CastLaunchGain",),
    "final_lap": ("CastFinalLap", "CastFinalLapClose", "CastFinalLapHot"), "pit_entry": ("CastPitEntry",),
    "pair": ("CastLeadPressure", "CastClosing", "CastPackBattle", "CastGapChasing", "CastOnAirBattle", "CastAskBattle",
             "CastBattleCalm", "CastBattleHot", "CastPressureCalm", "CastPressureHot"),
    "lead_clear": ("CastLeadClear",),
    "contact": ("CastContact",), "bio": ("CastBio",), "background": ("CastFromNation", "CastTeam", "CastStartedFrom"),
    "stop_time": ("CastStopTime",), "ask_late": ("CastAskLate",),
    "radio_insert": ("RadioPush", "RadioSave", "RadioTwoToGo", "RadioLastLap", "RadioPersonalBest"),
    "incident": ("CastSpin", "CastMoment", "CastOffTrack", "CastOffTrackMinor", "CastSlowCar", "CastRetiredGravel",
                 "CastRetired"),
    "rejoin": ("CastBackUnderway", "CastDownTo"), "winner": ("CastWinner",), "podium": ("CastSecond", "CastThird"),
    "quiet": ("CastLeadingBy", "CastBigMover", "CastFastestRecap", "CastRecapTime"),
    "finish": ("RaceFinish", "RaceFinishClose", "RaceFinishHot"),
    "pit_compare": ("CastPitCompareRejoin", "CastPitCompareResult"),
}


def screen_match(data, indices):
    """Per clip about a car: were all of its cars in the picture (onset at +0.3 s, share of the clip)?"""
    clips = collections.defaultdict(list)
    for row in data["voice_vis"]:
        clips[row["start"], row["cue"]].append(row)
    name = {index: cue for cue, index in indices.items()}
    result = []
    for (start, cue), rows in sorted(clips.items()):
        seen = lambda r: bool(r["vis1"] and (not r["r2"] or r["vis2"]))
        total = sum(r["dt"] for r in rows)
        coverage = sum(r["dt"] for r in rows if seen(r)) / total if total else 0.0
        onset_row = next((r for r in rows if r["tick"] >= start + 18), rows[-1])
        onset = seen(onset_row)
        kind = next((k for k, cues in MATCH_CLASSES.items() if name[cue] in cues), "other")
        result.append(dict(start=start, cue=name[cue], kind=kind, onset=onset, coverage=coverage,
                           matched=onset and coverage >= 0.8))
    return result


def match_metrics(clips):
    by_class = collections.defaultdict(list)
    for c in clips:
        by_class[c["kind"]].append(c["matched"])
    return dict(
        car_calls=len(clips),
        matched=sum(c["matched"] for c in clips),
        matched_share=round(sum(c["matched"] for c in clips) / max(1, len(clips)), 3),
        lost=sum(c["coverage"] < 0.3 for c in clips),
        classes={k: f"{sum(v)}/{len(v)}" for k, v in sorted(by_class.items())},
    )


# Incident cue -> (note kind it must follow, seconds the note stays good for).
INCIDENT_CUES = {"CastSpin": (1, 5), "CastMoment": (1, 5), "CastOffTrack": (0, 5), "CastOffTrackMinor": (0, 3),
                 "CastSlowCar": (2, 8), "CastRetired": (3, 15), "CastRetiredGravel": (3, 15)}
HOT_GATED = ("LeadChangeHot", "CastPassFrontHot", "RaceFinishHot", "CastFinalLapHot", "CastGapDownHot",
             "CastBattleHot", "CastPressureHot")
QUIET_FILLS = ("CastGapChasing", "CastLeadingBy", "CastFastestRecap", "CastBigMover", "CastQuiet", "CastQuietWet",
               "CastQuietLate", "CastAskBattle", "CastAskLate", "CastRecapTime", "CastFromNation", "CastTeam",
               "CastStartedFrom", "CastAskTyres", "CastBio")
# docs/commentary-common-gaps.md: fill spacing by race phase (0 early, 1 middle, 2 closing); traces without a
# phase keep the old 40 s. Hot calls are 12 s apart in the closing phase, 20 s otherwise.
FILL_SPACING = {0: 28, 1: 24, 2: 16}
INSERT_RADIO = ("RadioPush", "RadioSave", "RadioTwoToGo", "RadioLastLap", "RadioPersonalBest", "Box")
INSERT_FOLLOW = ("CastRadioPush", "CastRadioSave", "CastRadioLaps", "CastRadioBest", "CastRadioBox")
CONTACT, YELLOW = 6, 7


def slot_said(slot):
    """The number a cast slot says, in the order of cast_pieces() in render_race_speech.py."""
    if slot < 24: return slot + 1
    if slot < 53: return (slot - 23) / 10
    if slot < 60: return slot - 50
    if slot < 66: return slot - 58
    if slot < 97: return slot - 56          # 10-40 s
    if slot < 100: return slot - 96         # lap minutes
    if slot < 160: return slot - 100        # lap seconds
    if slot < 170: return (slot - 160) / 10  # lap tenths
    if slot < 186: return slot - 169        # nation, 1-based in the NATIONS order
    if slot >= 239: return 2 * (slot - 239) + 1.5  # real Formula team, between its two 1-based cars
    return slot - 185                       # team, 1-based car
WRAP = ("CastWinner", "CastMargin", "CastSecond", "CastThird")
WRAP_CLOSE = ("CastWrapLedAll", "CastWrapStarted", "CastWrapClose", "CastWrapClean")


STEWARD_CUES = {1: "CastStewardReview", 2: "CastStewardWarning", 3: "CastStewardFive", 4: "CastStewardTen"}


def validate_stewards(data, indices):
    config = data.get("voice_steward_config", [])
    decisions = data.get("voice_steward", [])
    facts = data.get("voice_steward_fact", [])
    contacts = data.get("voice_steward_contact", [])
    cameras = data.get("voice_steward_camera", [])
    casts = [e for e in data.get("voice_cast", []) if e["cue"] in {indices[n] for n in STEWARD_CUES.values()}]
    replay = [e for e in data.get("replay_cast", []) if e["cue"] in {indices[n] for n in STEWARD_CUES.values()}]
    assert not replay, "steward speech during replay"
    if config and (not config[-1]["enabled"] or config[-1]["hide"]):
        assert not decisions and not casts and not cameras, "steward speech/camera with display/voice disabled"
    requested=set()
    for e in cameras:
        assert e["known"]<=e["sim_tick"]<e["until"]<=e["known"]+45*60 and e["until"]<=e["sim_tick"]+12*60
        key=(e["id"],e["kind"]==1)
        assert key not in requested, "same steward camera request repeated"
        requested.add(key)
        eligible=[f for f in facts if f["id"]==e["id"] and f["known"]<=e["sim_tick"]]
        if e["kind"]==1:
            assert any(f["phase"]==2 and f["known"]==e["known"] and e["car"] in (f["car"],f["opp"]) for f in eligible)
            assert not any(f["phase"]==4 for f in eligible)
        else:
            assert any(f["phase"]==0 and f["known"]==e["known"] and f["kind"]==e["kind"] and f["car"]==e["car"] for f in eligible)
    assert len(cameras)<=8
    assert len(casts) == len(decisions), "missing steward decision trace"
    spoken = set()
    review_count=decision_count=0
    previous = None
    for e in decisions:
        assert e["cue"] == indices[STEWARD_CUES[e["kind"]]]
        assert e["known"] <= e["sim_tick"] and e["fact"] <= e["known"] and e["air"] == 1
        assert previous is None or e["sim_tick"]-previous >= 12*60, "steward lines too close"
        previous=e["sim_tick"]
        pair = {e["car"],e["opp"]}
        assert len(pair)==2 and 0 not in pair
        assert all({c["car"],c["opp"]}!=pair or abs(c["sim_tick"]-e["sim_tick"])>=30*60 for c in contacts), "contact/penalty double talk"
        identity=(e["id"], e["kind"]==1)
        assert identity not in spoken, "same steward event repeated"
        spoken.add(identity)
        assert any(c["tick"]==e["tick"] and c["cue"]==e["cue"] and c["car"]==e["car"] and c["mode"]==2
                   and e["car"] in (c["air_car"],c["air_car2"]) for c in casts), "steward call without exact on-air cast"
        visible=[f for f in facts if f["id"]==e["id"] and f["known"]<=e["sim_tick"]]
        if e["kind"]==1:
            review_count+=1
            assert any(f["phase"]==2 and {f["car"],f["opp"]}==pair and f["fact"]==e["fact"] and f["known"]==e["known"] for f in visible)
            assert not any(f["phase"]==4 for f in visible), "completed review said as pending"
        else:
            decision_count+=1
            assert any(f["phase"]==0 and f["kind"]==e["kind"] and f["car"]==e["car"] and f["opp"]==e["opp"]
                       and f["rule"]==e["rule"] and f["fact"]==e["fact"] and f["known"]==e["known"] for f in visible), "unrecorded sanction"
            if e["kind"]==2:
                assert not any(f["phase"]==0 and f["kind"] in (3,4) for f in visible), "accumulated warning narrated twice"
    assert review_count<=2 and decision_count<=4, "steward calls exceed race budget"
    if config and config[-1]["enabled"]:
        raw_finish={indices[n] for n in ("RaceFinish","RaceFinishClose","RaceFinishHot","CastMargin","CastSecond","CastThird")}
        assert not any(e["cue"] in raw_finish and e["mode"]==2 for e in data["voice_cast"]), "raw finish result announced with stewards"
        assert not any(e["cue"] in {"winner","second","third"} for e in data.get("venue_pa",[])), "raw PA podium with stewards"
        winners=[e for e in data["voice_cast"] if e["cue"]==indices["CastWinner"]]
        sealed=data.get("voice_steward_seal",[])
        assert len(winners)<=1
        for w in winners:
            assert w["car"]>0 and w["mode"]==2 and w["car"] in (w["air_car"],w["air_car2"]), "official winner not on air"
            assert any(r["tick"]==w["tick"] and r["car"]==w["car"] and r["sealed"]==1 for r in data.get("voice_steward_result",[]))
            assert any(s["tick"]<=w["tick"] and s["car"]==w["car"] for s in sealed), "official winner announced before seal"


def validate_broadcast(data, indices):
    """Invariants I1-I6 of docs/broadcast-liveliness.md for one uninterrupted broadcast trace."""
    validate_stewards(data, indices)
    events = [e for e in data["voice_cast"] if e["mode"] == 2]
    name = {index: cue for cue, index in indices.items()}
    finish = next((e["tick"] for e in events if (name[e["cue"]].startswith("RaceFinish") or name[e["cue"]]=="CastFinishPending")), None)
    incidents, spoken, last_minor, last_hot, last_fill = [], {}, None, None, None
    contacts, yellows, inserts = {}, set(), []
    radio_ids = {indices[n] for n in INSERT_RADIO}
    # A replay on air stops the live clip (the mixer is reset); a clip ends there, not at its nominal length.
    replay_starts = sorted(r["live"] * 60 for r in data["voice_replay"])

    def clip_end(clip):
        end = clip["tick"] + clip["samples"] / 800
        return min([end] + [t for t in replay_starts if clip["tick"] <= t < end])
    for previous, e in zip([None] + events, events):
        cue, tick, car = name[e["cue"]], e["tick"], e["car"]
        if e["cue"] >= indices["CastSpin"] and previous:
            terminal_winner = cue=="CastWinner" and any(r["tick"]==tick and r.get("terminal",0)==1 and r.get("wait_ms",0)>=1200 for r in data.get("voice_steward_result",[]))
            assert terminal_winner or clip_end(previous) <= tick + 1 or (previous.get("yield", 0) and (
                cue in {"CastPass", "CastPassWhere", "CastPassFront", "CastPassFrontHot", "LeadChange", "LeadChangeHot", "CastLeadPit",
                        "CastContact"} or cue in INCIDENT_CUES)), ("new call cut a clip", e)
        if cue in INCIDENT_CUES:
            kind, window = INCIDENT_CUES[cue]
            assert any(n["car"] == car and n["kind"] == kind and 0 <= tick - n["tick"] <= window * 60
                       for n in data["voice_note"]), ("incident call without a note", e)
            retired = kind == 3
            assert retired or car in (e["air_car"], e["air_car2"]), ("incident call off air", e)
            assert finish is None or tick < finish, ("incident after the flag", e)
            assert not incidents or tick - incidents[-1] >= 12 * 60, ("incidents too close", e)
            assert retired or car not in spoken or tick - spoken[car] >= 45 * 60, ("same car too soon", e)
            incidents.append(tick)
            spoken[car] = tick
            if cue == "CastOffTrackMinor":
                assert last_minor is None or tick - last_minor >= 90 * 60, ("minor calls too close", e)
                last_minor = tick
        if cue == "CastContact":
            notes = [n for n in data["voice_note"] if n["car"] == car and n["kind"] == CONTACT and 0 <= tick - n["tick"] <= 4 * 60]
            assert notes, ("contact call without a note", e)
            other = notes[-1]["car2"]
            assert {car, other} <= {e["air_car"], e["air_car2"]}, ("contact call off air", e)
            assert finish is None or tick < finish, ("contact after the flag", e)
            assert not incidents or tick - incidents[-1] >= 12 * 60, ("contact too close to an incident", e)
            assert all(c not in spoken or tick - spoken[c] >= 45 * 60 for c in (car, other)), ("contact too soon after an incident", e)
            pair = frozenset((car, other))
            assert pair not in contacts or tick - contacts[pair] >= 90 * 60, ("same contact pair too soon", e)
            contacts[pair] = tick
        if cue == "CastYellow":
            assert any(n["car"] == car and n["kind"] == YELLOW and 0 <= tick - n["tick"] <= 20 * 60
                       for n in data["voice_note"]), ("yellow call without a note", e)
            assert car not in yellows, ("yellow called twice for one car", e)
            assert finish is None or tick < finish, ("yellow after the flag", e)
            assert not incidents or tick - incidents[-1] >= 12 * 60, ("yellow too close to an incident", e)
            yellows.add(car)
        if e["cue"] in radio_ids:
            assert e.get("insert", 0) == car > 0, ("team radio in the broadcast without its car", e)
            assert car in (e["air_car"], e["air_car2"]), ("team radio of a car off air", e)
            assert not inserts or tick - inserts[-1] >= 60 * 60, ("team radio inserts too close", e)
            assert e.get("follow", -1) in {-1} | {indices[n] for n in INSERT_FOLLOW}, ("wrong line after team radio", e)
            inserts.append(tick)
        if cue in ("CastBackUnderway", "CastDownTo"):
            assert car in spoken and 4 * 60 <= tick - spoken[car], ("back underway too soon or unprompted", e)
        if cue in HOT_GATED:
            spacing = 12 if e.get("phase") == 2 else 20
            assert last_hot is None or tick - last_hot >= spacing * 60, ("hot calls too close", e)
        if cue in HOT_GATED or cue == "CastSpin":
            last_hot = tick
        if cue in QUIET_FILLS and (cue != "CastLeadingBy" or e["slot"] >= 0):
            if e.get("scored", 0):
                # docs/commentary/design-contract.md: scored topics have no fixed fill spacing; each starts at least
                # 2 s after the line before it ended (the breath is 2.0-6.5 s).
                assert previous is None or tick - clip_end(previous) >= 2 * 60 - 1, ("scored fill without a breath", e)
            else:
                spacing = FILL_SPACING.get(e.get("phase"), 40)
                assert last_fill is None or tick - last_fill >= spacing * 60, ("quiet fills too close", e)
            last_fill = tick
        if (0 <= e.get("slot", -1) < 210 or e.get("slot", -1) >= 239) and tick >= 0:   # 210-238 are place labels (validate_where); the grid pair is in validate_grid
            facts = [f for f in data["voice_compose"] if f["tick"] == tick]
            assert len(facts) == 1 and facts[0]["slot"] == e["slot"], ("composed number without its fact", e)
            slot, value = e["slot"], facts[0]["value"]
            said = slot_said(slot)
            tolerance = .0501 if 24 <= slot < 53 else .501
            if cue == "CastRecapTime":
                # A lap time is three slots: minutes, seconds, tenths.
                assert 97 <= slot < 100 and 100 <= e["slot2"] < 160 and 160 <= e["slot3"] < 170, ("lap time slots", e)
                said = slot_said(slot) * 60 + slot_said(e["slot2"]) + slot_said(e["slot3"])
                tolerance = .0501
            assert abs(said - value) <= tolerance, ("number differs from fact", e, value)
    # I12: on-screen battle lines are spaced, follow silence and report a real battle.
    battles = []
    for previous, e in zip([None] + events, events):
        if name[e["cue"]] not in BATTLE_CUES:
            continue
        story = [s for s in data["voice_story"] if s["tick"] == e["tick"] and s["beat"] == 6]
        assert len(story) == 1, ("battle line without its pair", e)
        pair = frozenset((story[0]["car"], story[0]["opponent"]))
        assert not battles or e["tick"] - battles[-1][0] >= 25 * 60, ("battle lines too close", e)
        assert all(e["tick"] - tick >= 40 * 60 for tick, other in battles if other == pair), ("same battle too soon", e)
        assert not previous or e["tick"] - clip_end(previous) >= 6 * 60 - 1 or any(previous["tick"] <= t <= e["tick"] for t in replay_starts), (
            "battle line into a clip", e)
        battles.append((e["tick"], pair))
    order = [name[e["cue"]] for e in events if name[e["cue"]] in WRAP + WRAP_CLOSE]
    if order:
        assert finish is not None and all(e["tick"] > finish for e in events if name[e["cue"]] in WRAP + WRAP_CLOSE)
        ranks = [WRAP.index(c) if c in WRAP else len(WRAP) for c in order]
        assert ranks == sorted(set(ranks)), ("wrap-up out of order or repeated", order)

    validate_bios(data, events, name, indices)


def validate_where(data, indices):
    """B4-2 / B4-3 of docs/commentary-phase456.md: where/why lines agree with the evidence trace."""
    name = {v: k for k, v in indices.items()}
    if "CastPassWhere" not in indices:
        return {}
    wheres = collections.defaultdict(list)
    for w in data["voice_where"]:
        wheres[(w["tick"], w["car"])].append(w)
    why_cue = {indices[n]: i for i, n in ((1, "CastWhyBrake"), (2, "CastWhyExit"), (3, "CastWhyTow"))}
    pass_cues = {"CastPass", "CastPassFront", "CastUpInto", "CastPassWhere", "CastPassFrontHot", "CastLeadPit"}
    stats = collections.Counter()
    for e in data["voice_cast"]:
        if e.get("replay", 0):
            continue
        cue = name[e["cue"]]
        if cue in pass_cues or cue.startswith("LeadChange"):
            stats["pass_lines"] += 1
            stats["lead_pit"] += cue == "CastLeadPit"
            stats["valid_evidence"] += bool(wheres.get((e["tick"], e["car"])) and wheres[(e["tick"], e["car"])][-1]["valid"])
        rows = wheres.get((e["tick"], e["car"]), [])
        f = e.get("follow", -1)
        if cue == "CastPassWhere":
            stats["where"] += 1
            assert rows and rows[-1]["valid"] == 1, ("CastPassWhere without valid evidence", e)
            w = rows[-1]
            slots = [x for x in (e["slot"], e["slot2"]) if x >= 0]
            if w["part"] == 0:
                assert slots == [232], ("straight place slot", e, w)
            else:
                side = {1: 230, 2: 231}.get(w["side"])
                base = 210 if w["part"] == 1 else 220
                want = ([side] if side else []) + [base + w["corner"] - 1]
                assert slots == want, ("slots disagree with evidence", slots, want, w)
        if rows and rows[-1]["why"] == 1:
            assert rows[-1]["part"] == 1 and rows[-1]["brake_c"] - rows[-1]["brake_o"] >= 8, ("Brake why without a later brake point", rows[-1])
        if f in why_cue:
            stats["why"] += 1
            assert rows and rows[-1]["why"] == why_cue[f], ("Why line without matching evidence", e, rows[-1:] )
    return dict(stats)


REPLAY_INCIDENTS = {1: ("CastReplaySpin", "CastReplaySpinOn"), 2: ("CastReplayContact", "CastReplayContactOut"),
                    3: ("CastReplayOff", "CastReplayOffOn")}


def validate_replays(data, indices):
    """docs/commentary/design-contract-2.md 1: every incident replay matches a note of the same car and moment, is said
    without a name inside the clip, claims only what the clip shows, and there are three at most."""
    name = {v: k for k, v in indices.items()}
    shown = [r for r in data["voice_replay"] if r.get("kind", 0)]
    assert len(shown) <= 3, ("too many incident replays", len(shown))
    note_kinds = {1: (0, 1), 2: (CONTACT,), 3: (0,)}
    trouble = lambda n: n["kind"] in (1, 2, 3) or (n["kind"] == 0 and not n["minor"])
    for r in shown:
        at = r["swap"] * 60
        assert any(abs(n["tick"] - at) <= 1 and n["car"] == r["car"] and n["kind"] in note_kinds[r["kind"]]
                   and not n["minor"] for n in data["voice_note"]), ("incident replay without its note", r)
        assert r["end"] <= r["live"] + .02, ("the clip has not been live yet", r)
        assert name[r["cue"]] in REPLAY_INCIDENTS[r["kind"]], ("replay line of another incident", r)
        inside = [n for n in data["voice_note"] if n["car"] in (r["car"], r["opp"] or r["car"]) and at - 1 <= n["tick"] <= r["end"] * 60 + 1]
        if name[r["cue"]] == "CastReplayContactOut":
            assert any(trouble(n) for n in inside), ("a consequence the clip does not show", r)
        if name[r["cue"]] in ("CastReplaySpinOn", "CastReplayOffOn"):
            assert any(n["kind"] == 4 for n in inside), ("not back underway inside the clip", r)
    # An insert that stops before its last picture says which news stopped it.
    for r, e in zip(data["voice_replay"], data["voice_replay_end"]):
        if "broke" in e and not e.get("recap", 0) and abs(r["start"] - e["start"]) < .01 and e["last_picture"] < r["end"] - .1:
            assert e["broke"] in (1, 2, 3, 4), ("a replay cut for no reason", r, e)
    for e in data["replay_cast"]:
        assert not e["callout"] and not e.get("named", 0) and e["car"] == 0, ("a name over a replay", e)
    return dict(incident_replays=len(shown))


def validate_topics(data, indices):
    """B5-4: a topic kind is not repeated within 90 s and a (cue, wording) is used once per race."""
    name = {v: k for k, v in indices.items()}
    seen, last = set(), {}
    for e in data["voice_cast"]:
        if e.get("topic", 0) and not e.get("replay", 0):
            kind = (e["topic"], name[e["cue"]] if e["topic"] == 5 else 0)
            prev = last.get(kind, -10**9)
            assert e["tick"] - prev >= 90 * 60, ("topic kind repeated within 90 s", e)
            last[kind] = e["tick"]
            key = (e["cue"], e["wording"])
            # A wording may return only after the whole set has been heard and a long rest (240 s or more).
            assert key not in seen or e["tick"] - prev >= 240 * 60, ("topic wording repeated", e)
            seen.add(key)


# docs/commentary/design-contract.md: the calls about one pair of cars, and the facts the memory must not repeat.
PAIR_TALK = ("CastOnAirBattle", "CastGapChasing", "CastAskBattle", "CastGapDown", "CastGapUp", "CastProjectCatch",
             "CastGapDownHot", "CastBattleCalm", "CastBattleHot",
             # docs/commentary/design-contract-2.md
             "CastCornerGain", "CastCornerLose", "CastStraightBehind", "CastStraightAhead", "CastBrakeLater", "CastFresherTyres")
COMPARE_CUES = ("CastCornerGain", "CastCornerLose", "CastStraightBehind", "CastStraightAhead", "CastBrakeLater")
STRATEGY_CUES = {"CastUndercut": 1, "CastOvercut": 1, "CastPitSame": 1, "CastFresherTyres": 2, "CastPacePush": 3, "CastPaceSave": 3}


def laps_to_catch(gap_now, gap_lap_ago, laps_left):
    """Mirror of RaceCommentary::LapsToCatch (CommentaryMemory.h)."""
    rate = gap_lap_ago - gap_now
    if gap_now <= 0 or rate < .15:
        return -1
    whole = int(gap_now / rate + .999)
    return whole if 2 <= whole <= 7 and whole <= laps_left else -1


def gap_band(seconds):
    return 0 if seconds < .5 else 1 if seconds < 1 else 2 if seconds < 2 else 3


def compare_said(c):
    """The cue the recorded times of the last two laps give, or None when they give none (CornerCompare.h)."""
    lap = lambda k: {n: c[f"{n}{k}"] for n in ("fin", "fout", "ftop", "fbrake", "bin", "bout", "btop", "bbrake")}
    laps = [lap(0), lap(1)]
    for x in laps:
        # The same lap of both: the car in front goes in and out first, within 20 s.
        if not (x["fin"] <= x["bin"] and x["fin"] < x["fout"] and x["bin"] < x["bout"] and 0 <= x["bout"] - x["fout"] <= 20 * 60 + .01):
            return None
    # One lap apart, and the latest is no older than a minute.
    if not all(30 * 60 < laps[0][k] - laps[1][k] < 240 * 60 for k in ("fout", "bout")) or not 0 <= c["tick"] - laps[0]["bout"] + 1 <= 60 * 60 + 1:
        return None
    if c["kind"] == 1:
        value, least = [((x["bout"] - x["bin"]) - (x["fout"] - x["fin"])) / 60 for x in laps], .10
    elif c["kind"] == 2:
        if any((x["bin"] - x["fin"]) / 60 < .8 - 1e-3 for x in laps):
            return None
        value, least = [(x["btop"] - x["ftop"]) * 3.6 for x in laps], 4
    else:
        if any(x["bbrake"] < 0 or x["fbrake"] < 0 for x in laps):
            return None
        value, least = [x["bbrake"] - x["fbrake"] for x in laps], 5
    # Printed to a thousandth of a frame, of a m/s and to a centimetre.
    if value[0] * value[1] <= 0 or min(map(abs, value)) < least - .011:
        return None
    said = min(value, key=abs)
    if abs(said - c["value"]) > .011:
        return None
    behind_more = said > 0
    return {1: "CastCornerLose" if behind_more else "CastCornerGain", 2: "CastStraightBehind" if behind_more else "CastStraightAhead",
            3: "CastBrakeLater" if behind_more else None}[c["kind"]]


def validate_compare(data, events, name):
    """Stage 2 I and H of docs/commentary/design-contract-2.md: every line follows from the numbers in its trace."""
    said = {(e["tick"], name[e["cue"]]): e for e in events}
    rows = data["voice_corner_compare"]
    assert len(rows) <= 4, ("more than four comparisons", len(rows))
    facts = [(r["kind"], r["corner"], r["part"], r["value"] > 0) for r in rows]
    assert len(set(facts)) == len(facts), ("the same comparison twice", facts)
    for r in rows:
        cue = compare_said(r)
        e = said.get((r["tick"], cue))
        assert cue and e, ("comparison disagrees with its times", r)
        assert e["car"] == (r["front"] if cue == "CastStraightAhead" else r["back"]), ("comparison about the wrong car", r, e)
        assert (r["kind"] == 2) == (r["part"] == 3 and r["corner"] == 0) and (r["kind"] != 3 or r["part"] == 1), ("wrong part", r)
    strategy = [s for s in data["voice_strategy"] if s.get("kind", 0)]
    for s in strategy:
        if s["kind"] == 1:
            assert s["a"] != s["b"] and s["before"] and s["after"] * s["both_m"] > 0, ("order at the exit and at the line differ", s)
            assert s["apart"] > .5, ("both came in on the same lap", s)
            was, now = s["before"] > 0, s["after"] > 0
            cue, car = ("CastPitSame", s["a"]) if was == now else ("CastUndercut", s["a"]) if now else ("CastOvercut", s["b"])
        elif s["kind"] == 2:
            assert s["other_stint"] - s["stint"] >= 3 and s["car"] != s["other"], ("not three laps fresher", s)
            cue, car = "CastFresherTyres", s["car"]
        else:
            assert s["mode"] == s["now_mode"] and 0 <= s["tick"] - s["changed"] <= 20 * 60, ("pace no longer the one said", s)
            cue, car = ("CastPacePush" if s["push"] else "CastPaceSave"), s["car"]
            assert not any(e.get("insert", 0) == car and name[e["cue"]] in ("RadioPush", "RadioSave") and
                           s["changed"] <= e["tick"] <= s["tick"] for e in events), ("the radio had said it", s)
        e = said.get((s["tick"], cue))
        assert e and e["car"] == car == s["car"], ("strategy line disagrees with its trace", s, cue)
    strategy_v2 = data.get("voice_strategy_v2", [])
    assert len(strategy_v2) <= 6, ("too many strategy v2 lines", strategy_v2)
    seen_v2 = set()
    for i, r in enumerate(strategy_v2, 1):
        cue = name[r["cue"]]
        e = said.get((r["tick"], cue))
        assert r["count"] == i and e and e["car"] == r["car"], ("strategy v2 trace mismatch", r)
        key = (r["kind"], r["event"] if r["kind"] in (2, 4) else 0)
        assert key not in seen_v2, ("strategy v2 repeated fact", r)
        seen_v2.add(key)
        assert (r["kind"] == 1 and cue == "CastStrategyGridChoice") or (r["kind"] == 2 and cue == "CastStrategySecondCompound") or (r["kind"] == 3 and cue == "CastStrategyOldTyres") or (r["kind"] == 4 and r["verified"] == 1 and r["before"] < 0 and ((cue == "CastUndercut" and r["after"] > 0) or (cue == "CastStrategyUndercutFailed" and r["after"] < 0))), ("strategy v2 fact disagrees", r)
    v2_said = {(r["tick"], name[r["cue"]]) for r in strategy_v2}
    for (tick, cue), e in said.items():
        if cue in COMPARE_CUES:
            assert any(r["tick"] == tick for r in rows), ("comparison without its trace", e)
        if cue in ("CastStrategyGridChoice", "CastStrategySecondCompound", "CastStrategyOldTyres", "CastStrategyUndercutFailed"):
            assert (tick, cue) in v2_said, ("strategy v2 speech without its recorded fact", e)
        if cue in STRATEGY_CUES and (tick, cue) not in v2_said:
            assert any(s["tick"] == tick and s["kind"] == STRATEGY_CUES[cue] for s in strategy), ("strategy without its trace", e)
    return dict(comparisons=len(rows), comparison_kinds=sorted(int(r["kind"]) for r in rows),
                strategy=dict(sorted(collections.Counter(int(s["kind"]) for s in strategy).items())))


def next_intensity(state, row):
    """Mirror of RaceCommentary::FIntensity::Next (CommentaryMemory.h): (tier, reason, floor)."""
    tier, old, at = state if state else (1, None, None)
    gap, reason = row["gap"], 0
    if row["event"]:
        tier, reason = 2, 3
    elif 0 <= gap < .3 - 1e-9:
        tier, reason = 2, 2
    elif old is not None and gap >= 0 and old >= 0 and old - gap >= .1 - 1e-9:
        tier, reason = min(2, tier + 1), 1
    elif old is not None and gap >= 0 and old >= 0 and gap - old >= .3 - 1e-9:
        tier, reason = max(0, tier - 1), 4
    elif at is not None and row["tick"] - at >= 90 * 60:
        tier, reason = max(0, tier - 1), 5
    floor = int(bool(row["closing"]) and tier < 1)
    return (1 if floor else tier), reason, floor


def validate_intensity(data, events, name):
    """Stage 3 K of docs/commentary/design-contract-2.md, over one uninterrupted race."""
    state, rows = {}, data["voice_intensity"]
    said = {(e["tick"], e["cue"]): e for e in events}
    for r in rows:
        pair = frozenset((r["front"], r["back"]))
        assert len(pair) == 2 and 0 not in pair, ("intensity without a pair", r)
        was = state.get(pair)
        assert (r["tier"], r["reason"], r["floor"]) == next_intensity(was, r), ("intensity disagrees with the rule", was, r)
        assert abs(r["tier"] - (was[0] if was else 1)) < 2 or r["reason"] in (2, 3), ("two steps at once", was, r)
        state[pair] = (r["tier"], r["gap"], r["tick"])
        if r["cue"] < 0:
            continue
        cue = name[r["cue"]]
        assert (r["tick"], r["cue"]) in said, ("intensity of a line nobody said", r)
        assert r["said"] == (2 if cue in HOT_GATED else 0 if cue in ("CastBattleCalm", "CastPressureCalm") else 1), ("wrong voice in the trace", r)
        assert r["said"] < 2 or r["tier"] == 2 or (cue == "CastGapDownHot" and r["closing"]), ("hot without reason", r)
        assert r["said"] > 0 or r["tier"] == 0, ("calm without reason", r)
    graded = {i for i, n in name.items() if n in BATTLE_CUES + PRESSURE_CUES}
    traced = {(r["tick"], r["cue"]) for r in rows}
    # An older bank has only the plain lines; otherwise a plain one is for tier 1, or for tier 2 too soon after a hot call.
    if any(name[e["cue"]] in ("CastBattleCalm", "CastBattleHot", "CastPressureCalm", "CastPressureHot") for e in events):
        for e in events:
            assert e["cue"] not in graded or (e["tick"], e["cue"]) in traced, ("battle line without its intensity", e)
        hot = [e["tick"] for e in events if name[e["cue"]] in HOT_GATED + ("CastSpin",)]
        for r in rows:
            if r["cue"] in graded and r["said"] == 1:
                spacing = 12 if r["closing"] else 20
                assert r["tier"] == 1 or (r["tier"] == 2 and any(0 < r["tick"] - t < spacing * 60 for t in hot)), ("plain voice without reason", r)
    lines = [r for r in rows if r["cue"] in graded]
    return dict(intensity_rows=len(rows), battle_voices=dict(sorted(collections.Counter(int(r["said"]) for r in lines).items())),
                tier_reasons=dict(sorted(collections.Counter(int(r["reason"]) for r in rows).items())))


GRID_TOPICS = {0: ("CastGridDry", "CastGridWet"), 1: ("CastGridFormat5", "CastGridFormat8"), 2: ("CastGridPair",), 3: ("CastGridBio",),
               4: ("CastSeriesOpen", "CastSeriesFinale", "CastSeriesPole", "CastSeriesGrid", "CastSeriesTight")}


def validate_grid(data, name, announcer):
    """Stage 3 Q: what is said before the race. announcer: (first frame, last frame) of each announcement."""
    events = [e for e in data["voice_cast"] if e["tick"] < 0]
    rows = data["voice_grid"]
    assert len(rows) == len(events) <= 2, ("more than two lines before the race", len(rows), len(events))
    assert len({r["part"] for r in rows}) == len(rows) == len({r["topic"] for r in rows}), ("the same place or topic twice", rows)
    cut = {c["until"] for c in data["voice_grid_cut"]}
    for r, e in zip(rows, events):
        assert r["tick"] == e["tick"] and r["cue"] == e["cue"] and name[e["cue"]] in GRID_TOPICS[r["topic"]], ("line without its trace", r, e)
        end = r["tick"] + e["samples"] / 800
        assert abs(r["end"] - end) <= 1 and end <= r["until"] + 1 <= -90 + 1, ("too long for its place", r, end)
        assert not any(a < end and r["tick"] < b for a, b in announcer), ("over the announcer", r, announcer)
        assert e["car"] == (r["shown"] if r["topic"] == 3 else 0) and (r["topic"] != 3 or (r["shown"] > 0 and r["shown_left"] >= 1)), ("a driver who is not shown", r)
        if r["topic"] == 2:
            setups = {s["car"]: s["position"] for s in data["voice_storyline"] if s["step"] == 1 and s["kind"] == 2}
            assert setups == {r["first"]: r["place"], r["next"]: r["place"] + 1} and e["slot"] == r["place"] - 1 and e["slot2"] == r["place"], ("the wrong pair", r, setups)
    return dict(before_the_race=[name[e["cue"]] for e in events], cut=len(cut))


SERIES_POINTS = (25, 18, 15, 12, 10, 8, 6, 4, 2, 1)


def series_table(races):
    """races: per race {car: (position, retired)}. The cars in championship order and their points."""
    points, wins = collections.Counter(), collections.Counter()
    for race in races:
        for car, (position, out) in race.items():
            points[car] += SERIES_POINTS[position - 1] if not out and 1 <= position <= 10 else 0
            wins[car] += position == 1 and not out
    return sorted(range(1, 25), key=lambda c: (-points[c], -wins[c], c)), points


def validate_series(data, name):
    """Stage 4 S: every series line, worked out again from the saved results and the order at its moment."""
    said = [e for e in data["voice_cast"] if name[e["cue"]].startswith("CastSeries")]
    rows = data["voice_series"]
    assert [(e["tick"], e["cue"]) for e in said] == [(r["tick"], r["cue"]) for r in rows], ("series line without its trace", said, rows)
    if not data["voice_series_state"]:
        assert not rows, ("series talk without a series", rows)
        return {}
    state = data["voice_series_state"][0]
    done, length = state["races"], state["length"]
    past = [{} for _ in range(done)]
    for p in data["voice_series_past"]:
        past[p["race"] - 1][p["car"]] = (p["position"], p["dnf"])
    pairs = {frozenset((p["a"], p["b"])): p for p in data["voice_series_pair"]}
    table, points = series_table(past)
    winner = next((e["car"] for e in data["voice_cast"] if name[e["cue"]] == "CastWinner"), 0)
    met = []
    for e, r in zip(said, rows):
        cue = name[r["cue"]]
        order = {o["car"]: (o["position"], o["dnf"]) for o in data["voice_series_order"] if o["tick"] == r["tick"]}
        after = series_table(past + [order])[0][0] if order else 0
        if cue == "CastSeriesOpen":
            ok = done == 0
        elif cue == "CastSeriesFinale":
            ok = done == length - 1
        elif cue in ("CastSeriesPole", "CastSeriesGrid"):
            place = order[table[0]][0]
            ok = done > 0 and r["car"] == table[0] and ((cue == "CastSeriesPole") == (place == 1)) and (place == 1 or e["slot"] == place - 1)
        elif cue == "CastSeriesTight":
            ok = done > 0 and points[table[0]] - points[table[1]] < 25
        elif cue in ("CastSeriesRivals", "CastSeriesTraded"):
            pair = frozenset((r["car"], r["car2"]))
            p = pairs.get(pair, dict(contacts=0, passes_ab=0, passes_ba=0))
            ok = pair not in met and pair == {e["air_car"], e["air_car2"]} and (
                p["contacts"] > 0 if cue == "CastSeriesRivals" else p["contacts"] == 0 and p["passes_ab"] > 0 and p["passes_ba"] > 0)
            met.append(pair)
        elif cue == "CastSeriesProvisional":
            ok = done > 0 and after == r["car"] == e["car"] != table[0]
        elif cue == "CastSeriesChampion":
            ok = done == length - 1 and after == r["car"]
        else:
            want = "CastSeriesWinLead" if after == winner else "CastSeriesSameLead" if done and after == table[0] else "CastSeriesNewLead"
            ok = done < length - 1 and order[winner] == (1, 0) and cue == want and after == r["car"]
        assert ok, ("series line disagrees with the results", cue, r, table[:3], after)
    assert len(met) <= 2 and sum(name[r["cue"]] == "CastSeriesProvisional" for r in rows) <= 1, ("too much series talk", rows)
    return dict(races_before=done, said=[name[r["cue"]] for r in rows])


def announcements(path):
    text = path.read_text(encoding="utf-8-sig")
    return [(int(m[1]), int(m[1]) + float(m[7]) * 60) for m in PA_LINE.finditer(text)]


def validate_variety(data, indices):
    """Stage 1 and 2 of the commentary variety contract, for traces whose calls carry scored=1."""
    name = {v: k for k, v in indices.items()}
    events = [e for e in data["voice_cast"] if e["mode"] == 2 and not e.get("replay", 0)]
    if not any(e.get("scored", 0) for e in events):
        return {}
    facts = {}
    for f in data["voice_compose"]:
        facts.setdefault(f["tick"], f)
    pair_said, gap_said = {}, {}
    for e in events:
        cue, tick = name[e["cue"]], e["tick"]
        pair = frozenset((e.get("air_car", 0), e.get("air_car2", 0)))
        if cue in PAIR_TALK and 0 not in pair and len(pair) == 2:
            last = pair_said.get(pair)
            assert last is None or tick - last >= 60 * 60, ("same pair talked about within 60 s", e)
            pair_said[pair] = tick
        if cue == "CastGapChasing" and tick in facts and 0 not in pair:
            value = facts[tick]["value"]
            before = gap_said.get(pair)
            if before:
                then, old = before
                changed = abs(value - old) >= .3 - 1e-6 or gap_band(value) != gap_band(old) or tick - then >= 180 * 60
                assert changed, ("the same gap said again unchanged", e)
            gap_said[pair] = (tick, value)
        if cue in ("CastGapChasing", "CastAskBattle", "CastGapDown", "CastGapUp", "CastProjectCatch", "CastGapDownHot") and 0 not in pair:
            gap_said.setdefault(pair, (tick, facts[tick]["value"] if tick in facts else -1))
    # Predictions: made once, judged later; the "right" and "wrong" lines follow their own judgement within 20 s.
    made = [p for p in data["voice_predict"] if p["result"] == 2]
    judged = [p for p in data["voice_predict"] if p["result"] in (1, -1)]
    assert len(made) <= 2, ("more than two predictions", made)
    for j in judged:
        assert any(m["chaser"] == j["chaser"] and m["front"] == j["front"] and m["tick"] < j["tick"] for m in made), ("judged without a prediction", j)
        if j["result"] == 1:
            assert j["chaser_pos"] < j["front_pos"], ("right without the pass", j)
        else:
            assert j["tick"] >= j["due"] and j["chaser_pos"] > j["front_pos"], ("wrong too early or after the pass", j)
    for e in events:
        cue = name[e["cue"]]
        if cue in ("CastPredictRight", "CastPredictWrong"):
            want = 1 if cue == "CastPredictRight" else -1
            # A prediction that runs out with other cars between the two is settled in silence; only the spoken
            # "wrong" needs the two still next to each other.
            assert any(j["result"] == want and 0 <= e["tick"] - j["tick"] <= 20 * 60 and
                       (want == 1 or j["chaser_pos"] == j["front_pos"] + 1) for j in judged), ("prediction line without its outcome", e)
        if cue == "CastPredictMove":
            assert any(m["tick"] == e["tick"] for m in made), ("prediction line without its trace", e)
    # Storylines: a payoff needs its setup, 120 s before, and a better position.
    setups = {s["car"]: s for s in data["voice_storyline"] if s["step"] == 1}
    for s in data["voice_storyline"]:
        if s["step"] == 2:
            setup = setups.get(s["car"])
            assert setup and s["tick"] - setup["tick"] >= 120 * 60 and s["position"] < setup["position"], ("payoff without a setup", s)
            assert s["position"] <= 3 or s["position"] <= setup["position"] - 2, ("payoff for too small a climb", s)
    for e in events:
        if name[e["cue"]] == "CastStoryPayoff":
            assert any(s["step"] == 2 and s["tick"] == e["tick"] for s in data["voice_storyline"]), ("payoff line without its trace", e)
    # Projections: the laps said are the laps the gaps give.
    for pj in data["voice_project"]:
        # The trace prints the gaps to 0.001 s, so a value on the edge may round to the next lap.
        near = {laps_to_catch(pj["gap"] + a, pj["gap_lap_ago"] + b, pj["to_go"]) for a in (-.0005, 0, .0005) for b in (-.0005, 0, .0005)}
        assert pj["laps"] in near, ("projection disagrees with the gaps", pj)
    # Driver of the day: four places or more from the grid.
    for d in data["voice_driver_of_day"]:
        assert d["gain"] >= 4 and d["grid"] - d["position"] == d["gain"], ("driver of the day without the climb", d)
    compared = validate_compare(data, events, name)
    compared.update(validate_intensity(data, events, name))
    if data["voice_cast"][0]["tick"] < 0:
        assert data["voice_grid"], ("speech before the race without its trace", data["voice_cast"][0])
    # Asides: three at most, never within 60 s after an incident call.
    asides = [e for e in events if name[e["cue"]] == "CastAside"]
    assert len(asides) <= 3, ("too many asides", len(asides))
    incident_ticks = [e["tick"] for e in events if name[e["cue"]] in INCIDENT_CUES or name[e["cue"]] == "CastContact"]
    for a in asides:
        assert not any(0 <= a["tick"] - t < 60 * 60 for t in incident_ticks), ("aside right after an incident", a)
    named = [e for e in events if e.get("named", 0) or e.get("callout", 0)]
    return dict(scored_picks=len(data["voice_topic_score"]), predictions=len(made), judged=len(judged),
                payoffs=sum(s["step"] == 2 for s in data["voice_storyline"]), projections=len(data["voice_project"]),
                asides=len(asides), name_first_share=round(len(named) / max(1, len(events)), 3), **compared)


def validate_bios(data, events, name, indices):
    """B1-B8 of docs/driver-backstories.md."""
    bios = data["voice_bio"]
    casts = [e for e in events if name[e["cue"]] == "CastBio"]
    assert len(casts) == len(bios), ("voice_cast CastBio and voice_bio differ in number", len(casts), len(bios))
    if not bios:
        return
    import driver_bios
    import render_race_speech as rs
    ranks = driver_bios.pool_ranks(rs.POOL_NATION)
    green = next((e["tick"] for e in events if name[e["cue"]] in ("RaceGreen", "RaceGreenWet")), events[0]["tick"])
    cars, pools, notes, last = set(), set(), set(), None
    assert len(bios) <= 4, ("too many bios", len(bios))
    others = [e["tick"] for e in events if name[e["cue"]] in ("CastFromNation", "CastTeam", "CastStartedFrom")]
    for b, c in zip(bios, casts):
        assert (b["tick"], b["car"]) == (c["tick"], c["car"]), ("bio trace and call differ", b, c)
        assert c["car"] in (c["air_car"], c["air_car2"]), ("bio of a car off air", b)
        assert c.get("phase", 1) == 1, ("bio outside the middle phase", b)
        assert b["tick"] - green >= 90 * 60, ("bio before 90 s", b)
        assert b["car"] not in cars and b["pool"] not in pools, ("driver told twice", b)
        assert last is None or b["tick"] - last >= 90 * 60, ("bios too close", b)
        assert all(abs(b["tick"] - t) >= 45 * 60 for t in others), ("bio too close to a background call", b)
        n, r = ranks[b["pool"] - 1]
        assert b["kind"] == driver_bios.bio_kind(b["seed"], b["pool"] - 1), ("wrong story kind", b)
        assert b["option"] == driver_bios.option_for(n, r, b["kind"]), ("wrong option", b)
        key = (b["kind"], b["option"], b["wording"])
        assert b["wording"] in (1, 2) and key not in notes, ("repeated note", b)
        cars.add(b["car"]); pools.add(b["pool"]); notes.add(key); last = b["tick"]


def self_test(indices):
    """The invariants must reject the mistakes they are there for."""
    def event(tick, name, reply=0):
        return dict(tick=tick, mode=1, cue=indices[name], reply=reply, car=5, samples=48000, rms=.1)

    def rejected(events):
        data = collections.defaultdict(list, voice_cast=events)
        try:
            validate_radio(data, indices)
        except AssertionError:
            return True
        return False

    assert not rejected([event(0, "RadioNumGapAhead"), event(2100, "RadioNumGapBehind")])
    assert rejected([event(0, "RadioNumGapAhead"), event(2094, "RadioNumGapBehind")]), "34.9 s spacing accepted"
    assert rejected([event(0, "RadioAlongside"), event(120, "RadioPassed", 1)]), "reply after alongside accepted"
    assert rejected([event(0, "RadioClear", 1)]), "reply on a clear call accepted"
    wrong = dict(tick=2100, car=5, opponent=3, direction=-1, gap_s=1.5, trend=-1, prev_gap_s=1.0, prev_tick=0,
                 cue=indices["RadioNumGapAheadDown"])
    first = dict(wrong, tick=0, gap_s=1.0, trend=0, prev_gap_s=-1, prev_tick=-1, cue=indices["RadioNumGapAhead"])
    data = collections.defaultdict(list, voice_cast=[event(0, "RadioNumGapAhead"), event(2100, "RadioNumGapAheadDown")],
                                   voice_fact=[first, wrong])
    off_air = collections.defaultdict(list, voice_note=[dict(tick=0, car=5, kind=1)], voice_cast=[
        dict(event(90, "CastMoment"), mode=2, air_car=7, air_car2=0)])
    try:
        validate_broadcast(off_air, indices)
        raise RuntimeError("off-air incident call accepted")
    except AssertionError:
        pass
    def broadcast_accepted(notes, events):
        try:
            validate_broadcast(collections.defaultdict(list, voice_note=notes, voice_cast=events), indices)
        except AssertionError:
            return False
        return True

    cast = lambda tick, name, **kw: dict(dict(tick=tick, mode=2, cue=indices[name], car=5, samples=4800, rms=.1,
                                              air_car=5, air_car2=3, slot=-1), **kw)
    fact=dict(tick=600, sim_tick=600, id=9, phase=0, kind=3, car=5, opp=3, fact=599, known=600, rule=3)
    said=dict(fact,tick=660,sim_tick=660,air=1,cue=indices["CastStewardFive"])
    good=collections.defaultdict(list,voice_cast=[cast(660,"CastStewardFive")],
        voice_steward=[said],voice_steward_fact=[fact],voice_steward_config=[dict(enabled=1,hide=0)])
    validate_stewards(good,indices)
    def steward_reject(**changes):
        altered=collections.defaultdict(list,good)
        altered.update(changes)
        try: validate_stewards(altered,indices)
        except AssertionError: return True
        return False
    assert steward_reject(voice_steward_fact=[dict(fact,known=661)]), "future sanction accepted"
    cam=dict(id=fact["id"],kind=fact["kind"],car=fact["car"],known=fact["known"],sim_tick=660,until=700)
    valid_cam=collections.defaultdict(list,good);valid_cam["voice_steward_camera"]=[cam];validate_stewards(valid_cam,indices)
    assert steward_reject(voice_steward_camera=[dict(cam,known=661)]), "future camera request accepted"
    assert steward_reject(voice_steward_camera=[cam,cam]), "duplicate camera accepted"
    assert steward_reject(voice_steward=[dict(said,air=0)]), "off-air sanction accepted"
    assert steward_reject(voice_steward=[dict(said,kind=4)]), "wrong sanction accepted"
    assert steward_reject(voice_steward_config=[dict(enabled=1,hide=1)]), "hidden sanction accepted"
    assert steward_reject(voice_steward_contact=[dict(sim_tick=661,car=3,opp=5)]), "duplicate contact accepted"
    assert steward_reject(voice_steward=[said,dict(said,tick=3000,sim_tick=3000)],voice_cast=[cast(660,"CastStewardFive"),cast(3000,"CastStewardFive")]), "repeat accepted"
    assert steward_reject(voice_cast=[cast(660,"CastStewardFive"),cast(670,"RaceFinish")]), "raw winner accepted"
    assert steward_reject(venue_pa=[dict(tick=700,cue="winner")]), "raw PA winner accepted"
    winner=dict(cast(700,"CastWinner"),car=0,air_car=0)
    assert steward_reject(voice_cast=[cast(660,"CastStewardFive"),winner],
        voice_steward_seal=[dict(tick=700,car=0)],voice_steward_result=[dict(tick=700,car=0,sealed=1)]), "zero winner accepted"
    touch = [dict(tick=0, car=5, kind=CONTACT, car2=3)]
    assert broadcast_accepted(touch, [cast(60, "CastContact")]), "contact on air rejected"
    assert not broadcast_accepted(touch, [cast(60, "CastContact", air_car2=0)]), "contact with one car off air accepted"
    assert not broadcast_accepted([dict(tick=0, car=5, kind=YELLOW)] * 2, [cast(60, "CastYellow"), cast(2000, "CastYellow")]), \
        "yellow twice accepted"
    fills = lambda gap, phase: [cast(0, "CastQuiet", phase=phase), cast(gap * 60, "CastBigMover", phase=phase)]
    assert broadcast_accepted([], fills(16, 2)) and not broadcast_accepted([], fills(16, 1)), "fill spacing by phase"
    radio = lambda tick, **kw: cast(tick, "RadioPush", **dict(dict(insert=5, follow=indices["CastRadioPush"]), **kw))
    assert broadcast_accepted([], [radio(0), radio(3600)]), "inserts a minute apart rejected"
    assert not broadcast_accepted([], [radio(0), radio(3000)]), "inserts too close accepted"
    assert not broadcast_accepted([], [radio(0, insert=0)]), "team radio without its car accepted"
    lap = dict(tick=0, cue=indices["CastRecapTime"], car=5, slot=97, value=92.4)
    recap = cast(0, "CastRecapTime", slot=97, slot2=132, slot3=164)
    try:
        validate_broadcast(collections.defaultdict(list, voice_compose=[lap], voice_cast=[recap]), indices)
    except AssertionError as error:
        raise AssertionError("1:32.4 read as 1:32.4 rejected") from error
    try:
        validate_broadcast(collections.defaultdict(list, voice_compose=[dict(lap, value=93.4)], voice_cast=[recap]), indices)
        raise RuntimeError("1:33.4 read as 1:32.4 accepted")
    except AssertionError:
        pass
    # Incident replays: a note of the same car and moment, only claims the clip shows, no name, three at most.
    replay = lambda **kw: dict(dict(live=30., start=16.5, end=23.5, swap=20., car=5, opp=0, kind=1, cue=indices["CastReplaySpin"]), **kw)
    spin = dict(tick=1200, car=5, kind=1, minor=0)
    def replays_accepted(rows, notes, said=()):
        try:
            validate_replays(collections.defaultdict(list, voice_replay=rows, voice_note=notes, replay_cast=list(said)), indices)
        except AssertionError:
            return False
        return True
    assert replays_accepted([replay()], [spin]), "spin replay rejected"
    assert not replays_accepted([replay(car=6)], [spin]), "replay of a car without a note accepted"
    assert not replays_accepted([replay(live=22.)], [spin]), "footage that was not live yet accepted"
    assert not replays_accepted([replay()] * 4, [spin]), "four incident replays accepted"
    moving = replay(cue=indices["CastReplaySpinOn"])
    assert not replays_accepted([moving], [spin]), "underway without the end of the spin accepted"
    assert replays_accepted([moving], [spin, dict(tick=1380, car=5, kind=4, minor=0)]), "underway with the end of the spin rejected"
    assert not replays_accepted([replay()], [spin], [dict(callout=1, car=5)]), "a name over a replay accepted"
    import driver_bios, render_race_speech as rs
    n0, r0 = driver_bios.pool_ranks(rs.POOL_NATION)[4]
    seed = 1812594824
    kind = driver_bios.bio_kind(seed, 4)
    bio = lambda tick, **kw: dict(dict(tick=tick, car=5, pool=5, kind=kind, option=driver_bios.option_for(n0, r0, kind),
                                       wording=1, lead=1, seed=seed), **kw)
    green = cast(0, "RaceGreen", car=0)
    def bio_accepted(rows, events):
        casts = [cast(b["tick"], "CastBio", phase=1, car=b["car"]) for b in rows]
        try:
            validate_broadcast(collections.defaultdict(list, voice_bio=rows, voice_cast=[green] + casts + events), indices)
        except AssertionError:
            return False
        return True
    assert bio_accepted([bio(6000)], []), "valid bio rejected"
    assert not bio_accepted([bio(3000)], []), "bio before 90 s accepted"
    assert not bio_accepted([bio(6000), bio(6000 + 3600, car=6, pool=6)], []), "bios 60 s apart accepted"
    assert not bio_accepted([bio(6000), bio(20000)], []), "same driver twice accepted"
    assert not bio_accepted([bio(6000, option=(bio(0)["option"] + 1) % 8)], []), "wrong option accepted"
    vis = lambda tick, v1, v2: dict(tick=tick, dt=1 / 60, start=100, cue=indices["CastClosing"], r2=4, vis1=v1, vis2=v2)
    seen = screen_match(collections.defaultdict(list, voice_vis=[vis(t, 1, 1) for t in range(100, 200)]), indices)
    half = screen_match(collections.defaultdict(list, voice_vis=[vis(t, 1, int(t < 150)) for t in range(100, 200)]),
                        indices)
    assert seen[0]["matched"] and not half[0]["matched"] and half[0]["coverage"] == 0.5, "screen match arithmetic"
    def variety_accepted(**tables):
        try:
            validate_variety(collections.defaultdict(list, **tables), indices)
        except AssertionError:
            return False
        return True
    scored = lambda tick, name, **kw: cast(tick, name, **dict(dict(scored=1), **kw))
    gap = lambda tick, value: dict(tick=tick, cue=indices["CastGapChasing"], car=5, slot=30, value=value)
    assert variety_accepted(voice_cast=[scored(0, "CastGapChasing"), scored(3700, "CastGapChasing")],
                            voice_compose=[gap(0, .8), gap(3700, .4)]), "a changed gap rejected"
    assert not variety_accepted(voice_cast=[scored(0, "CastGapChasing"), scored(3700, "CastGapChasing")],
                                voice_compose=[gap(0, .8), gap(3700, .7)]), "the same gap twice accepted"
    assert not variety_accepted(voice_cast=[scored(0, "CastOnAirBattle"), scored(3000, "CastAskBattle")]), "same pair within 60 s accepted"
    made = dict(tick=100, chaser=5, front=3, made=100, due=4600, result=2, chaser_pos=4, front_pos=3)
    right = dict(made, tick=900, result=1, chaser_pos=3, front_pos=4)
    assert variety_accepted(voice_cast=[scored(100, "CastPredictMove"), scored(1000, "CastPredictRight")], voice_predict=[made, right]), \
        "a settled prediction rejected"
    assert not variety_accepted(voice_cast=[scored(100, "CastPredictMove"), scored(1000, "CastPredictRight")],
                                voice_predict=[made, dict(right, chaser_pos=4, front_pos=3)]), "right without the pass accepted"
    assert not variety_accepted(voice_cast=[scored(1000, "CastPredictWrong")], voice_predict=[made]), "wrong without a judgement accepted"
    split = dict(made, tick=4600, result=-1, chaser_pos=5, front_pos=3)
    assert variety_accepted(voice_cast=[scored(100, "CastPredictMove")], voice_predict=[made, split]), "a silent split rejected"
    assert not variety_accepted(voice_cast=[scored(100, "CastPredictMove"), scored(4700, "CastPredictWrong")], voice_predict=[made, split]), \
        "wrong said after the two were split accepted"
    assert variety_accepted(voice_cast=[scored(100, "CastPredictMove"), scored(4700, "CastPredictWrong")],
                            voice_predict=[made, dict(split, chaser_pos=4)]), "a spoken miss rejected"
    setup = dict(tick=0, car=5, kind=1, step=1, position=9, grid=12)
    payoff = dict(tick=8000, car=5, kind=1, step=2, position=3, setup_position=9, setup_tick=0)
    assert variety_accepted(voice_cast=[scored(8000, "CastStoryPayoff")], voice_storyline=[setup, payoff]), "payoff rejected"
    assert not variety_accepted(voice_cast=[scored(8000, "CastStoryPayoff")], voice_storyline=[payoff]), "payoff without setup accepted"
    assert variety_accepted(voice_cast=[scored(0, "CastQuiet")], voice_project=[dict(tick=0, car=5, front=3, gap=1.2, gap_lap_ago=1.8, laps=2, to_go=5)])
    assert not variety_accepted(voice_cast=[scored(0, "CastQuiet")], voice_project=[dict(tick=0, car=5, front=3, gap=1.2, gap_lap_ago=1.3, laps=2, to_go=5)]), \
        "projection from a slow closing rate accepted"
    # Stage 2 I: the car behind (5) is 0.2 s and 0.15 s quicker into Turn 3 than the car in front (3).
    def lap(k, f_in, f_time, b_in, b_time, **kw):
        row = {"fin": f_in, "fout": f_in + f_time, "ftop": 60., "fbrake": 80., "bin": b_in, "bout": b_in + b_time, "btop": 60., "bbrake": 80.}
        return {f"{n}{k}": v for n, v in dict(row, **kw).items()}
    corner = dict(tick=13000, kind=1, cue=0, corner=3, part=1, front=3, back=5, value=-.15, **lap(0, 12000., 300., 12050., 291.), **lap(1, 6000., 300., 6060., 288.))
    compare_ok = lambda row, cue="CastCornerGain", car=5: variety_accepted(voice_cast=[scored(13000, cue, car=car)], voice_corner_compare=[row])
    assert compare_ok(corner), "a corner gained twice rejected"
    assert not compare_ok(corner, "CastCornerLose"), "the wrong way round accepted"
    assert not compare_ok(corner, car=3), "the wrong car accepted"
    assert not compare_ok(dict(corner, **lap(1, 6000., 300., 6060., 312.))), "gained once and lost once accepted"
    assert not compare_ok(dict(corner, **lap(1, 6000., 300., 5990., 288.))), "the other order a lap ago accepted"
    assert not compare_ok(dict(corner, value=-.05, **lap(0, 12000., 300., 12050., 297.))), "0.05 s accepted"
    assert not variety_accepted(voice_cast=[scored(13000, "CastCornerGain", car=5)]), "a comparison without its trace accepted"
    straight = dict(corner, kind=2, corner=0, part=3, value=7.2, **lap(0, 12000., 300., 12050., 291., btop=62.), **lap(1, 6000., 300., 6060., 288., btop=63.))
    assert compare_ok(straight, "CastStraightBehind"), "a faster straight rejected"
    assert not compare_ok(dict(straight, **lap(0, 12000., 300., 12040., 291., btop=62.)), "CastStraightBehind"), "top speed in the tow accepted"
    late = dict(corner, kind=3, value=6., **lap(0, 12000., 300., 12050., 291., bbrake=86.), **lap(1, 6000., 300., 6060., 288., bbrake=90.))
    assert compare_ok(late, "CastBrakeLater"), "later braking rejected"
    assert not compare_ok(dict(late, bbrake1=-2.), "CastBrakeLater"), "braking point unknown but accepted"
    # Stage 2 H: before and after are seconds car a is ahead of car b; a stopped first.
    stops = dict(tick=9000, kind=1, cue=0, car=5, a=5, b=3, before=-.8, both_m=20., after=.5, apart=1.)
    talk_ok = lambda row, cue, car=5: variety_accepted(voice_cast=[scored(row["tick"], cue, car=car)], voice_strategy=[row])
    assert talk_ok(stops, "CastUndercut"), "undercut rejected"
    assert not talk_ok(dict(stops, before=.3), "CastUndercut"), "undercut by the car that was in front accepted"
    assert not talk_ok(dict(stops, both_m=-15.), "CastUndercut"), "a pass after the exit credited to the stop"
    assert talk_ok(dict(stops, car=3, before=.8, both_m=-20., after=-.5), "CastOvercut", 3), "overcut rejected"
    assert not talk_ok(dict(stops, apart=.004), "CastUndercut"), "two cars in together told as a strategy"
    assert talk_ok(dict(stops, before=.8), "CastPitSame"), "unchanged order rejected"
    # Strategy v2 uses the new verified two-lap record; no legacy immediate-exit trace is inferred.
    v2 = dict(tick=9000, kind=4, cue=indices["CastUndercut"], car=5, event=7, before=-.8, after=.5, verified=1, count=1)
    assert variety_accepted(voice_cast=[scored(9000, "CastUndercut", car=5)], voice_strategy_v2=[v2]), "verified strategy v2 rejected"
    assert not variety_accepted(voice_cast=[scored(9000, "CastUndercut", car=5)], voice_strategy_v2=[dict(v2, verified=0)]), "unverified strategy v2 accepted"
    assert not variety_accepted(voice_cast=[scored(9000, "CastUndercut", car=5), scored(9100, "CastUndercut", car=5)], voice_strategy_v2=[v2, dict(v2,tick=9100,count=2)]), "same v2 event again after seek accepted"
    fit = dict(tick=9000, kind=2, cue=indices["CastStrategySecondCompound"], car=5, event=11, count=1)
    assert variety_accepted(voice_cast=[scored(9000, "CastStrategySecondCompound", car=5)], voice_strategy_v2=[fit]), "actual fit v2 rejected"
    assert not variety_accepted(voice_cast=[scored(9000, "CastStrategySecondCompound", car=5)]), "strategy v2 cue without trace accepted"
    seven = [dict(fit,tick=9000+i*1200,event=11+i,count=i+1) for i in range(7)]
    assert not variety_accepted(voice_cast=[scored(r["tick"], "CastStrategySecondCompound", car=5) for r in seven], voice_strategy_v2=seven), "seventh strategy line accepted"
    fresh = dict(tick=9000, kind=2, cue=0, car=5, other=3, stint=1, other_stint=4)
    assert talk_ok(fresh, "CastFresherTyres") and not talk_ok(dict(fresh, stint=2), "CastFresherTyres"), "tyre laps"
    pace = dict(tick=9000, kind=3, cue=0, car=5, mode=2, changed=8400, now_mode=2, push=1)
    assert talk_ok(pace, "CastPacePush") and not talk_ok(dict(pace, now_mode=1), "CastPacePush"), "pace mode"
    assert not variety_accepted(voice_cast=[scored(8500, "RadioPush", car=5, insert=5), scored(9000, "CastPacePush", car=5)], voice_strategy=[pace]), \
        "a pace change told after the radio accepted"
    # Stage 3 K: the pair 3-5 closes in from 1.2 s; the hot line needs the second step.
    level = lambda tick, gap, tier, reason, name="CastOnAirBattle", said=1, **kw: dict(dict(
        tick=tick, front=3, back=5, tier=tier, reason=reason, floor=0, said=said, gap=gap, event=0, closing=0, cue=indices[name]), **kw)
    def level_ok(*rows):
        return variety_accepted(voice_cast=[scored(r["tick"], {v: k for k, v in indices.items()}[r["cue"]]) for r in rows if r["cue"] >= 0], voice_intensity=list(rows))
    hot = level(4000, 1.1, 2, 1, "CastBattleHot", 2)
    assert level_ok(level(0, 1.2, 1, 0), hot), "a closing battle rejected"
    assert not level_ok(level(0, 1.2, 1, 0), dict(hot, gap=1.15)), "hot after 0.05 s accepted"
    assert not level_ok(level(0, 1.2, 1, 0), level(4000, 1.1, 2, 1), level(9000, .9, 2, 1, "CastBattleHot", 2)), "a plain line at tier 2 with the hot voice free accepted"
    assert not level_ok(level(0, 1.2, 1, 0), level(4000, 1.6, 0, 4), level(9000, 1.6, 0, 0, "CastBattleCalm", 0)), "a plain line at tier 0 accepted"
    assert level_ok(level(0, .2, 2, 2, "CastBattleHot", 2), level(4000, .6, 1, 4), level(8000, 1., 0, 4, "CastBattleCalm", 0)), "cooling down rejected"
    assert not level_ok(level(0, 1.2, 1, 0), level(4000, 1.6, 0, 4, "CastBattleCalm", 0, closing=1)), "calm in the closing laps accepted"
    assert level_ok(level(0, 1.2, 1, 0), level(4000, 0., 2, 3, event=1, cue=-1), hot | dict(tick=4600, gap=.2, reason=2)), "a pass rejected"
    # Stage 3 Q.
    def grid_ok(row, samples=80000, said_by=((-1320, -1100),), **tables):
        e = cast(row["tick"], {v: k for k, v in indices.items()}[row["cue"]], car=row.pop("car", 0), samples=samples, slot=row.get("place", 0) - 1, slot2=row.get("place", 0))
        try:
            validate_grid(collections.defaultdict(list, voice_cast=[e], voice_grid=[dict(row, end=row["tick"] + samples / 800)], **tables), {v: k for k, v in indices.items()}, said_by)
        except AssertionError:
            return False
        return True
    dry = dict(tick=-1060, part=1, topic=0, cue=indices["CastGridDry"], until=-732, shown=0, shown_left=0)
    assert grid_ok(dict(dry)), "a line between the announcements rejected"
    assert not grid_ok(dict(dry, tick=-1110)), "a line over the announcer accepted"
    assert not grid_ok(dict(dry), samples=300000), "a line into the second announcement accepted"
    bio = dict(dry, tick=-450, part=2, topic=3, cue=indices["CastGridBio"], until=-90, shown=1, shown_left=2.5, car=1)
    assert grid_ok(dict(bio)) and not grid_ok(dict(bio, shown=0)), "a driver off the picture"
    pair = dict(dry, topic=2, cue=indices["CastGridPair"], place=4, first=4, next=5)
    picked = [dict(tick=-1060, car=c, kind=2, step=1, position=c) for c in (4, 5)]
    assert grid_ok(dict(pair), voice_storyline=picked) and not grid_ok(dict(pair), voice_storyline=picked[:1]), "the pair picked out"
    # Stage 4 S: car 2 won the only race before car 1; now 1 wins and 2 retires.
    def series_ok(cue, car, races=1, car2=0, order=None, pair=None, slot=0):
        names = {v: k for k, v in indices.items()}
        line = dict(cast(500, cue, car=car, slot=slot), air_car=car, air_car2=car2)
        results = [dict(race=n + 1, car=c, position={1: 2, 2: 1}.get(c, c), dnf=0) for n in range(races) for c in range(1, 25)]
        now = [dict(tick=500, car=c, position=(order or {}).get(c, c), dnf=0) for c in range(1, 25)]
        try:
            validate_series(collections.defaultdict(list, voice_cast=[cast(400, "CastWinner", car=1), line], voice_series_past=results, voice_series_order=now,
                                                    voice_series_state=[dict(races=races, length=5)], voice_series_pair=[pair] if pair else [],
                                                    voice_series=[dict(tick=500, cue=indices[cue], car=car, car2=car2)]), names)
        except AssertionError:
            return False
        return True
    assert series_ok("CastSeriesWinLead", 1) and not series_ok("CastSeriesNewLead", 1) and not series_ok("CastSeriesSameLead", 2), "the lead after the race"
    assert series_ok("CastSeriesOpen", 0, races=0) and not series_ok("CastSeriesOpen", 0) and not series_ok("CastSeriesFinale", 0), "the round"
    assert series_ok("CastSeriesGrid", 2, slot=1) and not series_ok("CastSeriesPole", 2) and not series_ok("CastSeriesGrid", 2, slot=2), "the leader's grid place"
    assert series_ok("CastSeriesProvisional", 1) and not series_ok("CastSeriesProvisional", 2), "the lead as they run"
    assert series_ok("CastSeriesChampion", 2, races=4) and not series_ok("CastSeriesChampion", 1, races=4), "the champion"
    touched, traded = dict(a=3, b=4, passes_ab=1, passes_ba=0, contacts=1), dict(a=3, b=4, passes_ab=1, passes_ba=1, contacts=0)
    assert series_ok("CastSeriesRivals", 4, car2=3, pair=touched) and not series_ok("CastSeriesRivals", 4, car2=3, pair=traded), "rivals"
    assert series_ok("CastSeriesTraded", 4, car2=3, pair=traded) and not series_ok("CastSeriesTraded", 4, car2=3, pair=dict(traded, passes_ba=0)), "traded places"
    assert not variety_accepted(voice_cast=[scored(0, "CastSpin"), scored(1200, "CastAside")]), "aside after a spin accepted"
    assert laps_to_catch(1.5, 1.8, 6) == 5 and laps_to_catch(.2, 1.0, 5) == -1
    try:
        validate(data, 1, indices)
    except AssertionError:
        print("self-test: OK")
        return
    raise AssertionError("wrong trend sign accepted")


def validate(data, mode, indices, *, require_story=False):
    validate_stewards(data, indices)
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
        validate_radio(data, indices)
    cast = {(e["tick"], e["car"], e["cue"]) for e in events}
    graded = {"CastOnAirBattle": BATTLE_CUES, "CastLeadPressure": PRESSURE_CUES}
    story_names = {
        (1, 1): "RadioClosing", (1, 3): "RadioAlongside", (1, 4): "RadioClear",
        (2, 1): "CastClosing", (2, 2): "CastLeadPressure", (2, 3): "CastPackBattle", (2, 4): "CastLeadClear", (2, 6): "CastOnAirBattle",
    }
    for e in data["voice_story"]:
        assert e["car"] > 0 and e["opponent"] > 0 and e["car"] != e["opponent"] and e["gap_m"] >= 0
        told = story_names[e["mode"], e["beat"]]
        assert any((e["tick"], e["car"], indices[n]) in cast for n in graded.get(told, (told,)))
    if require_story and mode == 2:
        assert data["voice_story"], "matched live-camera probe had no battlefield analysis"
    heard = {}
    for e in data["voice_fact"]:
        assert e["direction"] in (-1, 1) and e["car"] != e["opponent"] and 0.15 <= e["gap_s"] < 9.5
        assert (e["tick"], e["car"], e["cue"]) in cast
        previous = heard.get((e["car"], e["direction"]))
        if e["trend"]:
            assert previous and previous["opponent"] == e["opponent"], ("trend without a previous report", e)
            assert e["prev_tick"] == previous["tick"] and e["tick"] - previous["tick"] <= 120 * 60
            moved = slot_seconds(gap_slot(e["gap_s"])) - slot_seconds(gap_slot(previous["gap_s"]))
            assert moved * e["trend"] > 0, ("trend says the opposite of the numbers", previous, e)
            # Logs round to 1 ms; allow 1 ms tolerance at the numeric threshold.
            assert abs(e["gap_s"] - previous["gap_s"]) + .001 >= max(.40, previous["gap_s"]*.25)
        heard[e["car"], e["direction"]] = e


PA_LINE = re.compile(r'venue_pa tick=(-?\d+) cue=(\w+) wording=(\d+) car=(\d+) number=(\d+) late=(\d) seconds=([\d.]+) clips=(\d+) en="(.*?)" ja="(.*?)"')


def read_venue_pa(trace, screens, manifest):
    """The announcer's lines, the raw recording rows of -SimAppVenueScreenTrace (one frame a second) and the bank."""
    lines = [dict(tick=int(m[1]), cue=m[2], wording=int(m[3]), car=int(m[4]), number=int(m[5]), late=int(m[6]),
                  seconds=float(m[7]), clips=int(m[8]), en=m[9], ja=m[10])
             for m in PA_LINE.finditer(trace.read_text(encoding="utf-8-sig"))]
    frames = {}
    for row in screens.read_text(encoding="utf-8-sig").splitlines():
        f = row.split(",")
        if f[0] == "raw":
            frames.setdefault(int(f[2]), {})[int(f[3]) + 1] = dict(
                position=int(f[4]), laps=int(f[5]), s=float(f[6]), run=int(f[8]), pit=int(f[9]))
    return lines, frames, json.loads(manifest.read_text(encoding="utf-8"))["cues"]


def crossings(frames, length):
    """car -> [(frame of a line crossing, laps after it)], placed between the one-second rows by distance."""
    out = collections.defaultdict(list)
    ticks = sorted(frames)
    for a, b in zip(ticks, ticks[1:]):
        if b - a > 60:
            continue
        for car, now in frames[b].items():
            was = frames[a].get(car)
            if was and now["laps"] == was["laps"] + 1:
                before, after = length - was["s"], now["s"]
                out[car].append((a + (b - a) * before / max(before + after, 1e-6), now["laps"]))
    return out


def validate_venue_pa(lines, frames, bank, race_laps, length, *, require_all=True):
    """Every fact the announcer states against the raw recording, plus spacing, wording rounds and captions."""
    assert lines, "the announcer said nothing"
    ticks = sorted(frames)
    crossed = crossings(frames, length)
    flag = min((t for rows in crossed.values() for t, laps in rows if laps == race_laps + 1), default=None)

    def rows_near(tick, back=60, ahead=60):
        return [frames[t] for t in ticks if tick - back <= t <= tick + ahead]

    quiet, used, last = -10 ** 9, collections.defaultdict(set), {}
    for e in lines:
        where = (e["tick"], e["cue"], e["en"])
        assert e["tick"] >= quiet, ("starts within a second of the line before", where)
        quiet = e["tick"] + (e["seconds"] + 1.0) * 60 - 2   # the traced length is rounded to 0.01 s
        gap = {"lead_change": 20, "retired": 20, "fastest_lap": 60, "leader_pits": 60, "notice": 25}.get(e["cue"], 0)
        assert e["tick"] - last.get(e["cue"], -10 ** 9) >= gap * 60, ("too soon after the same moment", where)
        last[e["cue"]] = e["tick"]
        # No wording repeats until the moment's wordings are used up.
        wordings = bank[e["cue"]]
        if len(used[e["cue"]]) >= len(wordings):
            used[e["cue"]].clear()
        assert e["wording"] not in used[e["cue"]], ("wording repeated", where)
        used[e["cue"]].add(e["wording"])
        # The caption is the sentence that is read: same bank row, all slots filled with the traced values.
        row = wordings[e["wording"]]
        slots = [p for p in row["parts"] if p.startswith("{")]
        assert e["clips"] == len(row["parts"]) + sum({"{car}": 1, "{n}": 0}.get(p, 2 if e["number"] >= 600 else 1) for p in slots), where
        pattern = lambda text: re.sub(r"\\\{(\w+)\\\}", lambda m: {"car": rf"(?:#{e['car']} .+|{e['car']}号車 .+)", "n": str(e["number"]),
                                      "time": rf"(?:{e['number'] // 600}:{e['number'] // 10 % 60:02d}\.{e['number'] % 10}|{e['number'] // 600}分{e['number'] // 10 % 60:02d}秒{e['number'] % 10})"}[m[1]],
                                      re.escape(text))
        assert re.fullmatch(pattern(row["en"]), e["en"]) and re.fullmatch(pattern(row["ja"]), e["ja"]), ("caption", where)
        cue, near = e["cue"], rows_near(e["tick"])
        if cue.startswith("grid_"):
            grid = frames[min(ticks)]
            assert e["tick"] < 0, where
            if "{n}" in row["en"]:
                assert e["number"] == race_laps, where
            if "{car}" in row["en"]:
                assert grid[e["car"]]["position"] == (2 if "second" in row["en"] else 1), where
            continue
        assert near, ("no recorded row near", where)
        leaders = {car for rows in near for car, c in rows.items() if c["position"] == 1}
        if cue == "start":
            assert 120 <= e["tick"] <= 120 + 10 * 60 and (row["late"] or e["tick"] <= 120 + 3 * 60 + 1), where
        elif cue in ("laps_to_go", "final_lap"):
            to_go = {race_laps - rows[car]["laps"] + 1 for rows in near for car in leaders if rows[car]["position"] == 1}
            assert (1 if cue == "final_lap" else e["number"]) in to_go, where
        elif cue == "lead_change":
            assert e["car"] in leaders, where
        elif cue == "retired":
            assert any(rows[e["car"]]["run"] != 0 for rows in near), where
        elif cue == "leader_pits":
            assert any(rows[e["car"]]["pit"] != 0 for rows in rows_near(e["tick"], 9 * 60)), where
        elif cue == "fastest_lap":
            times = {}
            for car, passes in crossed.items():
                for (t0, _), (t1, laps) in zip(passes, passes[1:]):
                    if laps >= 3 and t1 <= e["tick"] + 1:   # from the second lap on, as the game counts them
                        times.setdefault(car, []).append((t1 - t0) / 60)
            assert e["car"] in times, where
            best = min(t for rows in times.values() for t in rows)
            mine = min(times[e["car"]], key=lambda t: abs(t - e["number"] / 10))
            assert abs(mine - e["number"] / 10) <= .15 and mine <= best + .1, (where, mine, best)
        elif cue in ("winner", "second", "third"):
            place = {"winner": 1, "second": 2, "third": 3}[cue]
            assert flag is not None and e["tick"] >= flag - 1, where
            order = sorted((next((t for t, laps in rows if t >= flag - 1), 10 ** 9), car) for car, rows in crossed.items())
            laps_then = {car: max((laps for t, laps in rows), default=0) for car, rows in crossed.items()}
            full = [car for _, car in order if laps_then[car] >= race_laps + 1]
            assert full[place - 1] == e["car"], (where, full[:3])
        elif cue in ("thanks", "notice"):
            assert flag is not None and e["tick"] >= flag + (40 if cue == "thanks" else 70) * 60 - 1, where
    said = collections.Counter(e["cue"] for e in lines)
    if require_all:
        for cue in ("start", "laps_to_go", "final_lap", "winner", "second", "third", "thanks"):
            assert said[cue], ("never said", cue)
    return dict(said)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--baseline", nargs=2, type=pathlib.Path, metavar=("CAST", "RADIO"))
    cli.add_argument("--candidate", nargs=2, type=pathlib.Path, metavar=("CAST", "RADIO"))
    cli.add_argument("--radio", type=pathlib.Path, help="Check one full radio trace against the variety targets")
    cli.add_argument("--broadcast", type=pathlib.Path, help="Print the measurements of one full broadcast trace")
    cli.add_argument("--venue-pa", nargs=2, type=pathlib.Path, metavar=("VOICE", "SCREENS"),
                     help="Check the venue announcer: a voice trace and the -SimAppVenueScreenTrace of the same run")
    cli.add_argument("--same-as", type=pathlib.Path, metavar="VOICE", help="With --venue-pa: a second run that must say the same at the same ticks")
    cli.add_argument("--bank", type=pathlib.Path, default=ROOT / "build/venue-pa/pa-manifest.json")
    cli.add_argument("--laps", type=int, default=5)
    cli.add_argument("--length", type=float, default=4139.087, help="Lap length in metres")
    cli.add_argument("--self-test", action="store_true")
    cli.add_argument("--seconds", type=float, default=160)
    cli.add_argument("--require-story", action="store_true")
    args = cli.parse_args()
    indices = cue_indices()
    if args.venue_pa:
        lines, frames, bank = read_venue_pa(*args.venue_pa, args.bank)
        for e in lines:
            print(f"{e['tick'] / 60:8.1f} s  {e['cue']:<12} {e['en']}  /  {e['ja']}")
        print("venue PA:", validate_venue_pa(lines, frames, bank, args.laps, args.length))
        if args.same_as:
            other = read_venue_pa(args.same_as, args.venue_pa[1], args.bank)[0]
            assert lines == other, [(a, b) for a, b in zip(lines, other) if a != b][:3] or (len(lines), len(other))
            print("the second run says the same at the same ticks")
        return
    if args.self_test:
        self_test(indices)
        return
    if args.broadcast:
        data = read(args.broadcast, 10 ** 9)
        validate_broadcast(data, indices)
        print("where:", validate_where(data, indices))
        validate_topics(data, indices)
        print(validate_replays(data, indices))
        print("variety:", validate_variety(data, indices))
        print("series:", validate_series(data, {v: k for k, v in indices.items()}))
        print("before the race:", validate_grid(data, {v: k for k, v in indices.items()}, announcements(args.broadcast)))
        print("invariants: OK")
        print(broadcast_metrics(data, indices))
        if data["voice_vis"]:
            print("screen match:", match_metrics(screen_match(data, indices)))
        return
    if args.radio:
        data = read(args.radio, 10 ** 9)
        validate(data, 1, indices)
        print("invariants: OK")
        raise SystemExit(0 if acceptance(data, indices) else 1)
    if not args.baseline or not args.candidate:
        cli.error("--baseline and --candidate, --radio, --broadcast or --self-test is required")
    for mode, mode_name, before, after in zip((2, 1), ("broadcast", "radio"), args.baseline, args.candidate):
        print(mode_name)
        for label, path in (("baseline", before), ("candidate", after)):
            data = read(path, int(args.seconds * 60))
            print(label, summary(data, mode, indices, int(args.seconds * 60)))
            if label == "candidate":
                validate(data, mode, indices, require_story=args.require_story)


if __name__ == "__main__":
    main()
