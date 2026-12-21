from pathlib import Path
import sys
import numpy as np
p=Path(__file__).resolve().parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
d=read(p.parent/'rejoin-asphalt-20261212'/'align2-37.csv')
print('t,car_a,car_b,s_a,s_b,ds,dt,v_a,v_b,heading_a,heading_b,latclose,lat_projected_0.5,brake_a,brake_b,throttle_a,throttle_b')
for a,b,ts in [(16,18,np.arange(244,246.55,.25)),(5,10,np.arange(264.5,266.3,.25)),(9,10,np.arange(264,266.3,.25))]:
 for t in ts:
  i=np.searchsorted(d['sec'][:,0],t)
  s,x,v,h,br,th=(d[k][i,[a-1,b-1]] for k in ['s','t','v','heading','brake','throttle'])
  ds=s[1]-s[0]; dt=x[1]-x[0]; dy=np.dot(v*np.sin(h),[-1,1])
  print(','.join(str(round(float(y),3)) for y in [t,a,b,*s,ds,dt,*(v*3.6),*h,dy,dt+.5*dy,*br,*th]))
