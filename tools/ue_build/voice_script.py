"""Print one voice trace (-SimAppVoiceCastReport) as a script: time, length, cue, sentence.

  py -I tools/ue_build/voice_script.py cast.txt [--only CastPredictMove,CastProjectCatch]
"""
import argparse
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import render_race_speech as rs  # noqa: E402
import voice_repeat_report as report  # noqa: E402

cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
cli.add_argument("trace", type=pathlib.Path)
cli.add_argument("--only", help="cue names, separated by commas")
a = cli.parse_args()
sys.stdout.reconfigure(encoding="utf-8")
only = set(a.only.split(",")) if a.only else None
end = 0
for line in a.trace.read_text(encoding="utf-8-sig").splitlines():
    if not line.startswith("voice_cast "):
        continue
    e = {k: int(v) for k, v in re.findall(r"(\w+)=(-?\d+)\b", line)}
    name, t = rs.CUE_NAMES[e["cue"]], e["tick"] / 60
    if not only or name in only:
        text = report.sentence(e["cue"], e["wording"])
        if e.get("follow", -1) >= 0:
            text += " // " + report.sentence(e["follow"], e["follow_wording"])
        print(f"{int(t // 60)}:{t % 60:04.1f} +{t - end:4.1f} {e['samples'] / 48000:4.1f}s {'N' if e['callout'] or e.get('named') else '-'} "
              f"car={e['car']} slot={e.get('slot', -1)} {name}: {text}")
    end = t + e["samples"] / 48000
