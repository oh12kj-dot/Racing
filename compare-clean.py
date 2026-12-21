from pathlib import Path
import sys,json
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'race-passing-20261212'))
import os
os.chdir(p.parent/'race-passing-20261212')
from passing_metrics import stats,read
fields='finish deep off hits passes_clean passes_top12 mean_active_kmh'.split()
for s in [1,4,1812594824,37]:
 a=p.parent/'rejoin-asphalt-20261212'/f'release-v7-full-{s}.csv'
 b=p/f'candidate-{s}.csv'
 if not b.exists():continue
 n=0; d=0; first=None; last=None
 with a.open('rb') as x,b.open('rb') as y:
  for l,r in zip(x,y):
   if not r.endswith(b'\n'): break
   if l!=r:
    d+=1
    if first is None:first=r.decode().strip().split(',')[:4]
   n+=1;last=r.split(b',')[1]
 admissions=[l.strip() for l in b.with_suffix('.err').open() if 'GREEN_PREP_ADMIT' in l]
 print(s,'rows=',n,'until=',last,'diff=',d,'first=',first,'admissions=',admissions[:9],flush=True)
 if b.with_suffix('.hits').exists():
  u,v=stats(a),stats(b)
  print(s,{k:[u[k],v[k]] for k in fields},flush=True)
