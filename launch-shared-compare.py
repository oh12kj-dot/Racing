import csv,sys,json,statistics
from pathlib import Path
from itertools import zip_longest
from collections import defaultdict
for seed in map(int,sys.argv[1:]):
 print('seed',seed)
 baseline=None
 for arm in ('pre','shipped','generic'):
  p=Path(f'shared-open-{arm}-{seed}.csv')
  if not p.exists() or not p.with_suffix('.log').exists():continue
  data=defaultdict(list)
  for r in csv.DictReader(p.open()):
   try:
    t=float(r['sec']);i=int(r['car'])+1;s=float(r['s']);v=float(r['v']);b=float(r['brake']);e=float(r['edge']);lap=int(r['lap'])
   except (TypeError,ValueError):continue
   if lap>=1:data[i].append((t,s,v,b,e))
  f=(lambda arm: p if arm=='generic' else p)
  if arm=='shipped':baseline=p
  if arm=='generic' and baseline:
   for n,(x,y) in enumerate(zip_longest(baseline.open('rb'),p.open('rb'))):
    if x!=y:print('  first installed?generic diff',n,x,y);break
   else: print('  exact installed prefix through end')
  edge=[(i,*x)for i,g in data.items()for x in g if x[4]<0]
  hit=json.loads(p.with_suffix('.hits').read_text())
  print(' ',arm,'edge_samples',len(edge),'OBB',hit)
  for station in [180,280,345,400,650,1000,1560]:
   out={}
   for i,g in data.items():
    for a,b in zip(g,g[1:]):
     if a[1]<=station<b[1] and 0<b[1]-a[1]<10:
      u=(station-a[1])/(b[1]-a[1]); out[i]=(a[0]+(b[0]-a[0])*u,3.6*(a[2]+(b[2]-a[2])*u));break
   if out:
    z=sorted(out.values()); x=out[2]
    print('   s',station,'earliest+s2/median/last',list(map(lambda a:round(a,3),(z[0][0],x[0],statistics.median(y[0] for y in z),z[-1][0]))),'p2 gap/kmh',round(x[0]-z[0][0],3),round(x[1],1))
  for idx in (1,2):
   g=[x for x in data[idx] if 280<=x[1]<=345]
   if g:print('   car',idx,'min kmh',round(min(y[2] for y in g)*3.6,1),'peak brake',round(max(y[3] for y in g),3))
