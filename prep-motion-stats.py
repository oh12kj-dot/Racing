from pathlib import Path
from math import dist
import statistics,sys
folder=Path(sys.argv[1])
start=float(sys.argv[2])
frames=[]
for i,p in enumerate(sorted(folder.glob("crew.txt.b*-t*"))):
 d=dict(l.split("=",1) for l in p.read_text(encoding="utf-8-sig").splitlines() if "=" in l)
 age=start+i*.05
 if 1.90-1e-6<=age<=3.20+1e-6:
  assert "worker_6_xyz" in d,(p.name,d.get("selected_workers"))
  frames.append((p.name,float(d["selected_probe_tick"]),tuple(float(x) for x in d["worker_6_xyz"].split(";")[0].split(","))))
assert len(frames)>=27,len(frames)
steps=[]
for a,b in zip(frames,frames[1:]):
 dt=(b[1]-a[1])/60
 assert abs(dt-.05)<.002,(a,b,dt)
 dx=dist(a[2],b[2])
 steps.append((dx/dt,dx,b[0]))
steps.sort()
print("Preparatory rear-handler pace median/p95/max cm/s:",statistics.median(s[0] for s in steps),steps[int(.95*(len(steps)-1))][0],steps[-1])
assert steps[-1][0]<650.,steps[-1]
