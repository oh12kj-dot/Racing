from pathlib import Path
from statistics import median
from math import ceil
a=Path("../pit-release-audit-1214/snapshot")
for n in ["gt3-dry","gt3-wet","formula-dry"]:
 print(n)
 for p in [a/f"{n}-42.log",Path(f"build/{n}-42.log")]:
  if not p.exists(): continue
  lines=p.read_text().splitlines()
  s=[dict(t.split("=",1) for t in l.split()[1:] if "=" in t) for l in lines if l.startswith("GT3STOP")]
  if s:
   for k in ["service","wait","total"]:
    v=sorted(float(m[k])/60 for m in s); print(p.parent,k,len(v),round(median(v),3),round(v[ceil(.95*len(v))-1],3),round(max(v),3))
  for l in lines:
   if l.startswith("GT3RESULT"):print(l)
