import numpy as np,sys
from pathlib import Path
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
for arm,fn in [('stock','../aoyama-blue-20261212/stock-37.csv'),('settled','pursuitsettled-37.csv')]:
 d=read(Path(fn))
 print(arm)
 for sec in np.arange(150,651,25):
  k=np.searchsorted(d['sec'][:,0],sec)
  if k>=len(d['sec']):break
  m=np.flatnonzero((d['v'][k,:]<2)&(d['pit'][k,:]==0)&(d['run'][k,:]==0)&(d['lap'][k,:]<=5))
  if len(m)>0:print(sec,len(m),[(i+1,round(d['s'][k,i],1),round(d['t'][k,i],1),round(d['v'][k,i],2),round(d['heading'][k,i],1),round(d['leadgap'][k,i],1),round(d['throttle'][k,i],2),round(d['brake'][k,i],2)) for i in m])
 for i in range(24):
  mask=(abs(d['v'][:,i])<.7)&(d['pit'][:,i]==0)&(d['run'][:,i]==0)&(d['lap'][:,i]<=5)&(d['sec'][:,i]>60)
  dx=np.diff(np.r_[False,mask,False].astype(int))
  i0=np.flatnonzero(dx>0);i1=np.flatnonzero(dx<0)
  for a,b in zip(i0,i1):
   if b-a>=100: print('stall',i+1,d['sec'][a,i],round((b-a)*.05,1),*(round(d[f][a,i],2) for f in ('s','t','heading','leadgap','throttle','brake')));break
