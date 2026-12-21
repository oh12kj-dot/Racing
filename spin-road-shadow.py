from pathlib import Path
import json,sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read,frames
L=float(json.loads((p.parents[1]/'assets/tracks/aoyama_ring.frames.json').read_text())['length'])
for path in sorted((p.parent/'race-passing-20261212').glob('queueonly-*.csv'))+[p.parent/'rejoin-asphalt-20261212'/'align3-37.csv']:
 d=read(path)
 s,t,v,tm,lap,h,run,pit,e=(d[k] for k in 's t v sec lap heading run pit edge'.split())
 SD=np.clip(((np.roll(s,-1,axis=0)-np.roll(s,1,axis=0)+L/2)%L-L/2)/.1,-10,100)
 TD=np.gradient(t,axis=0)/.05
 lowcurv=np.ones(s.shape,bool)
 for ds in [0,10,20,35,50,65]:lowcurv&=np.abs(np.interp((s+ds)%L,frames[:,0],frames[:,-1]))<.013
 eps=[]
 for i in range(24):
  all_ds=(s-s[:,i,None]+L/2)%L-L/2; all_t=t-t[:,i,None]
  ally=(abs(all_ds)<12)&(abs(all_t)<4)&(run==0)&(pit==0); ally[:,i]=False
  act=(run[:,i]==0)&(pit[:,i]==0)&(tm[:,i]>=20)&(v[:,i]>.5)&(v[:,i]<=60)&(abs(h[:,i])<.40)&(e[:,i]>0)&lowcurv[:,i]
  for j in range(24):
   if i==j:continue
   ds=all_ds[:,j]; dl=all_t[:,j]; cl=SD[:,i]-SD[:,j]
   z=np.flatnonzero(act&(run[:,j]==0)&(pit[:,j]==0)&(abs(h[:,j])>=.82)&(ds>=0)&(ds<=18)&(cl>.8)&(e[:,j]>.25)&(ally.sum(axis=1)-ally[:,j]==0))
   if not z.size:continue
   a,b=h[z,i],h[z,j]
   hl=2.35*(abs(np.cos(a))+abs(np.cos(b)))+1.*(abs(np.sin(a))+abs(np.sin(b)))
   hw=1.*(abs(np.cos(a))+abs(np.cos(b)))+2.35*(abs(np.sin(a))+abs(np.sin(b)))
   gap=ds[z]-hl
   vl=np.maximum(0,SD[z,j])
   danger=np.zeros(len(z),bool)
   for dt in np.arange(0,1.01,.1):
    alive=np.minimum(dt,vl/10)
    fore=gap+vl*alive-5*alive**2-v[z,i]*np.cos(a)*dt
    lat=dl[z]+dt*(TD[z,j]-TD[z,i])
    danger|=(fore<=2.50)&(abs(lat)<=hw+.25+.30*dt)
   ids=z[danger]
   if ids.size:
    first=np.r_[0,np.flatnonzero(np.diff(ids)>40)+1]
    for k in ids[first]: eps.append((float(tm[k,i]),i+1,j+1,round(s[k,i])))
 print(path.stem,len(eps),sorted(eps),flush=True)
