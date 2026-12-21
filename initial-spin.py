from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
for f in (p.parent/'rejoin-asphalt-20261212'/'align3-37.csv',p/'align3spin-v2-37.csv'):
 d=read(f)
 print(f.name)
 for t in [193.25,193.5,194.,195.,196.,197.,198.,201.,205.,210.,220.,234.]:
  k=np.searchsorted(d['sec'][:,0],t)
  print(t,[[round(float(d[z][k,j]),3) for z in ('s','t','v','heading','brake','throttle','leadgap','edge')] for j in (1,3,5)])
