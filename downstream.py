from pathlib import Path
import sys,numpy as np
base=Path(__file__).resolve().parent
sys.path.insert(0,str(base.parent/'drive-audit-20261211'))
from compare_data import frames, starts, read
for p in (base.parent/'race-passing-20261212'/'queueonly-37.csv',base.parent/'rejoin-asphalt-20261212'/'align2-37.csv'):
 d=read(p)
 s,t,v,tm,lap,hd=(d[k] for k in 's t v sec lap heading'.split())
 ed=np.minimum(np.interp(s,frames[:,0],frames[:,10])-t,np.interp(s,frames[:,0],frames[:,11])+t)
 mark=starts((ed<-.5)&(lap>=1)&(lap<=5)&(tm>=15)&(d['pit']==0)&(d['run']==0),6)
 print(p.stem)
 print(*[(int(a),int(((s>=a)&(s<a+250)&mark&(tm>200)).sum())) for a in np.arange(0,4140,250)],sep=' ')
 print(*[(j+1, int(mark[:,j].sum())) for j in range(24)])
 for k,j in zip(*np.where(mark&(tm>=200)&(tm<300))):
  w=max(0,k-20)
  print(tm[k,j],j+1,lap[k,j],int(s[k,j]),round(v[k,j]*3.6),round(hd[k,j],2),round(ed[k,j],1),round(d['leadgap'][w,j],1),round(d['brake'][w,j],1),round(d['v'][w,j]*3.6))
