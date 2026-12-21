from pathlib import Path
from itertools import zip_longest
import sys,csv,collections,statistics,math
base=Path('parallel-stock-8-181.csv')
for name in sys.argv[1:]:
 p=Path(name); n=0
 for a,b in zip_longest(base.open('rb'),p.open('rb')):
  if a!=b:
   print(name,'exact prefix lines',n,'first difference',a,b)
   break
  n+=1
 crosses={}
 stats=collections.defaultdict(list)
 cooldown_v=[]
 for r in csv.DictReader(p.open()):
  try: k=int(r['car'])+1;t=float(r['sec']);lap=int(r['lap']); v=3.6*float(r['v']); b = float(r['brake']); s=float(r['s']);kap=float(r['kappa'])
  except (TypeError,ValueError):continue
  if lap>=9 and math.isfinite(float(r['lap_time'])):crosses.setdefault(k,t)
  stats[k].append((t, v,b,s))
  if k in crosses and t-crosses[k]>8 and abs(kap)<.003 and not int(r['pit']):cooldown_v.append(v)
 print('finish epochs',crosses)
 if cooldown_v:
  z=sorted(cooldown_v)
  print('cooldown speed sample count',len(z),'p50/p95/max',[round(z[int((len(z)-1)*q)],1) for q in (.5,.95,1.)])
 if 1 in crosses:
  t=crosses[1]
  print('winner first +/?.15s (s,v_kmh,brake,s_station)',[z for z in stats[1] if abs(z[0]-t)<.151])
