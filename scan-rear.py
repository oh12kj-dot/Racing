from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
L=4139.08709
for f in sorted((p.parent/'rejoin-asphalt-20261212').glob('release-v7-full-*.csv')):
 x=read(f); s,t,h=(x[k] for k in ('s','t','heading'))
 ds=(np.roll(s,-1,axis=0)-np.roll(s,1,axis=0)+L/2)%L-L/2
 vs=ds/.1; vt=(np.roll(t,-1,axis=0)-np.roll(t,1,axis=0))/.1
 cand=[]
 for j in range(24):
  d=(s-s[:,j,None]+L/2)%L-L/2
  lat=t-t[:,j,None]
  for k in range(24):
   if j==k: continue
   q=((vs[:,j]<-.35)&(vs[:,j]>-6.)&(d[:,k]<-3.7)&(d[:,k]>-10)&
       (np.abs(lat[:,k])<3.0)&(np.hypot(vs[:,k],vt[:,k])<.25)&
       (d[:,k]-.6*vs[:,j]>-4.8)&(x['pit'][:,j]==0)&(x['run'][:,j]==0)&
       (x['edge'][:,j]>0)&(x['sec'][:,j]>20))
   z=np.flatnonzero(q)
   ids=z[np.r_[0,np.flatnonzero(np.diff(z)>40)+1]] if len(z) else []
   for i in ids: cand.append((x['sec'][i,j],j+1,k+1,round(s[i,j],1),round(h[i,j],2),bool(np.cos(h[i,j])>=.45)))
 print(f.stem,sorted(cand),flush=True)
