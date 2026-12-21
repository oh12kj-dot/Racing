import json,sys
from functools import lru_cache
from statistics import median
from pathlib import Path
from collections import defaultdict
import numpy as np
d=Path(__file__).resolve().parent
ref=d.parent/'rejoin-asphalt-20261212'
metric=d.parent/'race-passing-20261212'
sys.path.insert(0,str(metric))
import os
os.chdir(metric)
from passing_metrics import stats,read,L
def creep(m):
 a=m['t'];v=m['v'];s=m['s'];time=m['sec'];lap=m['lap'];r=m['run'];pit=m['pit'];e=m['edge']
 ok=(time>22)&(r==0)&(lap>=1)&(lap<=5)&(pit==0)&(e>1.2)
 slow=ok&(v>7)&(v<21)
 n=0
 for i in range(24):
  rel=(s-s[:,i,None]+L*.5)%L-L*.5
  low=((rel>4.2)&(rel<24)&(abs(a-a[:,i,None])<1.5)&ok&(v<23)&(v>7)).any(axis=1)
  n+=np.count_nonzero(low&slow[:,i])
 return round(n*.05,2)
def force(f):
 e=defaultdict(list)
 for l in f.open():
  q=l.split()
  if len(q)!=9 or q[0]!='CONTACT':continue
  tick,i,j=map(int,q[1:4]);t=tick/240-2
  if t<0:continue
  a=e[(i,j)]
  if not a or t-a[-1][0]>2:a.append([t,0.,0.])
  p=float(q[-1]);a[-1][0]=t;a[-1][1]=max(a[-1][1],p);a[-1][2]+=p/240
 vals=[z for q in e.values() for z in q]
 return dict(events=len(vals),heavy=sum(x[1]>=30000 for x in vals),impulse=round(sum(x[2] for x in vals),2))
ver=sys.argv[1] if len(sys.argv)>1 else 'v1'
out={}
for s in (1,4,37,1812594824):
 a=ref/f'release-v7-full-{s}.csv';b=d/f'instant-{ver}-{s}.csv'
 if not b.with_suffix('.hits').exists(): continue
 aa,bb=stats(a),stats(b);aa['creep']=creep(read(a));bb['creep']=creep(read(b))
 v={k:[aa[k],bb[k]] for k in ['finish','deep','off','hits','passes_clean','mean_active_kmh','creep']}
 if ver!='v1':
  af=a.with_suffix('.err')
  v['force']=[force(af),force(b.with_suffix('.err'))]
 out[s]=v
 print(s,v,flush=True)
(d/f'instant-{ver}-compare.json').write_text(json.dumps(out,indent=2))
