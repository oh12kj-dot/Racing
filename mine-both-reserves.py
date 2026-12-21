from pathlib import Path
import sys,json,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
root=p.parents[1]
f=json.loads((root/'assets/tracks/aoyama_ring.frames.json').read_text())
L=f['length']; A=np.array(f['frames'])
files=sorted((p.parent/'rejoin-asphalt-20261212').glob('release-v7-full-*.csv'))
for pth in files:
 d=read(pth); s,t,v,tm,lap=(d[k] for k in ('s','t','v','sec','lap'))
 run=d['run']; pit=d['pit']; hd=d['heading']; ed=d['edge']
 fs=A[:,0]; roadleft=np.interp(s,fs,A[:,-3]); roadright=np.interp(s,fs,A[:,-2]); c=np.interp(s,fs,A[:,-1])
 vmax=np.max([np.abs(np.interp((s+i)%L,fs,A[:,-1])) for i in [0,8,16,25,34,44]],axis=0)
 b=(s/20).astype(int)
 free=(d['leadgap']>70)&(d['run']==0)&(d['pit']==0)&(d['edge']>1)&(np.abs(hd)<.10)&(lap>=1)
 vv=np.array([np.median(v[(b==i)&free]) if np.count_nonzero((b==i)&free)>15 else np.nan for i in range(int(L/20)+1)])
 out=[]
 for j in range(24):
  ds=(s-s[:,j,None]+L/2)%L-L/2; dl=t-t[:,j,None]
  lane=(ds>4.9)&(ds<25)&(abs(dl)<1.6)&(run==0)&(pit==0)
  who=np.argmin(np.where(lane,ds,np.inf),axis=1)
  q=np.arange(len(s)); lead=(q,who)
  r=(v[:,j]>=8.)&(v[:,j]<23)&(tm[:,j]>20)&(lap[:,j]>=1)&(run[:,j]==0)&(pit[:,j]==0)&(ed[:,j]>1)&(np.abs(hd[:,j])<.18)
  r&=lane.any(axis=1)&(v[lead]>=3)&(v[lead]<23)&(np.abs(hd[lead])<.20)&(ed[lead]>0.7)&(vmax[:,j]<.012)&(vv[b[:,j]]-v[lead]>9)
  flank=np.zeros(len(s),bool)
  for side in (-1,1):
   wall=(t[:,j]+side*2.9<roadleft[:,j]-1.25) if side==1 else (t[:,j]+side*2.9>-roadright[:,j]+1.25)
   flank|=wall&~(((ds>-10)&(ds<18)&(np.abs(dl-side*2.9)<2.15)&(run!=2)).any(1))
  hgap=ds[lead]-4.6
  stop=hgap+v[lead]**2/21 - .43*v[:,j] - v[:,j]**2/(2.*8.8)
  r&=flank&(stop>1.25)&(v[:,j]<v[lead]+.25)
  rear_lane=(ds< -4.9)&(ds> -45)&(abs(dl)<2.10)&(run==0)&(pit==0)
  rw=np.argmax(np.where(rear_lane,ds,-np.inf),axis=1)
  rear=(q,rw)
  rear_speed=v[rear]
  rear_reserve=-ds[rear]-4.9+v[:,j]**2/(2*11.)-(rear_speed*.48+.48**2+(rear_speed+.96)**2/(2*9.))
  rear_ok=~rear_lane.any(axis=1)|(rear_reserve>1.25)
  # lead must remain slow with roughly matched pace; avoid early no-benefit when
  # lead and ego are already accelerating naturally. Use retrospective window
  # only as a diagnostic screen, not as future knowledge for a running driver.
  lead_up = v[np.minimum(q+12,len(s)-1),who]-v[lead]
  ego_up = v[np.minimum(q+12,len(s)-1),j]-v[:,j]
  r&=rear_ok&(lead_up<2.0)&(ego_up<2.0)&(v[:,j]>v[lead]-2.0)
  seg=np.flatnonzero(r)
  if not len(seg):continue
  parts=np.split(seg,np.flatnonzero((np.diff(seg)>1)|(np.diff(who[seg])!=0))+1)
  for z in parts:
   if len(z)<6:continue
   i=z[len(z)//2]; k=who[i]
   out.append(dict(n=len(z),a=round(tm[z[0],j],2),t=round(tm[i,j],2),s=round(s[i,j],1),i=j+1,j=k+1,
                   v=round(v[i,j]*3.6,1),lead=round(v[i,k]*3.6,1),free=round(vv[b[i,j]]*3.6,1),
                   g=round(ds[i,k]-4.6,1),reserve=round(stop[i],2),rear_res=round(rear_reserve[i],1) if rear_lane[i].any() else None,leadg=round(d['leadgap'][i,k],1)))
 print(pth.name, sorted(out,key=lambda x:-x['n'])[:35],flush=True)


