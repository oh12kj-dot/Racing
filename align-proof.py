"""Targeted oscillator/follower proof; also makes prior-state comparison explicit."""
from pathlib import Path
import numpy as np
import json
import collections

def first_diff(a,b):
    with a.open('rb') as a,b.open('rb') as b:
        for n,(x,y) in enumerate(zip(a,b)):
            if x!=y:
                if not x.endswith(b'\n') or not y.endswith(b'\n'): return None
                return n,x.decode().strip(),y.decode().strip()
    return None

def read(path):
    lines=path.read_text().splitlines()
    if (len(lines)-1)%24:
        lines=lines[:1+((len(lines)-1)//24)*24]
    import io
    a=np.loadtxt(io.StringIO('\n'.join(lines[1:])),delimiter=',').reshape(-1,24,len(lines[0].split(',')))
    return dict(zip(lines[0].split(','),a.transpose((2,0,1))))

def range_ticks(path,car):
    groups=[]
    for l in path.read_text().splitlines():
        z=l.split()
        if len(z)!=7 or z[0]!='FLAG' or int(z[2]) != car-1 or z[3]!='true':continue
        t=(int(z[1])-120)/60
        if not groups or t-groups[-1][-1]>.2001:groups.append([])
        groups[-1].append(t)
    return [(round(x[0],2),round(x[-1],2),round(len(x)*.2,2)) for x in groups]

for seed,obst,followers,window in [(37,2,(6,8),(196,217)),(4,14,(7,12),(390,412))]:
    a=Path(f'low-{seed}.csv');b=Path(f'align1-{seed}.csv')
    if not b.with_suffix('.log').exists():continue
    out={'seed':seed,'diff':first_diff(a,b)}
    for label,path in [('baseline',a),('damped',b)]:
        d=read(path); tm=d['sec'][:,0]; ix=obst-1; lo,hi=window
        restrict=(tm>=lo)&(tm<=hi)
        times=[202,204,207,211] if seed==37 else [396,400,402,406]
        vel={}
        for s in times:
            j=np.searchsorted(tm,s)
            vel[s]={'obstruction_kmh':round(3.6*d['v'][j,ix],2),'obstruction_s':round(d['s'][j,ix],2),
                    'obstruction_heading':round(d['heading'][j,ix],3),'followers_kmh':
                    [round(3.6*d['v'][j,k-1],2) for k in followers]}
        limits=range_ticks(path.with_suffix('.err'),obst)
        hits=json.loads(path.with_suffix('.hits').read_text())
        out[label]={'flag_ranges':[q for q in limits if q[1]>=lo and q[0]<=hi],
                    'samples':vel,'contacts':len(hits),'contacts_window':[x for x in hits if lo<=x[0]<=hi]}
    print(json.dumps(out),flush=True)
