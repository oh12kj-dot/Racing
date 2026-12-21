"""Shadow decision evidence only. Neither acceptance nor runtime actuation."""
from collections import Counter, defaultdict
from pathlib import Path
import csv, hashlib, json, math, sys
import numpy as np

home=Path(__file__).resolve().parent
seeds=(1,4,1812594824,37)
variants=sys.argv[1:] or ['shadow','shadow2']
def digest(path):
    h=hashlib.sha256()
    with path.open('rb') as f:
        for b in iter(lambda:f.read(1024*1024),b''):
            h.update(b)
    return h.hexdigest()
def trace(path):
    with path.open() as f:
        fields=next(f).strip().split(',')
        a=np.loadtxt(f,delimiter=',').reshape(-1,24,len(fields))
    return dict(zip(fields,a.transpose(2,0,1)))
def dedup(rows):
    seen=[]
    last={}
    for row in rows:
        tick,ego,opp,s,reason,side,*x=row
        key=(ego,opp,reason)
        if tick-last.get(key,-10000)>60:seen.append(row)
        last[key]=tick
    return seen
result={}
for arm in variants:
    result[arm]={}
    for seed in seeds:
        f=home/f'{arm}-{seed}.csv'
        if not f.with_suffix('.hits').exists():continue
        baseline=(home.parent/'race-passing-20261212'/f'queueonly-{seed}.csv')
        identical=digest(f)==digest(baseline)
        d=trace(f); rows=[]
        for ln in f.with_suffix('.err').read_text().splitlines():
            if not ln.startswith('REACH '):continue
            _,tk,ego,opp,s,reason,side,*x=ln.split()
            rows.append((int(tk),int(ego),int(opp),float(s),reason,float(side),*map(float,x)))
        attempts=dedup(rows)
        calibration={}
        seen=set()
        for horizon in (0.5,1.,2.,3.):
            errors=[]
            for tick,ego,opp,s,reason,sgn,gap,v,lead,ego_a,lead_a,detail in rows:
                j=np.searchsorted(d['tick'][:,0],tick)
                k=np.searchsorted(d['tick'][:,0],tick+int(60*horizon))
                if k>=len(d['tick']) or j>=len(d['tick']) or d['run'][k,opp]!=0 or d['pit'][k,opp]!=0:
                    continue
                key=(tick,opp)
                if key in seen:continue
                seen.add(key)
                dt=(d['tick'][k,opp]-d['tick'][j,opp])/60
                # Start from observed truth to isolate acceleration-envelope error.
                # No cap here; this tests the proposed upper acceleration without
                # confounding it with the current speed/delay error or the cap guess.
                errors.append(float(d['v'][k,opp]-d['v'][j,opp]-lead_a*dt))
            seen.clear()
            calibration[str(horizon)]={'n':len(errors), 'over_0_6':sum(e>0.6 for e in errors),
                'p95_excess_mps':round(float(np.percentile(errors,95)),3) if errors else None,
                'maximum_excess_mps':round(max(errors),3) if errors else None}
        result[arm][seed]={'bit_identical':identical,'counts':dict(Counter(r[4] for r in rows)),
            'episodes':dict(Counter(r[4] for r in attempts)), 'reachable':[
                {'tick':r[0], 'ego':r[1]+1, 'lead':r[2]+1, 's':r[3], 'gain':r[-1]} for r in attempts if r[4]=='reachable'],
            'lead_upper_calibration':calibration}
print(json.dumps(result,indent=2))
