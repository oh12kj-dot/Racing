from pathlib import Path
import sys, math, re
from collections import Counter
folder=Path(sys.argv[1])
formula="--formula" in sys.argv[2:]
motion_only="--motion-only" in sys.argv[2:]
anatomy="--anatomy" in sys.argv[2:]
def get(p):
    return dict(line.split("=",1) for line in p.read_text(encoding="utf-8-sig").splitlines() if "=" in line)
rows={p.name:get(p) for p in sorted(folder.glob("crew.txt.b*-t*"),key=lambda p:tuple(map(int,re.findall(r'\d+',p.name))))}
assert rows
hist=Counter((int(r["selected_cue"]),int(r["selected_pit_phase"])) for r in rows.values())
assert not any(c==2 and ph!=4 for c,ph in hist),hist
if not motion_only:
    assert hist[(2,4)]>0,("no genuine green frames",hist)
    assert any(int(r["selected_cue"])==1 and int(r["selected_pit_phase"])==3
               and 0.1<float(r["selected_crew_route"])<.99 for r in rows.values()),("no held egress",hist)
    if not formula:
        assert any(int(r["selected_controller"]) and int(r["selected_cue"])==2 for r in rows.values()),hist
r=get(folder/"crew.txt")
assert int(r["crew_premature_green"])==0
assert int(r["main_track_rejected_workers"])==0
assert int(r["withdrawal_pose_samples"])>0
assert int(r["withdrawal_body_clips"])==0,r
assert int(r["withdrawal_outside_bay"])==0,r
if formula: assert float(r["withdrawal_min_worker_spacing_cm"])>=37.,r

def hips(row):
    return {k:tuple(float(v) for v in xyz.split(";")[0].split(","))
            for k,xyz in row.items() if re.fullmatch(r"worker_[0-9]+_xyz",k)}

# Older packages did not export the limb channels. Opt in to compare
# current builds; the old withdrawal-only report stays backwards compatible.
bones=0
largest=(0.,None)
transitions=0
peak=(0.,None)
segments=0
fastest=(0.,None,None)
old_name, old=None,None
for name,cur in rows.items():
    if anatomy:
        for key,value in cur.items():
            if not re.fullmatch(r"worker_[0-9]+_bones_[01]",key): continue
            v=list(map(float,value.split(",")))
            assert len(v)==5 and all(map(math.isfinite,v)),(name,key,v)
            error=max(abs(got-expected) for got,expected in zip(v,(43.,43.,27.,27.)))
            if error>largest[0]: largest=(error,(name,key,v))
            bones+=1
    if old and old_name.split("-")[0]==name.split("-")[0] and cur["selected_box"]==old["selected_box"]:
        seconds=(float(cur["selected_probe_tick"])-float(old["selected_probe_tick"]))/60.
        if anatomy and .015 <= seconds <= .25:
            # Include the instant the fixed box replaces the parked car
            # as anchor. Route==1 on the last working frame: excluding it
            # hid a 129.66 cm displacement across three Formula ticks.
            prev=hips(old)
            for role,xyz in hips(cur).items():
                if role not in prev: continue
                speed=math.dist(prev[role],xyz)/seconds
                if speed>peak[0]: peak=(speed,(name,role))
                transitions+=1
        if .015 <= seconds <= .18 and 0. < float(cur["selected_crew_route"]) < 1. and 0. < float(old["selected_crew_route"]) < 1.:
            last=hips(old)
            for role, xyz in hips(cur).items():
                if role in last:
                    segments+=1
                    speed=math.dist(xyz,last[role])/seconds
                    if speed>fastest[0]: fastest=(speed,name,role)
    old_name, old=name,cur
assert segments>0
assert fastest[0] < 650.,("implausible pelvis speed cm/s",fastest)
print("Recorded cue/phase distribution:",hist)
print("Withdrawal continuous pose segments / peak cm/s:",segments,fastest)
for key in ("min_lane_margin_cm","min_main_track_worker_clearance_cm","min_chassis_clearance_cm",
            "chassis_clip_samples","wheel_body_clip_samples","min_worker_separation_cm","withdrawal_min_bay_margin_cm"):
    print(key,r[key])

if anatomy:
    print("Side samples / max limb length error cm:",bones,largest)
    print("All phases: segments / peak pelvis cm/s:",transitions,peak)
    assert bones and transitions
    assert peak[0]<650.,peak
    assert largest[0]<.5,largest
    assert int(r["wheel_body_clip_samples"])==int(r["chassis_clip_samples"])==0
    if not formula:
        assert min(float(x["gt3_selected_leg_gap_cm"]) for x in rows.values())>=0.
