"""Render the venue public-address (PA) announcer bank (venue-liveliness stage 3, 2026-12-21).

The PA is a separate voice from the broadcast commentary: the circuit's own loudspeakers, heard in the venue
and quieter under the commentary. Every line states only what the recording shows (the grid, the start, the laps to go,
the final lap, a lead change, the fastest lap so far, a leading car entering the pit lane, a retirement, the
first three at the finish), the closing thanks or a venue notice. Each moment has at least four wordings; the game picks one by
the frame and the race seed, never repeats a wording until the moment's wordings are used up, and builds the
named lines from a car-number piece and a surname piece so they change with each race's roster. Clip files are named
by a hash of their text, voice and filter, so a run renders only what changed.

Build tools: Python 3.10+, NumPy, kokoro-onnx==0.5.0 and FFmpeg (as render_race_speech.py).

  python tools/ue_build/render_venue_pa.py --check                   # tables only, needs NumPy
  python tools/ue_build/render_venue_pa.py --model-dir C:/path/to/models --out build/venue-pa

The packager copies the folder to Audio/PA when RACE_PA_ASSETS points at it (or build/venue-pa exists).
Without it the game keeps the two-line Windows-voice PA of build_race_pa.ps1.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "worktree"))
import content_lock  # noqa: E402
import render_race_speech as speech  # noqa: E402  (POOL, spoken_number, write_wav, RATE)

VOICE = ("bm_lewis", "en-gb", 0.98)  # not used by any broadcast or radio role
assert VOICE[0] not in {v[0] for v in speech.VOICE.values()} | {v[0] for v in speech.FEMALE_VOICE.values()}

RECIPE = 1  # raise when render() below changes the sound

# Loudspeaker colour: narrow band, compressed, a short slap from the stands.
PA_FILTER = ("highpass=f=320,lowpass=f=3200,equalizer=f=1800:width_type=q:width=1.2:g=3,"
             "acompressor=threshold=0.09:ratio=3:attack=6:release=80,aecho=0.85:0.55:70|130:0.22|0.12")

# Moment -> wordings: (English, Japanese subtitle). The game fills in {car} (car number + surname), {n} (a number of
# laps) and {time} (a lap time to the tenth: minutes, seconds, tenth) and reads the pieces between them.
LINES = {
    "start": [
        ("And they're away! The race at Aoyama Ring is underway.", "スタート！青山リングのレースが始まりました。"),
        ("Lights out, and the race is on!", "ライトが消えて、レース開始です！"),
        ("And away they go!", "各車一斉にスタート！"),
        ("Here we go. The race has begun.", "さあ、レースが始まりました。"),
        ("The race is on here at Aoyama Ring.", "青山リング、レースがスタートしました。"),
        ("We are racing here at Aoyama Ring.", "青山リング、レースが進行中です。"),
        ("The opening lap is underway.", "オープニングラップに入っています。"),
    ],
    "laps_to_go": [
        ("{n} laps to go.", "残り{n}周です。"),
        ("{n} laps remaining.", "残りは{n}周。"),
        ("That's {n} laps left in this race.", "このレースも残り{n}周となりました。"),
        ("Still {n} laps to run.", "まだ{n}周残っています。"),
    ],
    "final_lap": [
        ("Final lap! One lap to go.", "ファイナルラップ！残り1周です。"),
        ("The leader starts the final lap.", "トップがファイナルラップに入りました。"),
        ("Last lap here at Aoyama Ring!", "青山リング、最終ラップです！"),
        ("This is the final lap!", "これがファイナルラップです！"),
    ],
    "lead_change": [
        ("We have a new leader: {car}.", "新しいトップは、{car}。"),
        ("{car} now leads the race.", "{car}がトップに立ちました。"),
        ("Into the lead goes {car}.", "トップに浮上したのは{car}。"),
        ("And it's {car} at the front of the field.", "先頭は{car}です。"),
    ],
    "fastest_lap": [
        ("Fastest lap so far, {car}, {time}.", "ここまでのファステストラップは{car}、{time}。"),
        ("{car} sets the fastest lap, {time}.", "{car}がファステストラップを記録。{time}です。"),
        ("A new best lap of the race: {car}, {time}.", "レースのベストラップ更新、{car}、{time}。"),
        ("The best time so far is {time}, by {car}.", "ここまでの最速は{time}、{car}です。"),
    ],
    "leader_pits": [
        ("{car} heads into the pit lane.", "{car}がピットレーンへ。"),
        ("Pit lane entry for {car}.", "{car}、ピットインです。"),
        ("Coming in to the pits, {car}.", "ピットに向かうのは{car}。"),
        ("{car} is in the pit lane.", "{car}はピットレーンに入りました。"),
    ],
    "retired": [
        ("{car} has retired from the race.", "{car}はリタイアとなりました。"),
        ("Retirement for {car}.", "{car}、リタイアです。"),
        ("We have lost {car} from the race.", "{car}がレースを去りました。"),
        ("{car} is out of the race.", "{car}はここでレースを終えます。"),
    ],
    "winner": [
        ("{car} wins the race!", "{car}が優勝！"),
        ("And the winner is {car}.", "優勝は{car}！"),
        ("Victory for {car} here at Aoyama Ring!", "青山リングを制したのは{car}！"),
        ("Across the line to win, {car}.", "トップでチェッカーを受けたのは{car}。"),
    ],
    "second": [
        ("Second place, {car}.", "2位は{car}。"),
        ("{car} finishes second.", "{car}が2位でフィニッシュ。"),
        ("Runner-up, {car}.", "準優勝は{car}。"),
        ("In second, {car}.", "2番手は{car}です。"),
    ],
    "third": [
        ("Third place, {car}.", "3位は{car}。"),
        ("{car} completes the podium.", "{car}が表彰台の最後の一枠をつかみました。"),
        ("On the last step of the podium, {car}.", "表彰台の3段目は{car}。"),
        ("In third, {car}.", "3番手は{car}です。"),
    ],
    "thanks": [
        ("Thank you for joining us at Aoyama Ring today.", "本日は青山リングにお越しいただき、ありがとうございました。"),
        ("That's the end of the race. Please travel home safely.", "レースは以上です。お気をつけてお帰りください。"),
        ("Thank you for your support today. We hope to see you again soon.", "本日のご声援ありがとうございました。またのお越しをお待ちしています。"),
        ("The race is over. Thank you, everyone, for coming to Aoyama Ring.", "レース終了です。青山リングにお越しの皆さま、ありがとうございました。"),
    ],
    "notice": [
        ("All results will be shown on the results screen.", "結果は、リザルト画面でご確認いただけます。"),
        ("Please keep clear of the track and the pit lane.", "コースとピットレーンには立ち入らないでください。"),
        ("Please take your belongings with you when you leave.", "お帰りの際は、お忘れ物のないようご注意ください。"),
        ("Please walk carefully on the spectator banks.", "観客席の土手では、足元にご注意ください。"),
    ],
    "grid_open": [
        ("Welcome to Aoyama Ring. The cars are on the grid.", "青山リングへようこそ。各車、グリッドに並んでいます。"),
        ("Today's race is {n} laps.", "本日のレースは{n}周です。"),
    ],
    "grid_close": [
        ("On pole position, {car}.", "ポールポジションは{car}です。"),
        ("Starting from second on the grid, {car}.", "2番グリッドは{car}です。"),
        ("The start is moments away.", "まもなくスタートです。"),
    ],
}
# Start wordings that are still true some seconds after the green, when the opening commentary has finished.
LATE = {"start": {"Here we go. The race has begun.", "The race is on here at Aoyama Ring.",
                  "We are racing here at Aoyama Ring.", "The opening lap is underway."}}
# The order mirrors FRaceVenuePA::ECue.
CUES = ["start", "laps_to_go", "final_lap", "lead_change", "fastest_lap", "leader_pits", "retired",
        "winner", "second", "third", "thanks", "notice", "grid_open", "grid_close"]
CARS = 24
LAP_NUMBERS = range(2, 31)
# Same rule as the broadcast bank: no causes or damage, no cautions the recording does not show.
BANNED = ("damage", "puncture", "contact", "crash", "collision", "safety car", "yellow", "mistake", "error",
          "engine", "spin", "flag", "penalty", "fault")


SLOT = re.compile(r"(\{car\}|\{n\}|\{time\})")


def parts(text: str) -> list[str]:
    """The sentence as spoken pieces and slots, in order."""
    out = []
    for piece in SLOT.split(text):
        piece = piece.strip().lstrip(",.").strip()
        if piece:
            out.append(piece)
    return out


def check() -> int:
    assert list(LINES) == CUES, "LINES must follow ECue order"
    for cue, rows in LINES.items():
        # The two grid moments are read once per race and share five wordings.
        assert len(rows) >= (2 if cue.startswith("grid_") else 4), f"{cue}: too few wordings"
        assert len({en for en, _ in rows}) == len(rows), f"{cue}: duplicate wording"
        assert LATE.get(cue, set()) <= {en for en, _ in rows}, cue
        for en, ja in rows:
            assert sorted(SLOT.findall(en)) == sorted(SLOT.findall(ja)), (cue, ja)
            for word in BANNED:
                assert word not in en.lower(), (cue, word)
    assert LINES["grid_close"][1][0].startswith("Starting from second"), "FRaceVenuePA::DispatchGrid names second here"
    assert len(speech.POOL) == 64
    return len(set(clips().values()))


def clips() -> dict[tuple[str, str], str]:
    """(table, key) -> text to read. Sentence pieces are keyed by their own text."""
    out = {("line", p): p for rows in LINES.values() for en, _ in rows for p in parts(en) if not SLOT.match(p)}
    out |= {("cars", str(c)): f"Car {speech.spoken_number(c)}," for c in range(1, CARS + 1)}
    out |= {("surnames", str(i)): name + "." for i, (name, _) in enumerate(speech.POOL, start=1)}
    out |= {("numbers", str(n)): speech.spoken_number(n).capitalize() for n in LAP_NUMBERS}
    out |= {("minutes", str(n)): f"{speech.spoken_number(n).capitalize()} minute{'s' if n > 1 else ''}," for n in range(1, 4)}
    out |= {("seconds", str(n)): speech.spoken_number(n).capitalize() for n in range(60)}
    out |= {("tenths", str(n)): f"point {speech.spoken_number(n)}." for n in range(10)}
    return out


def file_name(text: str) -> str:
    """Named by what it holds: the text, the voice, the loudspeaker filter and the level rules below."""
    key = json.dumps([RECIPE, text, VOICE, PA_FILTER, speech.RATE])
    return f"pa-{hashlib.sha256(key.encode()).hexdigest()[:16]}.wav"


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
    content_lock.require(a.out)
    import onnxruntime as ort
    from kokoro_onnx import Kokoro
    a.out.mkdir(parents=True, exist_ok=True)
    k = Kokoro.from_session(ort.InferenceSession(str(a.model_dir / "kokoro-fp32.onnx"),
                                                 providers=["CPUExecutionProvider"]), str(a.model_dir / "voices.bin"))
    written = 0

    def render(text: str) -> str:
        nonlocal written
        name = file_name(text)
        if (a.out / name).exists():
            return name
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

    manifest = {"version": 2, "rate": speech.RATE, "voice": VOICE[0], "cues": {}, "cars": {}, "surnames": {},
                "numbers": {}, "minutes": {}, "seconds": {}, "tenths": {}}
    for (table, key), text in clips().items():
        name = render(text)
        if table != "line":
            manifest[table][key] = name
    for cue in CUES:
        manifest["cues"][cue] = [{"parts": [p if SLOT.match(p) else file_name(p) for p in parts(en)],
                                  "en": en, "ja": ja, "late": en in LATE.get(cue, set())} for en, ja in LINES[cue]]
    (a.out / "pa-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=1), encoding="utf-8")
    used = {file_name(text) for text in clips().values()}
    for old in a.out.glob("pa-*.wav"):
        if old.name not in used:
            old.unlink()
    print(f"{count} PA clips in {a.out}, {written} rendered now")
    return 0


if __name__ == "__main__":
    sys.exit(main())
