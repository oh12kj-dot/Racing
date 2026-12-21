"""Score paired overtaking episodes against the read-only prototype (GT3 audit CSV)."""
import argparse
import csv
from dataclasses import replace
import json
from pathlib import Path
import re
import time

import numpy as np
from gt3_shadow_paths import Body, Car, Rail, SIDE_NAMES, TIMED_SIDES, assess, halves, wrapped_diff

ACTIVE={"Attack","Alongside","Abort","Complete"}
BODY_NAMES=("crest","flare","ridge")

def read_rails(path):
    rows=np.loadtxt(path,delimiter=",",skiprows=1)
    out=[]
    for car in range(3):
        q=rows[rows[:,0]==car]
        if len(q)<50 or not np.isfinite(q).all() or not (np.diff(q[:,1])>0).all():
            raise ValueError("invalid static reference")
        out.append(Rail(q[0,2],q[:,1],*q[:,3:].T))
    return out

def read_trace(path):
    with open(path,newline="",encoding="utf-8-sig") as f:
        reader=csv.DictReader(f)
        frames=[]
        key=None
        for r in reader:
            tick=int(r["tick"])
            if key!=tick:
                if frames and len(frames[-1])!=24:raise ValueError("incomplete trace frame")
                key=tick
                frames.append([])
            if int(r["car"])!=len(frames[-1]):raise ValueError("car index mismatch")
            frames[-1].append(r)
        if frames and len(frames[-1])!=24:raise ValueError("incomplete final frame")
    return frames

def read_passes(path):
    return [tuple(map(int,(t,c,o))) for t,c,o in re.findall(
        r"^pass tick=(\d+) car=(\d+) opponent=(-?\d+)\s*$",
        path.read_text(encoding="utf-8"), re.M)]

def new_attack(now,old):
    return now["attack_phase"]=="Attack" and old["attack_phase"] not in ACTIVE

def sampled_car(pre,now,bodies):
    id_=int(now["car"])
    rate=(float(now["t"])-float(pre["t"]))/max(.05,float(now["sec"])-float(pre["sec"]))
    a=(float(now["v"])-float(pre["v"]))/max(.05,float(now["sec"])-float(pre["sec"]))
    return Car(id_,float(now["s"]),float(now["t"]),float(now["v"]),float(now["heading"]),bodies[id_%3],rate,a)

def sustained(mask,n):
    run=0
    for val in mask:
        run=run+1 if val else 0
        if run>=n:return True
    return False

def outcome(episode,car,opp,phys,bodies,pass_log):
    count=len(episode)
    if count<2:return {}
    x=np.array([float(f[car]["edge"]) for f in episode])
    ss=np.array([float(f[car]["s"]) for f in episode])
    ds=np.array([wrapped_diff(float(f[car]["s"]),float(f[opp]["s"]),phys) for f in episode])
    valid=np.array([all(int(f[j][k])==0 for j in [car,opp] for k in ["run","pit","incident"])
                    for f in episode])
    start,end=int(episode[0][car]["tick"]),int(episode[-1][car]["tick"])
    a_log=any(start<=t<=end+120 and c==car and o==opp for t,c,o in pass_log)
    limit=.5*(bodies[car%3].length+bodies[opp%3].length)+1
    return {
        "n_samples":count,
        "observed_hairpin_center_out":sustained((x<0)&(ss>=3290)&(ss<3370),6),
        "observed_any_center_out":sustained(x<0,6),
        "observed_sustained_ahead":bool(ds[0]<0 and sustained((ds>limit)&valid,12)),
        "recorded_completed":a_log,
        "ended_phase":episode[-1][car]["attack_phase"],
        # This is retrospective evidence only, never a planner input.
        "observed_min_edge":round(float(x.min()),4),
    }

