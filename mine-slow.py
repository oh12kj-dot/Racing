import numpy as np,json
from pathlib import Path
frames=np.asarray(json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())['frames'])
length=float(json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())['length'])
for seed in (1,4,1812594824,37):
 p=Path(f'../race-passing-20261212/queueonly-{seed}.csv')
 with p.open() as f:
  names=next(f).strip().split(',');d=np.loadtxt(f,delimiter=',').reshape(-1,24,len(names))
 a=dict(zip(names,d.transpose(2,0,1))); s,t,tm=a['s'],a['t'],a['sec']; allrows=[]
 fastest={}
 for k,station in enumerate(np.arange(0,length,25)):
  ok=(abs(s-station)<=15)&(a['pit']==0)&(a['run']==0)&(a['edge']>1.)&(a['lap']>=1)&(a['lap']<=5)
  if ok.any():fastest[k]=np.quantile(a['v'][ok],.75)
 free=np.interp(s,np.array(list(fastest))*25,np.array(list(fastest.values())))
 for i in range(24):
  ds=(s-s[:,i,None]+length/2)%length-length/2
  dt=abs(t-t[:,i,None]); good=(ds>4.5)&(ds<18)&(dt<1.75)&(a['pit']==0)&(a['run']==0)&(a['lap']==a['lap'][:,i,None])
  rank=np.where(good,ds,length); j=rank.argmin(axis=1); r=np.arange(len(j))
  kappa=np.interp(s[:,i],frames[:,0],frames[:,12])
  ahead=np.interp((s[:,i]+42)%length,frames[:,0],frames[:,12])
  lon=(a['v'][:,i]>=9.72)&(a['v'][:,i]<=20.83)&(a['v'][r,j]<=20.83)&(abs(a['v'][:,i]-a['v'][r,j])<3)
  own=(a['edge'][:,i]>1.3)&(a['edge'][r,j]>1.3)&(a['run'][:,i]==0)&(a['pit'][:,i]==0)&(a['lap'][:,i]<=5)
  angle=(abs(a['heading'][:,i])<.18)&(abs(a['heading'][r,j])<.22)
  room=np.maximum(np.interp(s[:,i],frames[:,0],frames[:,10])-t[:,i],np.interp(s[:,i],frames[:,0],frames[:,11])+t[:,i])
  mask=lon&own&angle&(free[:,i]>a['v'][:,i]+6)&(abs(kappa)<.005)&(abs(ahead)<.012)&(room>4.5)&(rank[r,j]<length)&(tm[:,i]>18)
  breaks=np.flatnonzero(np.r_[True,(mask[1:]!=mask[:-1])|(j[1:]!=j[:-1]),True])
  for lo,hi in zip(breaks[:-1],breaks[1:]):
   if mask[lo] and hi-lo>=35:
    mid=(lo+hi)//2
    allrows.append((round((hi-lo)*.05,2),round(tm[lo,i],2),i+1,j[mid]+1,int(a['lap'][mid,i]),round(s[lo,i],1),round(s[hi-1,i],1),round(a['v'][mid,i]*3.6,1),round(rank[mid,j[mid]],1),round(free[mid,i]*3.6,1)))
 print(seed,len(allrows),sorted(allrows,reverse=True)[:16])
