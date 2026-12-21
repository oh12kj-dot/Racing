from collections import defaultdict
import csv,json,sys
from pathlib import Path
d=Path(__file__).resolve().parent
def episodes(p):
 e=defaultdict(list)
 for l in p.open():
  q=l.split()
  if len(q)!=9 or q[0]!='CONTACT':continue
  tick,a,b=map(int,q[1:4]); t=tick/240-2
  if not (370<=t<=402):continue
  pair=a,b
  z=e[pair]
  if not z or t-z[-1]['to']>2:
   z.append(dict(at=t,to=t,peak_N=0,impulse_Ns=0.,s=float(q[4]),cars=pair))
  x=z[-1];f=float(q[-1]);x['to']=t;x['peak_N']=max(x['peak_N'],f);x['impulse_Ns']+=f/240
 return sorted([r for rs in e.values() for r in rs],key=lambda x:x['at'])
def cars(path):
 e={}; mx={}
 for row in csv.DictReader(path.open()):
  if not row['dnf']:continue
  car=int(row['car'])+1;sec=float(row['sec'])
  if not (369<=sec<=390):continue
  s,v,edge,gap=[float(row[x]) for x in ('s','v','edge','leadgap')]
  if 3630<=s<=3850:
   a=e.setdefault(car,dict(samples=0,slow_queue_samples=0,vsum=0,vmin=1000,edge_bad=0,sector_exit=None))
   a['samples']+=1;a['vsum']+=v;a['vmin']=min(a['vmin'],v)
   a['slow_queue_samples']+=int(v<=20.83 and 4.3<gap<24)
   a['edge_bad']+=int(edge<1)
  if car in e and s>3850 and e[car]['sector_exit'] is None:e[car]['sector_exit']=sec
 for a in e.values():
  a['mean_kmh']=round(3.6*a.pop('vsum')/a['samples'],2)
  a['min_kmh']=round(3.6*a.pop('vmin'),2)
  a['slow_queue_s']=round(a.pop('slow_queue_samples')*.05,2)
  a['edge_bad_s']=round(a.pop('edge_bad')*.05,2)
 return e
a=d/'release-diagnose-4.csv'; b=d/'release-rear-v2-local-4.csv'
with a.open() as q,b.open() as w:
 for n,(i,j) in enumerate(zip(q,w)):
  if not(i.endswith('\n') and j.endswith('\n')):break
  if i!=j:
   print('diff',n,i.strip(),j.strip());break
 else:print('no diff yet')
for q in (a,b):
 e=cars(q)
 print(q.name, {i:e[i] for i in [20,15,17,19,21,24] if i in e})
 print(episodes(q.with_suffix('.err')))

