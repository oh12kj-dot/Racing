from pathlib import Path
from itertools import combinations
from math import dist
last=10000
for p in sorted(Path("native-f1-dense-v5").glob("crew.txt.b*")):
 d=dict(l.split("=",1) for l in p.read_text(encoding="utf-8-sig").splitlines() if "=" in l)
 x=[(k,tuple(float(y) for y in v.split(";")[0].split(",")[:2])) for k,v in d.items() if k.startswith("worker_")]
 a=sorted((dist(v1,v2),k1,k2) for (k1,v1),(k2,v2) in combinations(x,2))[0]
 g=float(d["withdrawal_min_worker_spacing_cm"])
 if g<last or a[0]<37:
  print(p.name,d["selected_probe_tick"],g,"selected",a)
 last=g
