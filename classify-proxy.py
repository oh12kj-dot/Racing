from pathlib import Path
import numpy as np, json, sys
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
for seed in (1,4,1812594824):
 for arm in ('stock','settled'):
  p=Path('../race-dynamics-review-20261212')/f'inward-{seed}.csv' if arm=='stock' else Path(f'pursuitsettled-{seed}.csv')
  d=read(p); hits=json.loads(p.with_suffix('.hits').read_text())
  counts=[0,0,0]; high=[]
  for sec,i,j,s in hits:
   k=np.searchsorted(d['sec'][:,0],sec); i-=1;j-=1
   racing=(d['lap'][k,[i,j]]>=1)&(d['lap'][k,[i,j]]<=5)&(d['run'][k,[i,j]]==0)
   status=int(racing.sum());counts[status]+=1
   if status==2 and sec>208.6:high.append((sec,i+1,j+1,s,round(d['v'][k,i],1),round(d['v'][k,j],1)))
  print(seed,arm,'post/one active/two active',counts,high if seed==1812594824 else '')
