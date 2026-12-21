import json
import sys
from pathlib import Path
from statistics import median
import numpy as np
here=Path(__file__).resolve().parent
p=here.parent/'race-passing-20261212'
sys.path.insert(0,str(p))
import os
os.chdir(p)
from passing_metrics import stats, read, L
from itertools import combinations
seed_ids=[1,4,1812594824,37]
def queue_exposure(d):
  res=0.
  a=d['t']; v=d['v']; s=d['s']; tt=d['sec'];lap=d['lap']; r=d['run']; pit=d['pit']; e=d['edge']
  total=(tt>22)&(r==0)&(lap>=1)&(lap<=5)&(pit==0)&(e>1.2)
  slow=total&(v>7)&(v<21)
  for i in range(24):
   rel=(s-s[:,i,None]+L*.5)%L-L*.5
   lead=((rel>4.2)&(rel<24)&(np.abs(a-a[:,i,None])<1.5)&total&(v<23)&(v>7)).any(axis=1)
   res+=float(np.count_nonzero(slow[:,i]&lead)*.05)
  return round(res,2)
out={}
for seed in seed_ids:
   a=p/f'queueonly-{seed}.csv'
   b=here/f'release-v6-full-{seed}.csv'
   if not b.with_suffix('.hits').exists():continue
   aa,bb=stats(a),stats(b)
   da,db=read(a),read(b)
   aa['creep_car_s']=queue_exposure(da)
   bb['creep_car_s']=queue_exposure(db)
   med=median(bb['finish_times'][k]-v for k,v in aa['finish_times'].items() if k in bb['finish_times'])
   out[seed]=dict(stock=aa,trial=bb,paired_finish_median_diff_s=round(med,3))
   fields=['finish','deep','off','hits','passes_clean','passes_top12','mean_active_kmh','creep_car_s']
   print(seed, {k:[aa[k],bb[k]] for k in fields}, 'median paired',round(med,3),flush=True)
(here/'release-v6-full-results.json').write_text(json.dumps(out,indent=2))





