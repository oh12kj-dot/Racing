import sys
from pathlib import Path
import numpy as np
p=Path(__file__).resolve().parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
A=read(p.parent/'race-passing-20261212'/'queueonly-37.csv')
B=read(p.parent/'rejoin-asphalt-20261212'/'align2-37.csv')
n=min(len(A['sec']),len(B['sec']))
for j in range(24):
 k=np.flatnonzero(np.abs(A['s'][:n,j]-B['s'][:n,j])>.02)
 if len(k):
  i=k[0]
  print(j+1,B['sec'][i,j],round(B['s'][i,j]),round(B['v'][i,j]*3.6),round(B['heading'][i,j],2),round(B['leadgap'][i,j]))
def show(t,js):
 for d in (A,B):
  i=np.searchsorted(d['sec'][:,0],t)
  print('AB'[d is B],t,[(j,*(round(d[k][i,j-1]*f,2) for k,f in [('s',1),('t',1),('v',3.6),('heading',1),('brake',1),('throttle',1),('edge',1),('leadgap',1),('leadrel',3.6)])) for j in js])
for t in (244.5,245,245.5,246,246.4,246.5,247,248.5):
 show(t,(14,16,18,22))
for t in (264,265,265.5,266,266.5,267,268.5,269):
 show(t,(5,6,7,9,10))
