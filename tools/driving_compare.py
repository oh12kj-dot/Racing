"""Two arms of the same races side by side: per mode the medians over the seeds, the change and how
many seeds moved the same way as the median (docs/driving/baseline.md, section 4).

Usage: py tools/driving_compare.py BASE/metrics.json [ARM/metrics.json]
"""
import json
import sys
from statistics import median

sys.path.insert(0, __file__.rsplit("driving_compare.py", 1)[0])
from driving_metrics import summary  # noqa: E402

KEYS = ["band700", "band900", "band1000", "bandBrakeL2+", "queue_s", "queue30_s", "never_n", "m3_n",
        "m3_s", "m3_lost", "m3_slow_group_n", "m3_slow_group_s", "m4_alongside_s", "m4_shuffle",
        "m5_passes", "m5_passes_after60", "m5_share", "score", "over100kN", "off", "spin", "stuck",
        "dnf", "bad", "fastslow", "mean_lap", "group_loss_n"]


def main():
    base, *arm = [{k: summary([r]) for k, r in json.load(open(p)).items()} for p in sys.argv[1:3]]
    arm = arm[0] if arm else None
    modes = [m for m in ("F5", "F5W", "G5", "G5W", "R5", "R5W", "F8", "G8", "R8")
             if any(k.startswith(m + "/") and (arm is None or k in arm) for k in base)]
    print("| 項目 | " + " | ".join(modes) + " |\n|" + "---|" * (len(modes) + 1))
    for key in KEYS:
        cells = []
        for m in modes:
            ks = [k for k in base if k.startswith(m + "/") and (arm is None or k in arm)]
            a = [base[k][key] for k in ks]
            text = f"{median(a):.4g}"
            if arm:
                d = [arm[k][key] - base[k][key] for k in ks]
                b = median(arm[k][key] for k in ks)
                diff = b - median(a)
                same = sum(x * diff > 0 for x in d)
                pct = f" ({diff / median(a):+.0%})" if median(a) else ""
                text += f"→{b:.4g}{pct} {same}/{len(d)}"
            cells.append(text)
        print(f"| {key} | " + " | ".join(cells) + " |")


main()
