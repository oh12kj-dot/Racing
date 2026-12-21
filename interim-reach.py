import collections
from pathlib import Path
import numpy as np
for tag in ('shadow','shadow2','shadow3'):
 agg=collections.Counter(); errors=[]; claimed=[]; sectors=collections.Counter()
 for seed in (1,4,1812594824,37):
  f=Path(f'{tag}-{seed}.err')
  if not f.exists():continue
  rows=[l.split() for l in f.read_text().splitlines() if l.startswith('REACH ')]
  if not rows:continue
  d=np.loadtxt(f'../race-passing-20261212/queueonly-{seed}.csv',delimiter=',',skiprows=1).reshape(-1,24,19)
  for l in rows:
   tick,ego,lead=map(int,l[1:4]);s=float(l[4]);forwhat=l[5]
   agg[forwhat]+=1
   sectors[(int(s/100)*100,forwhat)]+=1
   if forwhat=='reachable':claimed.append((seed,tick,ego,lead,s,l[-1]))
   if float(l[6])<0:continue
   j=np.searchsorted(d[:,0,0],tick);k=np.searchsorted(d[:,0,0],tick+180)
   if not (j<len(d) and k<len(d)):continue
   dt=(d[k,0,0]-d[j,0,0])/60
   errors.append(d[k,lead,7]-d[j,lead,7]-dt*float(l[-2]))
 print(tag,agg,'3s accel n/excess>0.6/max',len(errors),sum(x>.6 for x in errors),round(max(errors),3) if errors else None)
 print('sectors',sectors,'reachable',claimed[:8])

