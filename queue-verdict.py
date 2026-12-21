from pathlib import Path
from passing_metrics import stats
import numpy as np
import json
from genuine_pass import read
for tag,p in [('installed',Path('../aoyama-blue-20261212/stock-37.csv')),('queueonly',Path('queueonly-37.csv')),('settled',Path('pursuitsettled-37.csv')),('queuesettled',Path('queuesettled-37.csv'))]:
 if not p.with_suffix('.log').exists():continue
 d=read(p); m=stats(p); m.pop('finish_times')
 print(tag,'gate',json.dumps(m),flush=True)
 for sec in (501.65,517,525,545,575,600,630,660):
  k=np.searchsorted(d['sec'][:,0],sec)
  if k>=len(d['sec']):continue
  active=(d['lap'][k,:]<=5)&(d['run'][k,:]==0)&(d['pit'][k,:]==0)
  stops=active&(abs(d['v'][k,:])<0.7)
  print(tag,sec,'active',int(active.sum()),'stops',int(stops.sum()),'blocker',*[round(float(d[f][k,11]),3) for f in ('s','v','run','dnf')],flush=True)
 for i in range(24):
  where=np.flatnonzero(d['run'][:,i]!=0)
  if len(where):
   k=where[0]; print(tag,'first retirement of',i+1,*[float(d[f][k,i]) for f in ('sec','s','t','dnf')],flush=True)
