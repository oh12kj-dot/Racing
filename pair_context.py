import collections,json,math,sys
from pathlib import Path
import numpy as np
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
from itertools import combinations
asset=json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())
length=asset['length']
for seed in (1,4,1812594824,37):
 for arm in ('stock','settled'):
  p=Path('../race-dynamics-review-20261212')/f'inward-{seed}.csv' if arm=='stock' else Path(f'pursuitsettled-{seed}.csv')
  if seed==37 and arm=='stock':p=Path('../aoyama-blue-20261212/stock-37.csv')
  if not p.with_suffix('.hits').exists():continue
  d=read(p); q=(d['lap']>=1)&(d['lap']<=5)&(d['run']==0)&(d['pit']==0)&(d['sec']>=10)&(d['v']>15)&(d['edge']>.7)
  n=q.sum(axis=1); active_s=float(np.sum(n*(n-1)/2))*.05
  p_s=f_s=0.
  for i,j in combinations(range(24),2):
   ds=abs((d['s'][:,i]-d['s'][:,j])+length*(d['lap'][:,i]-d['lap'][:,j]))
   lat=abs(d['t'][:,i]-d['t'][:,j])
   active=q[:,i]&q[:,j]; close=active&(ds>5)&(ds<25); p_s+=close.sum()*.05
   follow=close&(lat<1.2); seq=np.diff(np.r_[False,follow,False].astype(int));dur=np.flatnonzero(seq<0)-np.flatnonzero(seq>0)
   f_s+=dur[dur>=30].sum()*.05
  print(f'{seed} {arm} {f_s:.2f} follow pair-s, {active_s/60:.2f} all active pair-min, {p_s/60:.2f} close pair-min, {f_s/(active_s/60):.2f} and {f_s/(p_s/60):.2f} follow s/pair-min')
  if seed==1812594824:
   hits=json.loads(p.with_suffix('.hits').read_text())
   print(arm,'after 208.6s:',[h for h in hits if h[0]>=208.6])
