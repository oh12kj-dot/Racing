from pathlib import Path
import sys,numpy as np
p=Path(__file__).resolve().parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
L=4139.5
for path in sorted((p.parent/'race-passing-20261212').glob('queueonly-*.csv'))+[p.parent/'rejoin-asphalt-20261212'/'align3-37.csv']:
 d=read(path)
 s,t,v,tm,lap,hd,run,pit=(d[k] for k in 's t v sec lap heading run pit'.split())
 sd=np.clip(np.gradient(s,axis=0)/.05,-10,100)
 td=np.gradient(t,axis=0)/.05
 episodes=[]
 for i in range(24):
  active=(run[:,i]==0)&(pit[:,i]==0)&(tm[:,i]>=20)&(v[:,i]>.5)&(v[:,i]<=60)&(abs(hd[:,i])<.40)
  for j in range(24):
   if i==j:continue
   ds=(s[:,j]-s[:,i]+L/2)%L-L/2
   dl=t[:,j]-t[:,i]; end=dl+.6*(td[:,j]-td[:,i])
   latgap=np.where(dl*end<=0,0,np.minimum(abs(dl),abs(end)))
   hl=2.35*(abs(np.cos(hd[:,i]))+abs(np.cos(hd[:,j])))+1.0*(abs(np.sin(hd[:,i]))+abs(np.sin(hd[:,j])))
   hw=1.0*(abs(np.cos(hd[:,i]))+abs(np.cos(hd[:,j])))+2.35*(abs(np.sin(hd[:,i]))+abs(np.sin(hd[:,j])))
   gap=ds-hl
   cap=np.where(gap<=2.5,0,np.sqrt(12*np.maximum(0,gap-2.5-v[:,i]*.30+np.maximum(0,sd[:,j])**2/20)))
   ids=np.flatnonzero(active&(run[:,j]==0)&(pit[:,j]==0)&(abs(hd[:,j])>=.82)&(ds>=0)&(ds<=18)&(sd[:,i]-sd[:,j]>.8)&(latgap<hw+.25)&(v[:,i]>cap+.3))
   if ids.size:
    first=np.r_[0,np.flatnonzero(np.diff(ids)>40)+1]
    for k in ids[first]:
     episodes.append((float(tm[k,i]),i+1,j+1,round(s[k,i]),round(gap[k],1)))
 print(path.stem,len(episodes),sorted(episodes),flush=True)
