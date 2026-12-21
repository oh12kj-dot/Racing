from pathlib import Path
import sys,numpy as np
p=Path(__file__).resolve().parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
for path in [p.parent/'rejoin-asphalt-20261212'/'align2-37.csv', p/'align2forces-37.csv']:
 d=read(path); print(path.name)
 for t in np.arange(291,295,.2):
  k=np.searchsorted(d['sec'][:,0],t)
  print(round(t,2),[tuple(round(float(d[key][k,i-1]),2) for key in ('s','t','v','heading','brake','throttle','edge','leadgap','leadrel')) for i in (2,6,7,8,9,10)])
