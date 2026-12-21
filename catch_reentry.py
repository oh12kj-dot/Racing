import csv, sys
from pathlib import Path
for arm in sys.argv[1:]:
 for seed,ego,activation in ((1,11,313.),(4,1,423.)):
  path=Path(f"{arm}-{seed}.csv"); count=0
  points={}
  if not path.exists():continue
  stable=None; first=None; retire=None
  for r in csv.DictReader(path.open()):
   try:
    if int(r["car"])!=ego:continue
    tm=float(r["sec"])
    if tm<activation:continue
    info=[tm,*[round(float(r[k]),3) for k in ("s","t","v","heading","edge","throttle")]]
    for dt in (0,5,10,15,20,25,30,45,60):
     if dt not in points and tm>=activation+dt:points[dt]=info
    if float(r["edge"])>0.3 and abs(float(r["heading"]))<0.26:
     count+=1
     if count>=20 and stable is None:stable=tm-.95
    else:count=0
    if int(r["dnf"])!=0 and retire is None:retire=(tm,r['dnf'])
    if first is None and float(r["throttle"])>0.33 and tm<activation+50:first=tm
   except (ValueError,TypeError):pass
  print(arm,seed,"first extra power",first,"stable",stable,"retire",retire,"snapshots",points,flush=True)
