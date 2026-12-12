'''Read-only screen using ego's delayed view, not peers' controls or future telemetry.

All times and ranges are generic observation/forecast limits, not track gates.
Possible means a scenario requires more reserve, not that a collision is certain.
'''
from collections import defaultdict
from math import sin,cos
from pathlib import Path
import json
import sys

def read(path, rig="ridge"):
    # Replay target family, supplied explicitly; peer extents are logged from its view.
    size=json.loads((Path(__file__).parent / "assets" / "vehicles" / f"gt3_{rig}.spec.json").read_text())["dimensions"]
    fs=defaultdict(dict)
    actual_dims={}
    for l in Path(path).open():
        p=l.split()
        if len(p)<8 or p[0] not in ('CLUSTER_CAR','CLUSTER_PEER'):continue
        tick,ego=map(int,p[1:3]); f=fs[tick].setdefault(ego,{})
        if p[0]=='CLUSTER_CAR':
            fields=dict(z.split('=',1) for z in p[7:] if '=' in z)
            s,t,v,yaw=map(float,p[3:7])
            # The own brake bound is calculated before the controller.
            f[ego]=dict(ds=0.,t=t,sd=v,yaw=yaw,brake=0.,hl=size["length"]*.5,hw=size["width"]*.5,td=0.,
                        a=float(fields['a'].split('/')[0]),pedal=float(fields['brake']))
        else:
            i=int(p[3])
            f[i]={k:float(v) for k,v in (z.split('=') for z in p[4:])}
            if 'hl' in f[i] and 'hw' in f[i]:
                actual_dims[i]=(f[i]['hl'],f[i]['hw'])
    for scene in fs.values():
        for ego,f in scene.items():
            if ego in f and ego in actual_dims:
                f[ego]['hl'],f[ego]['hw']=actual_dims[ego]
    return fs

def pack(f,ego,lag,drift,lift=0.):
    dt=.05
    dims={}
    for i,p in f.items():
        s,c=abs(sin(p['yaw'])),abs(cos(p['yaw']))
        dims[i]=(s*p['hw']+c*p['hl'], s*p['hl']+c*p['hw'])
    x={i:p['ds'] for i,p in f.items()}
    v={i:p['sd'] for i,p in f.items()}
    onset={i:(0. if p['brake']>=3.0 else None) for i,p in f.items()}
    if all(s is None for s in onset.values()): return None
    sources=tuple(i for i,h in onset.items() if h is not None)
    minimum={}; warnings={}; rear_margin=1000.
    for j in range(1,27):
        h=j*dt
        lat={i:p['t']+(max(-2.,min(2.,p['td']))*min(.4,h) if drift else 0.) for i,p in f.items()}
        seq=sorted(f,key=lambda i:x[i],reverse=True)
        for n,i in enumerate(seq):
            for k in seq[:n]:
                lateral=abs(lat[k]-lat[i]) - dims[k][1]-dims[i][1]
                if lateral>.20:continue
                bumper=x[k]-x[i]-dims[k][0]-dims[i][0]
                imminent=(x[k]-x[i])<=max(10.,v[i]*.45)
                if imminent and onset[k] is not None and h>=onset[k] and onset[i] is None:
                    onset[i]=h+lag
                if i!=ego and k!=ego:continue
                if k==ego:
                    rear_margin=min(rear_margin,bumper)
                if onset[k] is None or h<onset[k]:continue
                # Match observed or scenario braking over a short wave, comparing
                # stops at a common residual rolling speed, not a full stop to 0.
                # Use equal conservative decel for unknown peer ability here;
                # sensitivity runs can change this without treating it as measured.
                floor=max(0.,min(v[i],v[k])-12.)
                cap_i=f[i].get('a',16.)
                cap_k=f[k].get('a',16.)
                dist=lambda vel,a:(vel*vel-floor*floor)/(2*a)
                reserve=bumper-max(0.,v[i]*.18+dist(v[i],cap_i)-dist(v[k],cap_k))
                minimum[(i,k)]=min(minimum.get((i,k),float('inf')),reserve)
                if reserve<0 and (i,k) not in warnings:warnings[i,k]=h

        for i in seq:
            a=0.
            if onset[i] is not None and h>=onset[i]:
                a=min(f[i].get('a',16.),f[i]['brake'] if i in sources else 12.)
            if i==ego:a=max(a,lift)
            x[i]+=v[i]*dt-.5*a*dt*dt
            v[i]=max(1.,v[i]-a*dt)
    return sources,warnings,minimum,rear_margin,onset

def sample(f,ego,lift=0.):
    if not all('hl' in x and 'hw' in x for x in f.values()):return None
    return [pack(f,ego,lag,drift,lift) for lag in (.18,.34) for drift in (False,True)]

def report(src,ego,focus=None):
    for tick,view in sorted(read(src).items()):
        if focus and not focus[0]<=tick<=focus[1]:continue
        f=view.get(ego,{})
        if ego not in f:continue
        v=sample(f,ego)
        if v is None:continue
        slow=sample(f,ego,2.)
        def pretty(q):
            return None if q is None else (q[0],{p:round(t,3) for p,t in q[1].items()},
                {p:round(m,3) for p,m in q[2].items()},round(q[3],2))
        print(round(tick/60-2,3),sorted(f),f[ego]['pedal'],[pretty(q) for q in v],
            'lift',[(None if q is None else round(q[2].get((ego,9),99.),3)) for q in slow])
if __name__=='__main__':report(sys.argv[1],int(sys.argv[2]),tuple(map(int,sys.argv[3:])) or None)
