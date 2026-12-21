import sys,numpy as np
from pathlib import Path
base=Path(__file__).resolve().parent
sys.path.insert(0,str(base.parent/'drive-audit-20261211'))
from compare_data import read
for arm,p in [('stock',base.parent/'race-passing-20261212'/'queueonly-37.csv'),('trial',base.parent/'rejoin-asphalt-20261212'/'align2-37.csv')]:
 d=read(p)
 for j in [1,21]:
  k=np.flatnonzero(d['run'][:,j]!=0)
  if k.size: c=k[0]
  else:c=len(d['sec'])-1
  print(arm,j+1,'final')
  for ix in sorted(set([max(0,c-b) for b in (0,20,100,400,600,1200,1300,1500)])):
   print([d[z][ix,j] for z in ('sec','s','t','v','lap','heading','edge','brake','throttle','run','dnf','leadgap')])
