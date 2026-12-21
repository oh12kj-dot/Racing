from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
d=read(p.parent/'rejoin-asphalt-20261212'/'align3-37.csv')
for a,b,st,et in [(4,2,193,194.5),(6,2,291.1,292.7)]:
 print(a,b)
 for t in np.arange(st,et,.1):
  i=np.searchsorted(d['sec'][:,0],t)
  s,x,v,h=(d[z][i,[a-1,b-1]] for z in ['s','t','v','heading'])
  hl=sum(2.35*abs(np.cos(h))+abs(np.sin(h)))
  hw=sum(abs(np.cos(h))+2.35*abs(np.sin(h)))
  xdot=(d['t'][i+1,[a-1,b-1]]-d['t'][i-1,[a-1,b-1]])/.1
  vl=(d['s'][i+1,b-1]-d['s'][i-1,b-1])/.1
  ve=max(0,v[0]*np.cos(h[0]))
  gap=s[1]-s[0]-hl
  valid=[]
  for dt in np.arange(0,1.51,.1):
   alive=min(dt,max(0.,vl)/10.)
   need=gap+vl*alive-5*alive**2-ve*dt
   lat=x[1]-x[0]+dt*(xdot[1]-xdot[0])
   if need<=2.5 and abs(lat)<=hw+.25+.30*dt:valid.append((round(dt,1),round(float(need),1),round(float(lat),1)))
  print(round(float(d['sec'][i,0]),2),round(float(gap),1),np.round(xdot,1),round(float(vl),1),round(float(ve),1),valid)
