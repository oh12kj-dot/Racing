"""Export replay-informed initial conditions and targets for the live GT3 fixture."""
import csv
import json
import os
from pathlib import Path

import numpy as np
from gt3_shadow_paths import Body, TT, assess, wrapped_diff
from gt3_shadow_replay import BODY_NAMES, read_rails, read_trace, sampled_car

# Dated build/ folders from the December 2026 shadow runs; the retention
# rules may prune them, so each can be pointed elsewhere.
BASE = Path(os.environ.get("GT3_SHADOW_DIR", "build/gt3-shadow-20261211"))
EXTRA = Path(os.environ.get("GT3_SHADOW_FORECAST_DIR", "build/gt3-shadow-forecast-20261212"))
OUT = Path(os.environ.get("GT3_CLOSED_OUT", "build/gt3-closed-20261212"))
def main():
    OUT.mkdir(exist_ok=True)
    bodies = []
    for name in BODY_NAMES:
        dims = json.loads(Path(f"assets/vehicles/gt3_{name}.spec.json").read_text(encoding="utf-8"))["dimensions"]
        bodies.append(Body(dims["length"], dims["width"]))
    report = json.loads((EXTRA/"guarded-witness.json").read_text(encoding="utf-8"))
    rows = next(a for a in report.values() if isinstance(a,list))
    cases = [r for r in rows if r["prefix_witness"]]
    def make_case(r, frames, rails, output):
        i = next(i for i,f in enumerate(frames) if int(f[0]["tick"])==r["tick"])
        ids = [r["car"]-1,r["rival"]-1]
        f = frames[i]
        now = [sampled_car(frames[i-4][j],z,bodies) for j,z in enumerate(f)]
        ego, rival = (now[j] for j in ids)
        others = [p for p in now if p.id not in ids and int(f[p.id]["run"])==0]
        nearest = min(others,key=lambda p:abs(wrapped_diff(p.s,ego.s,rails[0].length)) + 3*abs(p.t-ego.t))
        if r["seed"]==11 and ids[0]==10:
            nearest=now[11] # known braking third car from the replay investigation
        a = assess(ego,rival,others,rails,float(f[ids[0]]["requested"]),"guarded",True)
        modes = {}
        if r["prefix_witness"]:
            side=max(r["prefix_witness"],key=lambda k:a["candidates"][k]["traffic_margin"])
            modes["go"]=a["candidates"][side]["_trajectory"]
            modes["retreat"]=a["candidates"][side]["fallback"]["_trajectory"]
        modes["follow"]=a["candidates"]["follow"]["_trajectory"]
        with output.open("w", newline="") as dst:
            out=csv.writer(dst)
            for p in (ego,rival,nearest):
                out.writerow(["car",p.id,p.s,p.t,p.v,p.heading])
            for mode,(x,speed,y) in modes.items():
                for t,s,v,lat in zip(TT,x,speed,y):
                    out.writerow([mode,t,s,v,lat])
    neg=[r for r in rows if (r["seed"]==11 and r["car"]==11 and abs(r["s"]-1387.84)<1)]
    neg += [r for r in rows if r.get("observed_hairpin_center_out") and r["seed"] in (3,8,15)][:5]
    for seed in sorted({x["seed"] for x in cases+neg}):
        root=BASE if (BASE/f"trace-{seed}.csv").exists() else EXTRA
        frames=read_trace(root/f"trace-{seed}.csv")
        rails=read_rails(root/f"static-{seed}.csv")
        for r in cases+neg:
            if r["seed"]==seed:
                out=OUT/f"case-{seed}-{r['car']}-{r['tick']}.csv"
                make_case(r,frames,rails,out)
                print(out)
if __name__=="__main__":
    main()
