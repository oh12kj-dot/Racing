from pathlib import Path
import csv, json, statistics, sys
import numpy as np

b=Path(__file__).resolve().parent
sys.path.insert(0,str(b.parent/'gt3-closed-20261212'))
from summary import race
from genuine_pass import events
from compare_data import read
seeds=(1,4,1812594824)
arms=("baseline","stock",sys.argv[1] if len(sys.argv)>1 else "world")
report={}
def divergence(a,b):
    p,q=a.open("rb"),b.open("rb")
    for n,(la,ls) in enumerate(zip(p,q)):
        if la!=ls:return {"row":n,"base":la.decode().split(",")[:9],"test":ls.decode().split(",")[:9]}
    return None
for seed in seeds:
    paths={k:b/f"{k}-{seed}.csv" for k in arms}
    if not all(p.with_suffix(".log").exists() and p.with_suffix(".hits").exists() for p in paths.values()):
        print("pending",seed)
        continue
    result={}
    for k,p in paths.items():
        m=race(p,5)
        d=read(p)
        m["net_passes"]=len(events(d,laps=5))
        m["first_retire"]=[
            dict(car=i+1,time=float(d["sec"][int(ii[0]),i]),s=float(d["s"][int(ii[0]),i]),reason=int(d["dnf"][int(ii[0]),i]))
            for i in range(24) if len(ii:=np.flatnonzero(d["run"][:,i]!=0))]
        result[k]=m
    result["first_trial_difference"]=divergence(paths["stock"],paths[arms[-1]])
    result["first_source_difference"]=divergence(paths["baseline"],paths["stock"])
    report[seed]=result
if len(report)==3:
    fields=("off","deep","spin","hairpin","hits","passes","net_passes","finish","timeout","dnf")
    totals={k:dict({f:sum(x[k][f] for x in report.values()) for f in fields},
                  median=statistics.median(x[k]["median"] or float("inf") for x in report.values())) for k in arms}
    S,V=totals["stock"],totals[arms[-1]]
    checks={
      "fewer deep offs or heading losses":V["deep"]<S["deep"] or V["spin"]<S["spin"],
      "not more deep offs":V["deep"]<=S["deep"],
      "no marked off-center increase":V["off"]<=S["off"],
      "not more contact proxies":V["hits"]<=S["hits"],
      "not fewer genuine or timing passes":V["net_passes"]>=S["net_passes"] and V["passes"]>=S["passes"],
      "not fewer finishes":V["finish"]>=S["finish"],
      "pace within one second per lap":V["median"]<=S["median"]+5,
      "seed contact guard":all(x[arms[-1]]["hits"]<=x["stock"]["hits"]+4 for x in report.values()),
    }
    report.update(totals=totals,checks=checks,passed=all(checks.values()))
print(json.dumps(report,indent=2))
