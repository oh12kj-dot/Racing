"""Render the venue public-address (PA) announcer bank (venue-liveliness stage 3, 2026-12-21).

The PA is a separate voice from the broadcast commentary: the circuit's own loudspeakers, heard in the venue
and quieter under the commentary. Every line states only what the recording shows (the start, the laps to go,
the final lap, a lead change, the fastest lap so far, a leading car entering the pit lane, a retirement, the
first three at the finish, the closing thanks). Each moment has at least four wordings; the game picks one by
the frame and the race seed, never repeats a wording until the moment's wordings are used up, and builds the
named lines from a car-number piece and a surname piece so they change with each race's roster.

Build tools: Python 3.10+, NumPy, kokoro-onnx==0.5.0 and FFmpeg (as render_race_speech.py).

  python tools/ue_build/render_venue_pa.py --check                   # tables only, needs NumPy
  python tools/ue_build/render_venue_pa.py --model-dir C:/path/to/models --out build/venue-pa

The packager copies the folder to Audio/PA when RACE_PA_ASSETS points at it (or build/venue-pa exists).
Without it the game keeps the two-line Windows-voice PA of build_race_pa.ps1.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import render_race_speech as speech  # noqa: E402  (POOL, spoken_number, write_wav, RATE)

VOICE = ("bm_lewis", "en-gb", 0.98)  # not used by any broadcast or radio role
assert VOICE[0] not in {v[0] for v in speech.VOICE.values()} | {v[0] for v in speech.FEMALE_VOICE.values()}

# Loudspeaker colour: narrow band, compressed, a short slap from the stands.
PA_FILTER = ("highpass=f=320,lowpass=f=3200,equalizer=f=1800:width_type=q:width=1.2:g=3,"
             "acompressor=threshold=0.09:ratio=3:attack=6:release=80,aecho=0.85:0.55:70|130:0.22|0.12")

# Moment -> wordings: (before, slot, after, Japanese). slot is "none", "car" (car number + surname) or "laps"
# (a number). The Japanese is the subtitle; {car} and {n} are filled in by the game.
LINES = {
    "start": [
        ("And they're away! The race at Aoyama Ring is underway.", "none", "", "スタート！青山リングのレースが始まりました。"),
        ("Lights out, and the race is on!", "none", "", "ライトが消えて、レース開始です！"),
        ("And away they go!", "none", "", "各車一斉にスタート！"),
        ("Here we go. The race has begun.", "none", "", "さあ、レースが始まりました。"),
        ("The race is on here at Aoyama Ring.", "none", "", "青山リング、レースがスタートしました。"),
    ],
    "laps_to_go": [
        ("", "laps", "laps to go.", "残り{n}周です。"),
        ("", "laps", "laps remaining.", "残りは{n}周。"),
        ("That's", "laps", "laps left in this race.", "このレースも残り{n}周となりました。"),
        ("Still", "laps", "laps to run.", "まだ{n}周残っています。"),
    ],
    "final_lap": [
        ("Final lap! One lap to go.", "none", "", "ファイナルラップ！残り1周です。"),
        ("The leader starts the final lap.", "none", "", "トップがファイナルラップに入りました。"),
        ("Last lap here at Aoyama Ring!", "none", "", "青山リング、最終ラップです！"),
        ("This is the final lap!", "none", "", "これがファイナルラップです！"),
    ],
    "lead_change": [
        ("We have a new leader:", "car", "", "新しいトップは、{car}。"),
        ("", "car", "now leads the race.", "{car}がトップに立ちました。"),
        ("Into the lead goes", "car", "", "トップに浮上したのは{car}。"),
        ("And it's", "car", "at the front of the field.", "先頭は{car}です。"),
    ],
    "fastest_lap": [
        ("Fastest lap of the race so far for", "car", "", "ここまでのファステストラップは{car}。"),
        ("", "car", "sets the fastest lap.", "{car}がファステストラップを記録。"),
        ("A new best lap from", "car", "", "{car}がベストラップを更新。"),
        ("The quickest lap so far belongs to", "car", "", "ここまでの最速ラップは{car}です。"),
    ],
    "leader_pits": [
        ("", "car", "heads into the pit lane.", "{car}がピットレーンへ。"),
        ("Pit lane entry for", "car", "", "{car}、ピットインです。"),
        ("Coming in to the pits,", "car", "", "ピットに向かうのは{car}。"),
        ("", "car", "is in the pit lane.", "{car}はピットレーンに入りました。"),
    ],
    "retired": [
        ("", "car", "has retired from the race.", "{car}はリタイアとなりました。"),
        ("Retirement for", "car", "", "{car}、リタイアです。"),
        ("We have lost", "car", "from the race.", "{car}がレースを去りました。"),
        ("", "car", "is out of the race.", "{car}はここでレースを終えます。"),
    ],
    "winner": [
        ("", "car", "wins the race!", "{car}が優勝！"),
        ("And the winner is", "car", "", "優勝は{car}！"),
        ("Victory for", "car", "here at Aoyama Ring!", "青山リングを制したのは{car}！"),
        ("Across the line to win,", "car", "", "トップでチェッカーを受けたのは{car}。"),
    ],
    "second": [
        ("Second place,", "car", "", "2位は{car}。"),
        ("", "car", "finishes second.", "{car}が2位でフィニッシュ。"),
        ("Runner-up,", "car", "", "準優勝は{car}。"),
        ("In second,", "car", "", "2番手は{car}です。"),
    ],
    "third": [
        ("Third place,", "car", "", "3位は{car}。"),
        ("", "car", "completes the podium.", "{car}が表彰台の最後の一枠をつかみました。"),
        ("On the last step of the podium,", "car", "", "表彰台の3段目は{car}。"),
        ("In third,", "car", "", "3番手は{car}です。"),
    ],
    "thanks": [
        ("Thank you for joining us at Aoyama Ring today.", "none", "", "本日は青山リングにお越しいただき、ありがとうございました。"),
        ("That's the end of the race. Please travel home safely.", "none", "", "レースは以上です。お気をつけてお帰りください。"),
        ("Thank you for your support today. We hope to see you again soon.", "none", "", "本日のご声援ありがとうございました。またのお越しをお待ちしています。"),
        ("The race is over. Thank you, everyone, for coming to Aoyama Ring.", "none", "", "レース終了です。青山リングにお越しの皆さま、ありがとうございました。"),
    ],
}
# The order mirrors FRaceVenuePA::ECue.
CUES = ["start", "laps_to_go", "final_lap", "lead_change", "fastest_lap", "leader_pits", "retired",
        "winner", "second", "third", "thanks"]
CARS = 24
LAP_NUMBERS = range(2, 31)
# Same rule as the broadcast bank: no causes or damage, no cautions the recording does not show.
BANNED = ("damage", "puncture", "contact", "crash", "collision", "safety car", "yellow", "mistake", "error",
          "engine", "spin", "flag", "penalty", "fault")


def check() -> int:
    assert list(LINES) == CUES, "LINES must follow ECue order"
    for cue, rows in LINES.items():
        assert len(rows) >= 4, f"{cue}: at least four wordings"
        assert len({(a, b, c) for a, b, c, _ in rows}) == len(rows), f"{cue}: duplicate wording"
        for before, slot, after, ja in rows:
            assert slot in ("none", "car", "laps"), cue
            assert before or after, cue
            assert (slot == "car") == ("{car}" in ja) and (slot == "laps") == ("{n}" in ja), (cue, ja)
            for word in BANNED:
                assert word not in (before + " " + after).lower(), (cue, word)
    assert len(speech.POOL) == 64
    return clip_count()


def clip_count() -> int:
    lines = sum(bool(b) + bool(a) for rows in LINES.values() for b, _, a, _ in rows)
    return lines + CARS + len(speech.POOL) + len(LAP_NUMBERS)


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--model-dir", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--check", action="store_true", help="Check the tables, print the clip count and exit")
    a = p.parse_args()
    count = check()
    if a.check:
        print(count)
        return 0
    if a.model_dir is None or a.out is None:
        p.error("--model-dir and --out are required")
    import onnxruntime as ort
    from kokoro_onnx import Kokoro
    a.out.mkdir(parents=True, exist_ok=True)
    k = Kokoro.from_session(ort.InferenceSession(str(a.model_dir / "kokoro-fp32.onnx"),
                                                 providers=["CPUExecutionProvider"]), str(a.model_dir / "voices.bin"))
    written = 0

    def render(name: str, text: str) -> str:
        nonlocal written
        samples, sr = k.create(text, voice=VOICE[0], lang=VOICE[1], speed=VOICE[2])
        raw = np.asarray(samples, dtype="<f4").tobytes()
        out = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(sr), "-ac", "1", "-i", "pipe:0",
                              "-af", PA_FILTER, "-ar", str(speech.RATE), "-f", "f32le", "pipe:1"],
                             input=raw, capture_output=True, check=True).stdout
        x = np.frombuffer(out, dtype="<f4").copy()
        active = np.flatnonzero(np.abs(x) > .01)
        if not len(active):
            raise RuntimeError(f"silent PA take: {text}")
        x = x[max(0, active[0] - 480):min(len(x), active[-1] + 2400)]
        x *= min(4.0, .30 / max(.02, float(np.sqrt(np.mean(x * x)))))
        x = .80 * np.tanh(x / .80)
        x[:240] *= np.linspace(0, 1, 240)
        x[-480:] *= np.linspace(1, 0, 480)
        speech.write_wav(a.out / name, x)
        written += 1
        return name

    manifest = {"version": 1, "rate": speech.RATE, "voice": VOICE[0], "cues": {}, "cars": {}, "surnames": {},
                "numbers": {}}
    for cue in CUES:
        rows = []
        for k_, (before, slot, after, ja) in enumerate(LINES[cue], start=1):
            rows.append({"pre": render(f"pa-{cue}-{k_}a.wav", before) if before else "",
                         "slot": slot,
                         "post": render(f"pa-{cue}-{k_}b.wav", after) if after else "",
                         "en": " ".join(x for x in (before, "{car}" if slot == "car" else "{n}" if slot == "laps" else "", after) if x),
                         "ja": ja})
        manifest["cues"][cue] = rows
    for car in range(1, CARS + 1):
        manifest["cars"][str(car)] = render(f"pa-car-{car}.wav", f"Car {speech.spoken_number(car)},")
    for i, (name, _) in enumerate(speech.POOL, start=1):
        manifest["surnames"][str(i)] = render(f"pa-sur-{i}.wav", name + ".")
    for n in LAP_NUMBERS:
        manifest["numbers"][str(n)] = render(f"pa-num-{n}.wav", speech.spoken_number(n).capitalize())
    (a.out / "pa-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=1), encoding="utf-8")
    if written != count:
        raise SystemExit(f"wrote {written} clips, expected {count}")
    print(f"{written} PA clips in {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
