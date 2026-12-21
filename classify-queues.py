import csv,json
from collections import defaultdict
from pathlib import Path
here=Path(__file__).resolve().parent
b=here.parent/'pass-reach-20261212'
for seed in [1,4,37,1812594824]:
 base=b/f'full-low-{seed}.csv'
 if not base.with_suffix('.hits').exists():base=b/f'low-{seed}.csv'
 if not base.exists():continue
 data={}
 with base.open() as f:
  for z in csv.DictReader(f):
   t=int(z['tick']); n=int(z['car'])
   if t%12==0:
    data[t,n]=(float(z['leadgap']),float(z['kappa']),float(z['heading']),float(z['edge']),int(z['run']),int(z['pit']),float(z['v']),float(z['leadrel']))
 keyed=defaultdict(list)
 for l in base.with_suffix('.err').open():
  q=l.split()
  if not q or q[0]!='LOW':continue
  tick,car=map(int,q[1:3]); xx=data.get((tick,car))
  if not xx or tick<2400:continue
  gap,curve,hd,edge,run,pit,v,rel=xx
  yellow=q[6]=='true'; station=float(q[3]); design=float(q[9])
  if 9.72<=v<=20.833 and 4.3<gap<24 and abs(curve)<.004 and abs(hd)<.25 and edge>1.0 and run==pit==0 and design>max(27.8,v+10) and abs(rel)<=3:
   gs=keyed[(car,yellow)]
   if not gs or tick-gs[-1][-1][0]>12:gs.append([])
   gs[-1].append((tick,station,3.6*v,gap,q[11]))
 result=[]
 for (car,yellow),groups in keyed.items():
  for g in groups:
   if len(g)>=5:
    m=g[len(g)//2]
    result.append(dict(car=car+1,yellow=yellow,duration=round(.2*len(g),2),sec=(g[0][0]-120)/60,s=round(m[1],1),v=round(m[2],1),gap=round(m[3],1),mode=m[4]))
 print(seed,'until',max(t for t,_ in data)/60-2, 'episodes:',len(result))
 for typ in [True,False]:
  print('Y' if typ else 'G',sorted([x for x in result if x['yellow']==typ],key=lambda z:-z['duration'])[:12])
