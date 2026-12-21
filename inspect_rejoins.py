from pathlib import Path
import csv
for seed,car,start in ((1812594824,21,198.90),(1,1,204.55)):
 for a in ("stock","world"):
  p=Path(f"{a}-{seed}.csv")
  hits={}
  with p.open() as f:
   for r in csv.DictReader(f):
    try:
     if int(r["car"])!=car:continue
     t=float(r["sec"])
     if t<start:continue
     for after in (0,2,5,10,15,20,25):
      if t>=start+after and after not in hits:
       hits[after]=[t,*(round(float(r[k]),3) for k in ("s","t","v","heading","edge"))]
     if 25 in hits:break
    except (ValueError,TypeError):pass
  print(seed,car+1,a,hits)
