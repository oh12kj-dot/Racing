import sys,csv,itertools
from pathlib import Path
b=Path(sys.argv[1])
for fn in sorted(b.glob("baseline-*.csv")):
 seen={}; retire={}
 for row in csv.DictReader(fn.open()):
  try:s,t,v,h,ed,sec=map(float,[row[k] for k in ("s","t","v","heading","edge","sec")])
  except (ValueError,TypeError):continue
  car=int(row["car"])+1
  if row["dnf"] not in ("0","",None):retire.setdefault(car,(sec,s,int(row["dnf"])))
  if sec>10 and v<15 and abs(h)>1.047 and car not in seen:
   seen[car]=(round(sec,2),round(s,1),round(t,2),round(v,2),round(h,2),round(ed,2))
 print(fn.stem, "last",sec,"spun",seen,"dnf",retire)
