"""Validate real playback cue and mechanic withdrawal in native pit probe."""
from pathlib import Path
import sys
from collections import Counter

folder=Path(sys.argv[1])
formula="--formula" in sys.argv[2:]
def get(p):
    return dict(line.split("=",1) for line in p.read_text(encoding="utf-8-sig").splitlines() if "=" in line)
rows={}
for p in sorted(folder.glob("crew.txt.b*-t*")):
    r=get(p)
    rows[p.name]=r
assert rows
hist=Counter((int(r["selected_cue"]),int(r["selected_pit_phase"])) for r in rows.values())
assert not any(c==2 and ph!=4 for c,ph in hist),hist
assert hist[(2,4)]>0,("no genuine green frames",hist)
assert any(int(r["selected_cue"])==1 and int(r["selected_pit_phase"])==3
           and 0.1<float(r["selected_crew_route"])<.99 for r in rows.values()),("no held egress",hist)
if not formula:
    assert any(int(r["selected_controller"]) and int(r["selected_cue"])==2 for r in rows.values()),hist
r=get(folder/"crew.txt")
assert int(r["crew_premature_green"])==0
assert int(r["main_track_rejected_workers"])==0
assert int(r['withdrawal_pose_samples'])>0
assert int(r['withdrawal_body_clips'])==0,r
print("Recorded cue/phase distribution:",hist)
for key in ("min_lane_margin_cm","min_main_track_worker_clearance_cm","min_chassis_clearance_cm",
            "chassis_clip_samples","wheel_body_clip_samples","min_worker_separation_cm"):
    print(key,r[key])
