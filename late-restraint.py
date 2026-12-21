from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
for f in [p.parent/'rejoin-asphalt-20261212'/'align3-37.csv',p/'align3spin-late-37.csv']:
 d=read(f)
 print(f.name)
 for t in [291.4,292.65,294,298,303,305.0,310.0]:
  k=np.searchsorted(d['sec'][:,0],t)
  print(t,[(j+1,round(float(d['s'][k,j]),2),round(float(d['t'][k,j]),2),round(float(d['v'][k,j]*3.6),1),round(float(d['heading'][k,j]),2),round(float(d['brake'][k,j]),2),round(float(d['throttle'][k,j]),2)) for j in [1,5]])
