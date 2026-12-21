import csv
import math
from pathlib import Path
for seed,car,entry in ((1812594824,21,198.90),(1,1,204.55)):
 for arm in ("stock","world","guarded"):
  p=Path(f"{arm}-{seed}.csv")
  good=0; settled=None; deep=0.; last=None; covered=None
  with p.open() as f:
   for row in csv.DictReader(f):
    try:
     if int(row["car"])!=car:continue
     tm=float(row["sec"])
     if tm<entry:continue
     t,h,e,s=map(float,[row[k] for k in ("t","heading","edge","s")])
    except (ValueError,TypeError):continue
    if tm>entry+45:break
    last=tm
    if e>.15 and abs(h)<math.radians(15):
     good+=1
     if settled is None and good>=20:settled=round(tm-.95,2)
    else:good=0
    deep=max(deep,-e)
  print(seed,car+1,arm,"stable-at",settled,"seconds",round(settled-entry,2) if settled is not None else None,"max-off",round(deep,2),"through",last)