def observed_witness(prefix, frames, start, ego, length, bodies):
    """Retrospective falsification only. Opponents did not react to the shadow car."""
    x,t,hl,hw=prefix
    risk=None
    for k in range(min(len(x),(len(frames)-1-start)//2+1)):
        for j,r in enumerate(frames[start+2*k]):
            if j==ego or int(r["run"]) or int(r["pit"]):
                continue
            l,w=halves(bodies[j%3],float(r["heading"]))
            if (abs(wrapped_diff(float(r["s"]),x[k],length))<l+hl[k] and
                abs(float(r["t"])-t[k])<w+hw[k]):
                return {"car":j+1,"seconds":round(k*.1,2)}
    return risk

def score(path,static,assets,other_delay_ms=0,model="baseline",witness=False):
    rails=read_rails(static)
    frames=read_trace(path)
    bodies=[]
    for n in BODY_NAMES:
        d=json.loads((assets/f"vehicles/gt3_{n}.spec.json").read_text(encoding="utf-8"))["dimensions"]
        bodies.append(Body(d["length"],d["width"]))
    actual=read_passes(path.with_suffix(".log"))
    rows=[]
    skipped={"missing_pair":0,"outside_racing":0,"already_adjacent_or_ahead":0,"too_short":0}
    hold=int(round(other_delay_ms/50.))
    for i in range(4+hold,len(frames)):
        for car,n in enumerate(frames[i]):
            if not new_attack(n,frames[i-1][car]):continue
            opp=int(n["opponent_id"])
            if opp<0 or opp==car:
                skipped["missing_pair"]+=1;continue
            other=frames[i][opp]
            if any(int(z[k])!=0 for z in [n,other] for k in ["run","pit","incident"]):
                skipped["outside_racing"]+=1;continue
            # A phase event during lap wrapping or after already drawing ahead is not an
            # eligible new pass candidate. Retain this as a separately counted exclusion.
            if wrapped_diff(float(other["s"]),float(n["s"]),rails[0].length)<2.:
                skipped["already_adjacent_or_ahead"]+=1;continue
            stop=min(len(frames),i+400)
            for k in range(i+1,stop):
                q=frames[k][car]
                if q["attack_phase"] not in ACTIVE or int(q["opponent_id"])!=opp:
                    stop=min(len(frames),k+21)
                    break
            if stop-i<15:
                skipped["too_short"]+=1;continue
            now=[sampled_car(frames[i-4][j],z,bodies) for j,z in enumerate(frames[i])]
            if hold:
                # Sensitivity replay, not a replacement for the real delayed/noisy Driver view.
                # Align stale neighbor observations to the ego clock under a bounded drift.
                for j in range(len(now)):
                    if j==car:
                        continue
                    stale=sampled_car(frames[i-hold-4][j],frames[i-hold][j],bodies)
                    age=float(n["sec"])-float(frames[i-hold][j]["sec"])
                    now[j]=replace(stale,s=(stale.s+max(0.,stale.v)*age)%rails[0].length,
                                   t=stale.t+float(np.clip(stale.lateral_speed,-1.0,1.0))*age)
            field=[c for c in now if c.id!=car and c.id!=opp and int(frames[i][c.id]["run"])==0]
            ego,rival=now[car],now[opp]
            begin=time.perf_counter()
            result=assess(ego,rival,field,rails,float(n["requested"]),model,witness)
            took=(time.perf_counter()-begin)*1000
            truth=outcome(frames[i:stop],car,opp,rails[0].length,bodies,actual)
            both=set(result["usable_sides"])&set(result["conditional_sides_with_fallback"])
            results_witness={}
            if witness:
                for name,candidate in result["candidates"].items():
                    if name in both:
                        results_witness[name]={mode:observed_witness(r["_prefix"],frames,i,car,rails[0].length,bodies)
                                             for mode,r in (("go",candidate),("retreat",candidate["fallback"]))}
                    candidate.pop("_prefix",None)
                    candidate.pop("_trajectory",None)
                    if "fallback" in candidate:
                        candidate["fallback"].pop("_prefix",None)
                        candidate["fallback"].pop("_trajectory",None)
                result["prefix_witness"]=results_witness
            rows.append({
                "seed":int(path.stem.split("-")[-1]),"tick":int(n["tick"]),"s":round(ego.s,2),
                "legacy_request_m":round(float(n["requested"]),3),
                "car":car+1,"rival":opp+1,"time_s":float(n["sec"]),
                "compute_ms":round(took,3),**result,**truth})
    return rows,skipped,actual

def summarize(events):
    out={}
    for name, test in [
        ("all", lambda r:True),
        ("hairpin_out", lambda r:r["observed_hairpin_center_out"]),
        ("sustained_ahead_without_center_out",lambda r:r["observed_sustained_ahead"] and not r["observed_any_center_out"]),
        ("recorded_completed_without_center_out",lambda r:r["recorded_completed"] and not r["observed_any_center_out"]),
    ]:
        a=[r for r in events if test(r)]
        rt=[r["compute_ms"] for r in a]
        out[name]={"episodes":len(a),
                   "legacy_raw_road_warning":sum(r["candidates"]["legacy"]["road_margin"]<0 for r in a),
                   "alternative_side":sum(bool(r["usable_sides"]) for r in a),
                   "side_with_conditional_fallback":sum(bool(r["conditional_sides_with_fallback"]) for r in a),
                   "same_side_with_road_and_retreat":sum(bool(set(r["usable_sides"]) & set(r["conditional_sides_with_fallback"])) for r in a),
                   "side_clear_first_3s":sum(any(r["candidates"][side]["near_clear"] for side in SIDE_NAMES+TIMED_SIDES if side in r["candidates"]) for r in a),
                   "fallback_road_and_near_traffic_clear":sum(r["escape_geometry_exists"] for r in a),
                   "follow_supported":sum(r["candidates"]["follow"]["usable"] for r in a),
                   "no_screened_candidate":sum(r["status"]=="no_screened_candidate" for r in a)}
        if any("prefix_witness" in r for r in a):
            out[name]["any_qualified_without_replay_overlap"]=sum(
                any(all(hit is None for hit in checks.values()) for checks in r.get("prefix_witness",{}).values())
                for r in a)
            out[name]["any_qualified_with_replay_overlap"]=sum(
                any(any(hit is not None for hit in checks.values()) for checks in r.get("prefix_witness",{}).values())
                for r in a)
        if rt:out[name]["prototype_ms_p50"] = round(float(np.median(rt)),2)
    return out

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("traces",nargs="+",type=Path)
    p.add_argument("--assets",type=Path,default=Path("assets"))
    p.add_argument("--out",type=Path,required=True)
    p.add_argument("--other-delay-ms",type=int,choices=(0,50,100,150,200,250,300),default=0)
    p.add_argument("--model",choices=("baseline","forecast","adaptive","hybrid","guarded"),default="baseline")
    p.add_argument("--witness",action="store_true")
    args=p.parse_args()
    events=[]
    coverage={}
    for trace in args.traces:
        seed=trace.stem.split("-")[-1]
        rows,skipped,actual=score(trace,trace.with_name(f"static-{seed}.csv"),args.assets,args.other_delay_ms,args.model,args.witness)
        events.extend(rows)
        coverage[seed]={"attempts":len(rows),"excluded":skipped,"race_control_completion_events":len(actual)}
        print(seed,coverage[seed],flush=True)
    summary=summarize(events)
    args.out.write_text(json.dumps({"model":args.model,"other_delay_ms":args.other_delay_ms,"summary":summary,"coverage":coverage,"events":events},ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
    print(json.dumps(summary,ensure_ascii=False,indent=2))
