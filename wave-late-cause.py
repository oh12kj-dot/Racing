from pathlib import Path
import csv, math
from collections import defaultdict
import numpy as np
L=4139.0
root=Path('..')
FILES={
 'wave':Path('wave-late-all-181.csv'),
 'A4':root/'owned-offset-fit-20261212/owned-a4-late-181.csv',
 'shipped':root/'owned-offset-shipped-observer-20261212/owned-shipped-late-181.csv',
}
all_by_time={}; all_by_car={}
for name,f in FILES.items():
 timing={}; car=defaultdict(list)
 for r in csv.DictReader(f.open()):
  p=dict(c=int(r['car'])+1, lap=int(r['lap']), run=int(r['run']),pit=int(r['pit']),
    **{k:float(r[k])for k in 'sec s t v heading throttle brake edge kappa'.split()})
  timing.setdefault(p['sec'],[]).append(p)
  car[p['c']].append(p)
 all_by_time[name]=timing;all_by_car[name]=car

def row_at(name,c,t):
 times=all_by_time[name]; tt=min(times,key=lambda k:abs(k-t))
 return times[tt][c-1]
def match_at(name,g):
 pool=[p for p in all_by_car[name][g['c']] if p['lap']==g['lap'] and p['pit']==g['pit']]
 return min(pool,key=lambda p:abs(p['s']-g['s'])) if pool else None
def neighbourhood(name, g):
 fix=all_by_time[name][g['sec']]
 return [(p['c'],p['lap'],round((p['s']-g['s'] + L*0.5)%L-L*0.5,2),round(p['t']-g['t'],2),
          round(p['v']-g['v'],2),p['brake'],p['pit'],p['run'])
         for p in fix if p['c']!=g['c'] and abs((p['s']-g['s']+L/2)%L-L/2)<42]
def detail(name,r):
 d=row_at(name,r['c'],r['sec']-0.25)
 a=(r['v']-d['v'])/max(r['sec']-d['sec'],.05)
 return tuple(round(r[k],3) for k in 'sec s t v heading brake throttle edge'.split())+(r['lap'],r['pit'],round(a,2))
for tag,hit,pair in [('front corner',589.62,(8,12)),('braking-wave onset',658.49,(9,18)),('nearby sweep',659.85,(13,18))]:
 print('\nCASE',tag,hit,pair)
 for c in pair:
  print('CAR',c)
  for u in (5.0,3.0,2.0,1.0,0.5,0.15,0.0):
   g=row_at('wave',c,hit-u)
   print('wave',detail('wave',g),'peers',neighbourhood('wave',g))
   for key in ('shipped','A4'):
    r=match_at(key,g)
    if r is not None:
     print(key,detail(key,r),'peers',neighbourhood(key,r))
