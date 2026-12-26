"""Run the commentary races of docs/commentary-phase456.md 11.1 and tabulate them (docs/commentary/notes.md).

Each race plays at a fixed 1/60 s step without a picture (-nullrhi -benchmark -fps=60), after the whole recording has
been computed. The speed of the PC therefore cannot change what is said. A Shipping build ignores the fixed step, so the
races use the editor build: --project is a folder with RaceSpectator.uproject, its built Binaries and Content, and the
SimAssets folder of a package (the voices). Every run has its own user folder, so the
saved opening and the lines heard in earlier races start empty, unless --profile names a shared one.

  py -I tools/ue_build/commentary_matrix.py run  --project <folder> --out target/commentary/after [--extra="-SimAppNoTopicScore"]
  py -I tools/ue_build/commentary_matrix.py table target/commentary/before target/commentary/after
"""
from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import pathlib
import subprocess
import sys
import time
import wave

HERE = pathlib.Path(__file__).resolve().parent
EDITOR = "C:/Program Files/Epic Games/UE_5.8/Engine/Binaries/Win64/UnrealEditor.exe"
MAP = "/Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode"
SEEDS = (1812594824, 1, 2, 3)
LAPS = (5, 8)
# Without the version the engine deletes the file at the start, and the captions (which keep the voices on) with it.
INI = """[/Script/Engine.GameUserSettings]
Version=5

[RaceSpectator.Audio]
Muted=False

[RaceSpectator.Speech]
TeamRadio=True
Commentary=True

[RaceSpectator.Subtitles]
English=True
Japanese=True
"""


def race(project, out, seed, laps, mode, extra, profile, wav):
    # Not resolve(): with several starts at once it can return an extended-length path, and the engine then ignores the user folder.
    folder = pathlib.Path(os.path.abspath(out / f"{mode}-{laps}-{seed}"))
    folder.mkdir(parents=True, exist_ok=True)
    user = pathlib.Path(os.path.abspath(profile)) if profile else folder / "user"
    ini = user / "Saved/Config/WindowsEditor/GameUserSettings.ini"
    if not ini.is_file():
        ini.parent.mkdir(parents=True, exist_ok=True)
        ini.write_text(INI, encoding="utf-8")
    trace = folder / "cast.txt"
    trace.unlink(missing_ok=True)
    # The leader needs about 85 s a lap; the wrap-up and the saved memory end 115 s after the flag.
    seconds = 600 if laps == 5 else 860
    script = f"pause;waitframes:{seconds * 60};play;" + ("key:I;" if mode == "radio" else "") + f"waitplay:{seconds - 5};quit"
    args = [EDITOR, str(project / "RaceSpectator.uproject"), MAP, "-game", "-nullrhi", "-benchmark", "-fps=60", "-unattended",
            "-nosound", "-nosplash", "-ddc=InstalledNoZenLocalFallback", f"-abslog={folder / 'run.log'}", f"-UserDir={user}", f"-SimAppSeed={seed}", f"-SimAppLaps={laps}", f"-SimAppSeconds={seconds}",
            "-SimAppVenueWalls", f"-SimAppVoiceCastReport={trace}", f"-SimAppOut={folder}", f"-SimAppScript={script}", *extra]
    if wav:
        args += [f"-SimAppAudioCapture={folder / 'mix.wav'}", f"-SimAppAudioCaptureSeconds={seconds}"]
    began = time.time()
    try:
        code = subprocess.run(args, timeout=3600).returncode
    except subprocess.TimeoutExpired:
        code = "timeout"
    if wav and (folder / "mix.wav").is_file():
        heard(folder / "mix.wav")
    spoken = trace.is_file() and "\nvoice_cast cue=" in "\n" + trace.read_text(encoding="utf-8", errors="replace")
    return dict(run=folder.name, exit=code, wall_s=round(time.time() - began), trace=spoken)


def heard(path):
    """Refuse a capture without sound: the longest quiet stretch of a race is far below a minute."""
    with wave.open(str(path)) as w:
        size, data = w.getframerate() * w.getnchannels() * w.getsampwidth(), w.readframes(w.getnframes())
    silent = sum(not any(data[i:i + size]) for i in range(0, len(data), size))
    if silent > 60:
        raise SystemExit(f"{path}: {silent} s of the capture are silent")


def run(a):
    out = pathlib.Path(a.out)
    jobs = [(seed, laps, mode) for mode in a.modes.split(",") for laps in a.laps for seed in a.seeds]
    extra = a.extra.split() if a.extra else []
    failed = False
    with concurrent.futures.ThreadPoolExecutor(1 if a.profile else a.jobs) as pool:
        for done in pool.map(lambda j: race(pathlib.Path(os.path.abspath(a.project)), out, *j, extra, a.profile, a.wav), jobs):
            print(json.dumps(done), flush=True)
            failed |= done["exit"] != 0 or not done["trace"]
    sys.exit(failed)


def check(folder):
    trace = folder / "cast.txt"
    call = lambda script, *more: subprocess.run([sys.executable, "-I", str(HERE / script), *more], capture_output=True, text=True, encoding="utf-8")
    radio = folder.name.startswith("radio")
    checked = call("check_voice_semantics.py", "--radio" if radio else "--broadcast", str(trace))
    (folder / "check.txt").write_text(checked.stdout + checked.stderr, encoding="utf-8")
    counted = call("voice_repeat_report.py", str(trace), "--json", str(folder / "repeat.json"))
    row = json.loads((folder / "repeat.json").read_text(encoding="utf-8")) if counted.returncode == 0 else {}
    row = row.get("radio" if radio else "broadcast", {})
    error = [line for line in checked.stderr.splitlines() if line.strip()]
    return dict(ok="invariants: OK" in checked.stdout, exit=checked.returncode, error=error[-1][:160] if error else "", **row)


def table(a):
    for name in a.folders:
        print(f"== {name}")
        for folder in sorted(p for p in pathlib.Path(name).iterdir() if (p / "cast.txt").is_file()):
            r = check(folder)
            fills = r.get("fill_kind_share", {})
            top = max(fills.items(), key=lambda kv: kv[1], default=("-", 0))
            print(f"{folder.name:24} ok={r['ok']} exit={r['exit']} calls={r.get('calls')} repeat5={r.get('same_sentence_within_5_min')} avoidable={r.get('avoidable_repeats')} "
                  f"samegap={r.get('same_gap_unchanged')} name={r.get('name_first_share')} topfill={top[0]}:{top[1]} "
                  f"share={r.get('speech_share')} silence={r.get('longest_silence_s')} {r['error']}")


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = cli.add_subparsers(dest="command", required=True)
    r = sub.add_parser("run")
    r.add_argument("--project", required=True)
    r.add_argument("--out", required=True)
    r.add_argument("--extra", default="", help="more switches, separated by spaces; write --extra=\"-SimApp...\"")
    r.add_argument("--modes", default="broadcast,radio")
    r.add_argument("--seeds", type=int, nargs="+", default=SEEDS)
    r.add_argument("--laps", type=int, nargs="+", default=LAPS)
    r.add_argument("--jobs", type=int, default=2)
    r.add_argument("--profile", help="one user folder for every race, run one after another (what earlier races said is kept)")
    r.add_argument("--wav", action="store_true", help="also write the whole mix")
    t = sub.add_parser("table")
    t.add_argument("folders", nargs="+")
    a = cli.parse_args()
    run(a) if a.command == "run" else table(a)


if __name__ == "__main__":
    main()
