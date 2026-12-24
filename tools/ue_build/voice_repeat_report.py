"""Count how often the commentary repeats itself in a voice trace (docs/commentary/design-contract.md, stage 0).

Reads the voice_cast lines that -SimAppVoiceCastReport=<file> writes (broadcast and team radio), maps each (cue, wording)
to its English sentence with the tables in render_race_speech.py, and prints:
  - calls, speech share and the longest silence from green to the flag (broadcast)
  - the same sentence said again within 5 minutes, and the cues behind most of those repeats (top 10)
  - the share of broadcast calls that open with a car's name
  - the share of each kind of quiet-time fill
  - the same gap of the same pair said again without a real change
  - with --previous, the share of this race's sentences that the previous race already said

  py -I tools/ue_build/voice_repeat_report.py cast.txt [--previous earlier_cast.txt] [--json out.json]
  py -I tools/ue_build/voice_repeat_report.py --self-test

Only NumPy is needed (render_race_speech imports it). The script reads traces; it changes nothing.
"""
from __future__ import annotations

import argparse
import collections
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import render_race_speech as rs  # noqa: E402

FIELDS = re.compile(r"(\w+)=(-?\d+(?:\.\d+)?)")
TICKS = 60
WINDOW_S = 300
FILLS = ("CastGapChasing", "CastLeadingBy", "CastFastestRecap", "CastRecapTime", "CastBigMover", "CastQuiet", "CastQuietWet",
         "CastQuietLate", "CastAskBattle", "CastAskLate", "CastAskTyres", "CastFromNation", "CastTeam", "CastStartedFrom",
         "CastBio", "CastOnAirBattle", "CastGapDown", "CastGapUp", "CastRecallPass", "CastPassTally", "CastCornerHairpin",
         "CastCornerEsses", "CastCornerFast", "CastCornerMedium", "CastCornerStraight", "CastTalkCraft", "CastTalkTyres",
         "CastTalkTrack", "CastProjectCatch", "CastPredictMove", "CastPredictRight", "CastPredictWrong", "CastAside",
         "CastStoryPayoff", "CastStillToStop", "CastGapDownHot", "CastBattleCalm", "CastBattleHot")


def sentence(cue: int, wording: int) -> str:
    """The English of the first line of a cue's wording, as the bank holds it."""
    if not 0 <= cue < len(rs.CUES):
        return f"cue {cue}"
    takes = [rs.CUES[cue]] + [lines for lines, _ in rs.wordings(cue)]
    lines = takes[wording] if 0 <= wording < len(takes) else takes[0]
    return " / ".join(text for _, text, _ in lines)


def spoken(e) -> str:
    """What a call said. "Three laps to go." is cue 92 without its words, only the slot (60-65)."""
    if 60 <= e.get("slot", -1) <= 65 and rs.CUE_NAMES[e["cue"]] == "CastLeadingBy":
        return f"laps to go {e['slot'] - 58}"
    return sentence(e["cue"], e.get("wording", 0))


def read(path: pathlib.Path):
    rows = collections.defaultdict(list)
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        head = line.split(maxsplit=1)
        if not head or head[0] not in ("voice_cast", "voice_compose", "voice_topic_score"):
            continue
        rows[head[0]].append({k: float(v) if "." in v else int(v) for k, v in FIELDS.findall(line)})
    return rows


