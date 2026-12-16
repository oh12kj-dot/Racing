"""Posthoc prediction calibration, not permission to use future ground truth."""
from pathlib import Path
from gt3_first_zero_admission_shadow import native_rows
import argparse,csv,math
import numpy as np

def native(path):
 d={}
 with Path(path).open(encoding='utf8') as f:
    for r in csv.DictReader(f):
        d[int(r['tick'])+120,int(r['car'])]=(float(r['s']),float(r['t']),float(r['v'])/3.6,float(r['heading']))
 return d

def eval_rows(log,csv_path):
 actual=native(csv_path)
 seen=set()
 for a,r,p in native_rows(log):
    tick,ego=map(int,a[:2])
    if ego in seen or not all(a[-2:]):continue
    seen.add(ego)
    _,_,s,t,v,age,reaction,*_=a
    phase=abs(a[11]/v)
    for peer in p:
        cid=int(peer[0]); _,ds,y,vs,vy,*_=peer
        if abs(ds)>4*v or vs<=0:continue
        for tag,h in [('react',reaction),('1s',1.),('return',phase+reaction)]:
            tick1=tick+round(h*60)
            # Extrapolate from the *source instant* of its delayed sample.
            lead=age+(tick1-tick)/60
            station=s+ds+vs*lead
            at=actual.get((tick1,cid))
            if at is None:continue
            source=s+ds
            pred_drift=y+vy*lead
            # Treat the road's nominal centre as a reference that can bend
            # relative to the forecast inertial lateral derivative.
            pred_road=None
            if r[0,0]<=source-s and station-s<=r[-1,0] and r[0,0]<=station-s:
                ref0=np.interp(source-s,r[:,0],r[:,5])
                ref1=np.interp(station-s,r[:,0],r[:,5])
                dh=np.interp(source-s,r[:,0],np.gradient(r[:,5],r[:,0]))
                pred_road=y+(vy-dh*vs)*lead+(ref1-ref0)
            yield tag,ego,cid,tick,(station-at[0],pred_drift-at[1],None if pred_road is None else pred_road-at[1]),lead

def summary(cases):
 for case in cases:
    out=list(eval_rows(*case)); print(Path(case[0]).name)
    for tag in ('react','1s','return'):
        k=[(x[4],x[5]) for x in out if x[0]==tag]
        if not k:continue
        n=[(abs(z[0]),abs(z[1]),abs(z[2]),h*h) for z,h in k if z[2] is not None]
        es=np.array([(abs(z[0]),abs(z[1]),h*h) for z,h in k])
        print(tag,'n',len(k),'actual residual median/p90',np.round(np.quantile(es,[.5,.9],axis=0),3).tolist(),
              'inside both boxes',round(float(np.mean((es[:,0]<=es[:,2])&(es[:,1]<=es[:,2]))),3))
        if n:
          scores=np.asarray(n); print('shared comparison n',len(n),
           'lat median/p90',np.round(np.quantile(scores[:,1:3],[.5,.9],axis=0),3).tolist())

if __name__=='__main__':
 p=argparse.ArgumentParser()
 p.add_argument('root',type=Path)
 a=p.parse_args()
 summary([(p,p.with_suffix('.csv')) for p in sorted(a.root.glob('zeroClocks-*.err'))])
