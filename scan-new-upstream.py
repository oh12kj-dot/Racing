from pathlib import Path
import sys,json,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
f=json.load(open(p/'assets/tracks/aoyama_ring.frames.json')); L=f['length']; A=np.array(f['frames']); fs=A[:,0]
for fn in sorted((p.parent/'queue-release-final-20261212').glob('instant-stock-[19][21].csv')):
 if not fn.with_suffix('.log').exists():continue
 d=read(fn); s,t,v,tm=(d[x] for x in ('s','t','v','sec')); hd=d['heading']; ok=(d['run']==0)&(d['pit']==0)&(d['lap']<=5)
 bins=(s/20).astype(int); free=(d['leadgap']>70)&ok&(d['edge']>1)&(np.abs(hd)<.10)
 nominal=np.array([np.median(v[(bins==i)&free]) if np.count_nonzero((bins==i)&free)>15 else np.nan for i in range(int(L/20)+1)])
 q=np.arange(len(s)); out=[]
 for j in range(24):
  ds=(s-s[:,j,None]+L/2)%L-L/2; dl=t-t[:,j,None]; same=(abs(dl)<2.)&ok
  wh=np.argmin(np.where(same&(ds>4.8)&(ds<100),ds,np.inf),axis=1)
  h=(q,wh); u=v[h]; g=ds[h]-4.8-2.4*(abs(hd[h])+abs(hd[:,j])); ve=v[:,j]; re=nominal[bins[h]]
  leader=(ds[h]>15)&(ds[h]<95)&same[h]&(u>12)&(u<ve-1.0)&(re-u>8)&(abs(hd[h])<.15)
  straight=np.max([np.abs(np.interp((s[:,j]+dx)%L, fs,A[:,-1])) for dx in [0,12,25,40]],axis=0)<.011
  front=g+u*u/21-.43*ve-ve*ve/17.6
  rw=np.argmax(np.where(same&(ds< -4.9)&(ds> -60),ds,-np.inf),axis=1); rr=(q,rw); vr=v[rr]
  rear=np.where(same[rr]&(ds[rr]<-4.9)&(ds[rr]>-60),-ds[rr]-4.9+ve*ve/22-(vr*.48+.48**2+(vr+.96)**2/18),100.)
  keep=np.zeros(len(q),bool)
  for ofs in [25,35,45,55]:
   future=np.minimum(q+ofs,len(q)-1)
   fdx=(s[future,wh]-s[future,j]+L/2)%L-L/2
   keep|=(v[future,j]<21)&(v[future,wh]<22)&(fdx>3)&(fdx<25)&(abs(t[future,wh]-t[future,j])<2.1)
  flank=np.zeros(len(q),bool)
  for side in [-1,1]:
   target=t[h]+side*2.8
   wall=np.ones(len(q),bool)
   for step in [0,10,25,45,60]:
    now=(s[:,j]+step)%L
    wall&=(target<np.interp(now,fs,A[:,-3])-1.25)&(target>-np.interp(now,fs,A[:,-2])+1.25)
   occupancy=(ds> -20)&(ds<65)&(abs(t-target[:,None])<2.15)&ok
   occupancy[q,j]=False; occupancy[h]=False
   flank|=wall&~occupancy.any(1)
  z=np.where(leader&straight&(front>=1.25)&(rear>=1.25)&keep&flank&(ve>=20)&(ve<=40)&ok[:,j]&(abs(hd[:,j])<.15)&(tm[:,j]>20))[0]
  for chunk in np.split(z,np.flatnonzero((np.diff(z)>1)|(np.diff(wh[z])!=0))+1):
   if len(chunk)<3:continue
   n=chunk[len(chunk)//2]; k=wh[n]
   out.append((len(chunk),float(tm[n,j]),j+1,k+1,float(s[n,j]),float(ve[n]),float(u[n]),float(front[n]),float(rear[n]),float(re[n])))
 print(fn.name,sorted(out,reverse=True)[:25],flush=True)


