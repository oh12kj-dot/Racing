"""Compare old and new rival predictions against observations withheld from both models."""
from pathlib import Path
import argparse,json
import numpy as np

from gt3_shadow_paths import Body, DT, project, wrapped_diff
from gt3_shadow_forecast import forecast,HYPOTHESES,hybrid_traffic
from gt3_shadow_replay import read_rails,read_trace,sampled_car,new_attack,BODY_NAMES

def measure(path,assets):
    seed=path.stem.split("-")[-1]
    rails=read_rails(path.with_name(f"static-{seed}.csv"))
    frames=read_trace(path)
    bodies=[]
    for name in BODY_NAMES:
        dim=json.loads((assets/f"vehicles/gt3_{name}.spec.json").read_text(encoding="utf-8"))["dimensions"]
        bodies.append(Body(dim["length"],dim["width"]))
    rows=[]
    for i in range(4,len(frames)-60):
        for j,n in enumerate(frames[i]):
            if not new_attack(n,frames[i-1][j]):continue
            opp=int(n["opponent_id"])
            if opp<0 or opp==j:continue
            k=frames[i][opp]
            if any(int(z[f])!=0 for z in (k,n) for f in ("run","pit","incident")):continue
            c=sampled_car(frames[i-4][opp],k,bodies)
            old=[project(c,rails,c.s,early) for early in (False,True)]
            new=[forecast(c,rails[c.id%3],c.s,h) for h in HYPOTHESES]
            guarded=hybrid_traffic(c,rails,c.s)
            for sec in (1,2,3):
                target=frames[i+20*sec][opp]
                if int(target["tick"])-int(k["tick"])!=60*sec:raise ValueError("gap in trace")
                if int(target["run"]) or int(target["pit"]):continue
                j0=int(round(sec/DT))
                for name,arr in (("old",old),("new",new),("hybrid",guarded)):
                    progress=wrapped_diff(float(target["s"]),c.s,rails[0].length)
                    dx=np.array([wrapped_diff(a[0][j0],c.s,rails[0].length) for a in arr])
                    ts=np.array([a[2][j0] for a in arr])
                    t=float(target["t"])
                    rows.append({"seed":int(seed),"ego":j+1,"opp":opp+1,"sec":sec,"model":name,
                        "s":abs(float(dx[0]-progress)),"t":abs(float(ts[0]-t)),
                        "inside_s":bool(dx.min()-1.0<=progress<=dx.max()+1.0),
                        "inside_t":bool(ts.min()-.2<=t<=ts.max()+.2)})
    return rows

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("traces",type=Path,nargs="+")
    p.add_argument("--assets",type=Path,default=Path("assets"))
    p.add_argument("--out",type=Path,required=True)
    args=p.parse_args()
    rows=[q for path in args.traces for q in measure(path,args.assets)]
    result={}
    for s in (1,2,3):
        result[s]={}
        for model in ("old","new","hybrid"):
            r=[v for v in rows if v["sec"]==s and v["model"]==model]
            quant=lambda k:[round(float(x),3) for x in np.percentile([v[k] for v in r],[50,90])]
            result[s][model]={"n":len(r),"long_err_med_p90":quant("s"),"lat_err_med_p90":quant("t"),
               "long_band_covered":sum(v["inside_s"] for v in r),"lat_band_covered":sum(v["inside_t"] for v in r)}
    args.out.write_text(json.dumps(result,indent=2)+"\n",encoding="utf-8")
    print(json.dumps(result,indent=2))
