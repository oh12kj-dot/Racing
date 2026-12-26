"""Capture each added ROAD engine from the Windows Shipping package.

This checks output routing and PCM, not timbre equivalence to a real recording.
Use a fresh output directory; profile changes are restricted to each run.
"""
import argparse
import array
from pathlib import Path
import re
import subprocess
import wave

from road_finish_ab import ALL_FAMILIES, FULL_ROAD, slots_for


def capture(package, out, family, slot):
    path = out / f"road_{family}_{FULL_ROAD[family].replace(' ', '_').replace('/', '')}.wav"
    exe = str(package / "RaceSpectator.exe")
    options = [
        "-SimAppRoad", "-SimAppLaps=5", "-SimAppVenueWalls",
        "-NullRHI", "-nosound", "-unattended", "-NoCrashDialog",
        "-SimAppSeed=1812594824", "-SimAppPreroll=2", "-SimAppSeconds=18",
        "-SimAppAudioSilentDeviceCheck", f"-SimAppAudioSolo={slot}",
        f"-SimAppAudioCapture={path}", f"-UserDir={out / f'user_{family}'}",
    ]
    commands = f"select:{slot};key:I;play;waitplay:14;quit"
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = subprocess.SW_HIDE
    subprocess.run(
        subprocess.list2cmdline([exe, *options]) + f' -SimAppScript="{commands}"',
        executable=exe, cwd=package, startupinfo=startup, check=True, timeout=180,
    )
    with wave.open(str(path), "rb") as audio:
        if (audio.getnchannels(), audio.getsampwidth(), audio.getframerate()) != (2, 2, 48000):
            raise RuntimeError(f"Unexpected PCM format: {path}")
        if audio.getnframes() < 2 * audio.getframerate():
            raise RuntimeError(f"Capture too short: {path}")
        pcm = array.array("h", audio.readframes(audio.getnframes()))
        peak = max(map(abs, pcm))
        if not 500 <= peak < 32767 or sum(abs(x) > 200 for x in pcm) < 4800:
            raise RuntimeError(f"Unexpected waveform: {path} peak={peak}")
    trace = path.with_suffix(".wav.txt").read_text(encoding="utf-8-sig")
    if f"engine car={slot} style={family}\n" not in trace:
        raise RuntimeError(f"Missing selected model binding: {path}")
    m = re.search(rf"^style{family} cars=(\d+) blocks=(\d+) shifts=(\d+)", trace, re.M)
    if not m or not all(int(v) > 0 for v in m.groups()[:2]):
        raise RuntimeError(f"Missing audible selected model: {path}")
    print(f"{FULL_ROAD[family]} slot={slot} peak={peak} {m.group(0)}", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("package", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--new-four", action="store_true", help="Capture Corvette, Camaro, DB11 and MC20 instead.")
    args = p.parse_args()
    package = args.package.resolve(strict=True)
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    slots = slots_for(package, FULL_ROAD if args.new_four else ALL_FAMILIES)
    for family in range(len(ALL_FAMILIES), len(FULL_ROAD)) if args.new_four else range(5, len(ALL_FAMILIES)):
        capture(package, out, family, slots[family])


if __name__ == "__main__":
    main()