def report(rows, previous=None):
    name = rs.CUE_NAMES
    out = {}
    for mode, label in ((2, "broadcast"), (1, "radio")):
        calls = [e for e in rows["voice_cast"] if e.get("mode") == mode and not e.get("replay", 0)]
        if not calls:
            continue
        r = {"calls": len(calls)}
        last_at, repeats, avoidable = {}, [], 0
        for e in calls:
            text = spoken(e)
            before = last_at.get(text)
            if before is not None and e["tick"] - before <= WINDOW_S * TICKS:
                repeats.append((e["tick"], name[e["cue"]], text, round((e["tick"] - before) / TICKS, 1)))
                # Avoidable: another wording of the same cue had not been said in the last five minutes.
                every = {sentence(e["cue"], w) for w in range(1 + len(rs.wordings(e["cue"])))}
                avoidable += any(e["tick"] - last_at.get(t, -WINDOW_S * TICKS * 2) > WINDOW_S * TICKS for t in every)
            last_at[text] = e["tick"]
        r["same_sentence_within_5_min"] = len(repeats)
        r["avoidable_repeats"] = avoidable
        r["repeat_cues_top10"] = collections.Counter(c for _, c, _, _ in repeats).most_common(10)
        r["repeat_examples"] = repeats[:8]
        r["cues_top10"] = [(name[c], n) for c, n in collections.Counter(e["cue"] for e in calls).most_common(10)]
        r["distinct_sentences"] = len({spoken(e) for e in calls})
        if mode == 2:
            ends = [(e["tick"], e["tick"] + e["samples"] / 800) for e in calls]
            green = next((e["tick"] for e in calls if name[e["cue"]] in ("RaceGreen", "RaceGreenWet") or name[e["cue"]].startswith("CastOpen")),
                         calls[0]["tick"])
            finish = next((e["tick"] for e in calls if name[e["cue"]].startswith("RaceFinish")), ends[-1][1])
            covered = sum(max(0., min(b, finish) - max(a, green)) for a, b in ends)
            gaps = [nxt[0] - cur[1] for cur, nxt in zip(ends, ends[1:]) if cur[1] >= green and nxt[0] <= finish]
            r["speech_share"] = round(covered / max(1, finish - green), 3)
            r["longest_silence_s"] = round(max(gaps, default=0) / TICKS, 1)
            named = [e for e in calls if e.get("callout", 0) or e.get("named", 0)]
            r["name_first_share"] = round(len(named) / len(calls), 3)
            fills = [name[e["cue"]] for e in calls if name[e["cue"]] in FILLS and not spoken(e).startswith("laps to go")]
            r["fill_kind_share"] = {k: round(v / max(1, len(fills)), 3) for k, v in collections.Counter(fills).most_common()}
            facts = {f["tick"]: f["value"] for f in rows["voice_compose"]}
            said, unchanged = {}, 0
            for e in calls:
                if name[e["cue"]] != "CastGapChasing" or e["tick"] not in facts:
                    continue
                pair = frozenset((e.get("air_car", 0), e.get("air_car2", 0)))
                value = facts[e["tick"]]
                if pair in said:
                    then, old = said[pair]
                    band = lambda s: 0 if s < .5 else 1 if s < 1 else 2 if s < 2 else 3
                    if abs(value - old) < .3 and band(value) == band(old) and e["tick"] - then < 180 * TICKS:
                        unchanged += 1
                said[pair] = (e["tick"], value)
            r["same_gap_unchanged"] = unchanged
            if rows["voice_topic_score"]:
                r["scored_picks"] = len(rows["voice_topic_score"])
        if previous is not None:
            before = {spoken(e) for e in previous["voice_cast"] if e.get("mode") == mode}
            now = [spoken(e) for e in calls]
            r["share_heard_last_race"] = round(sum(t in before for t in now) / len(now), 3)
        out[label] = r
    return out


def self_test():
    cue = rs.CUE_NAMES.index
    cast = lambda tick, c, w=0, **kw: dict(dict(tick=tick, mode=2, cue=cue(c), wording=w, samples=96000, car=3, air_car=3, air_car2=4), **kw)
    rows = collections.defaultdict(list, voice_cast=[
        cast(0, "RaceGreen"), cast(600, "CastGapChasing", 0, callout=1), cast(2100, "CastGapChasing", 0),
        cast(30000, "CastGapChasing", 1), cast(40000, "RaceFinish")],
        voice_compose=[dict(tick=600, value=.8), dict(tick=2100, value=.75), dict(tick=30000, value=.4)])
    r = report(rows)["broadcast"]
    assert r["same_sentence_within_5_min"] == 1, r
    assert r["same_gap_unchanged"] == 1, r
    assert r["name_first_share"] == .2, r
    assert r["longest_silence_s"] > 400, r
    r2 = report(rows, previous=rows)["broadcast"]
    assert r2["share_heard_last_race"] == 1.0, r2
    print("voice_repeat_report self-test: OK")


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("trace", nargs="?", type=pathlib.Path)
    cli.add_argument("--previous", type=pathlib.Path, help="the trace of the race before, for the cross-race share")
    cli.add_argument("--json", type=pathlib.Path, help="also write the numbers here")
    cli.add_argument("--self-test", action="store_true")
    a = cli.parse_args()
    if a.self_test:
        self_test()
        return
    if not a.trace:
        cli.error("a trace or --self-test is required")
    out = report(read(a.trace), read(a.previous) if a.previous else None)
    print(json.dumps(out, ensure_ascii=False, indent=1))
    if a.json:
        a.json.write_text(json.dumps(out, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
