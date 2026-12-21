from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import frames,starts,read
for f in ['stock-force390','stockspin-road2']:
 p1=p/f'{f}-37.csv'
 d=read(p1)
 s,t,v,tm,lap,hd=(d[k] for k in 's t v sec lap heading'.split())
 ed=np.minimum(np.interp(s,frames[:,0],frames[:,10])-t,np.interp(s,frames[:,0],frames[:,11])+t)
 ok=(lap>=1)&(lap<=5)&(tm>=345)&(tm<=390.05)&(d['pit']==0)&(d['run']==0)
 print(f,'duration',tm[-1,0], 'deep',int(starts((ed<-.5)&ok,6).sum()),'off',int(starts((ed<0)&ok,6).sum()),'kmh',round(3.6*float(v[ok].mean()),2))
 for seconds in [360,365,370,380,390]:
  i=np.searchsorted(tm[:,0],seconds)
  if i>=len(tm):continue
  print(seconds,[(j+1,round(s[i,j]),round(t[i,j],2),round(3.6*v[i,j])) for j in (1,5,7)])
