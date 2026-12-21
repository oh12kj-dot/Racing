from pathlib import Path
import csv,math,json,sys,statistics
d=Path(__file__).resolve().parent
L=json.load((d/'assets/tracks/aoyama_ring.frames.json').open())['length']
paths=[d.parent/'eight-queue-20261212/baseline-4.csv',d/'tactile-absolute-v4-spliced-8-4.csv']
ids=[14,21,24,19,20,22,23]
for p in paths:
 data={i:[] for i in ids}
 rowcount=0
 if not p.exists():continue
 with p.open() as f:
  for r in csv.DictReader(f):
   if r.get('dnf') is None:continue
   rowcount+=1
   t=float(r['sec']); i=int(r['car'])+1
   if 535<=t<=572 and i in data:
     data[i].append((t,*[float(r[k])for k in ['s','t','v','heading','edge','throttle','brake']],int(r['run']),int(r['pit'])))
 print(p.name,'observed_rows',rowcount)
 stats={}
 for i,g in data.items():
  if not g:continue
  selected=[x for x in g if 548<=x[0]<=568 and x[8]==x[9]==0]
  slow=[x for x in selected if 6<x[3]<13]
  tz=[(1 if x[4]>0 else -1)for x in slow if abs(x[4])>.10]
  vs=lambda t:next((round(x[3]*3.6,1) for x in g if x[0]>=t),None)
  ss=lambda t:next((round(x[1],1) for x in g if x[0]>=t),None)
  resume=next((g[k][0] for k in range(len(g)-20) if g[k][0]>=558 and min(x[3] for x in g[k:k+20])>=75/3.6),None)
  stats[i]={'slow_s':len(slow)*.05,'low_yaw_flips':sum(a!=b for a,b in zip(tz,tz[1:])),
            'speed_559/562/565':[vs(t) for t in [559,562,565]],'station_570':ss(570),'sustained75_after558':resume}
 print(json.dumps(stats,indent=2))
 if p.with_suffix('.hits').exists():
  events=json.load(p.with_suffix('.hits').open()); print('local_contacts',[x for x in events if 535<=x[0]<=572])


