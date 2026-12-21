from pathlib import Path
import sys,numpy as np
base=Path(__file__).resolve().parent
sys.path.insert(0,str(base.parent/'drive-audit-20261211'))
from compare_data import read
for p in (base.parent/'race-passing-20261212'/'queueonly-37.csv',base.parent/'rejoin-asphalt-20261212'/'align2-37.csv'):
 d=read(p)
 print(p.stem)
 for car in [2,5,8,9,10,14,16,18,22]:
  j=car-1
  res=[]
  for station in [290,400,800,1400,1500,1850,1900,1950,2100,3150,3250,3300,3340]:
   ids=np.flatnonzero((d['lap'][:,j]==3)&(d['s'][:,j]>=station)&(d['s'][:,j]<station+6))
   if ids.size:
    k=ids[0]
    res.append((station,round(float(d['sec'][k,j]),1),round(d['v'][k,j]*3.6),round(d['t'][k,j],1),round(d['leadgap'][k,j],1)))
  print(car,res)
