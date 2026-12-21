from pathlib import Path
import numpy as np, json, sys
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
L=float(json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())['length'])
def measure(p):
 a=read(p); valid=(a['lap']>=1)&(a['lap']<=5)&(a['run']==0)&(a['pit']==0)&(a['sec']>=10)&(a['v']>35)&(a['edge']>0.8)
 shift=opportunity=0.; batches=0
 for i in range(24):
  for j in range(24):
   if i==j:continue
   ds=a['s'][:,j]-a['s'][:,i]+L*(a['lap'][:,j]-a['lap'][:,i])
   dr=a['v'][:,i]-a['v'][:,j]
   lat=abs(a['t'][:,i]-a['t'][:,j])
   eligible=valid[:,i]&valid[:,j]&(ds>7)&(ds<25)&(dr>.3)&(lat<2)
   opportunity+=eligible.sum()*.05
   seq=np.diff(np.r_[False,eligible&(lat>.65)&(lat<1.75),False].astype(int))
   spans=np.flatnonzero(seq<0)-np.flatnonzero(seq>0);spans=spans[spans>=12]
   batches+=len(spans);shift+=spans.sum()*.05
 return round(shift,2),batches,round(opportunity,2),round(100*shift/opportunity,2)
for seed in (1,4,1812594824,37):
 for arm in ('stock','settled','room'):
  p=Path('../race-dynamics-review-20261212')/f'inward-{seed}.csv' if arm=='stock' else Path(f'pursuit{arm}-{seed}.csv')
  if seed==37 and arm=='stock':p=Path('../aoyama-blue-20261212/stock-37.csv')
  if p.with_suffix('.log').exists(): print(seed,arm,*measure(p),flush=True)
