from pathlib import Path
import csv,math,json,sys,statistics
d=Path(__file__).resolve().parent
L=json.load((d/'assets/tracks/aoyama_ring.frames.json').open())['length']
paths=[d/'parallel-stock-8-181.csv',d/'parallel-v5-verified-spliced-8-181.csv']
ids=[2,8,16,11,19,21,17,18,23,24,22]
for p in paths:
 data={i:[] for i in ids}
 rowcount=0
 if not p.exists():continue
 with p.open() as f:
  for r in csv.DictReader(f):
   if r.get('dnf') is None:continue
   rowcount+=1
   t=float(r['sec']); i=int(r['car'])+1
   if 775<=t<=920 and i in data:
     data[i].append((t,*[float(r[k])for k in ['s','t','v','heading','edge','throttle','brake']],int(r['run']),int(r['pit'])))
 print(p.name,'observed_rows',rowcount)
 stats={}
 for i,g in data.items():
  if not g:continue
  selected=[x for x in g if 790<=x[0]<=850 and x[8]==x[9]==0]
  slow=[x for x in selected if 6<x[3]<13]
  tz=[(1 if x[4]>0 else -1)for x in slow if abs(x[4])>.10]
  vs=lambda t:next((round(x[3]*3.6,1) for x in g if x[0]>=t),None)
  ss=lambda t:next((round(x[1],1) for x in g if x[0]>=t),None)
  resume=next((g[k][0] for k in range(len(g)-20) if g[k][0]>=790 and min(x[3] for x in g[k:k+20])>=75/3.6),None)
  stats[i]={'slow_s':len(slow)*.05,'low_yaw_flips':sum(a!=b for a,b in zip(tz,tz[1:])),
            'speed_795/815/835':[vs(t) for t in [795,815,835]],'station_850':ss(850),'sustained75_after790':resume}
 print(json.dumps(stats,indent=2))
 if p.with_suffix('.hits').exists():
  events=json.load(p.with_suffix('.hits').open()); print('local_contacts',[x for x in events if 780<=x[0]<=920])



