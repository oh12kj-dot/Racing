import csv,sys
from pathlib import Path
from roster_perceived_preview import read,sample
p=Path(sys.argv[1])
fs=read(p)
def rows(path,lo,hi):
    with open(path) as f:
        rowset={(x['tick'],x['car']):x for x in csv.DictReader(f) if lo<=int(x['tick'])<=hi}
    return rowset
a=rows(p.with_suffix('.csv'),39299,39570)
b=rows('wave-cluster-on.csv',39299,39570)
ix=a.keys()&b.keys()
print('Native rows same',sum(a[k]==b[k] for k in ix),'/',len(ix))
modes={}
streak={}
for key in ('sig','both-front','some-front','both-rear','some-rear','stock pedal','dropped rear','early-feasible'):
    modes[key]=None
for tick,views in sorted(fs.items()):
    if not 39360<=tick<=39540 or 18 not in views:continue
    f=views[18]
    if 18 not in f:continue
    r=sample(f,18); lift=sample(f,18,2.)
    if r is None:continue
    both=lambda k: all(q is not None and k in q[1] for q in r)
    some=lambda k: any(q is not None and k in q[1] for q in r)
    ok=lambda q: q is not None and not q[1] and bool(q[2])
    now=dict(zip(modes,(any(q is not None for q in r),both((18,9)),some((18,9)),
        both((13,18)),some((13,18)),f[18]['pedal']>=.2,13 not in f,
        both((18,9)) and all(ok(q) for q in lift))))
    for name,fired in now.items():
        streak[name]=(streak.get(name,0)+1) if fired else 0
        if fired and modes[name] is None and (streak[name]>=3 or name in ("stock pedal","dropped rear")):
            modes[name]=tick
            print(name,round(tick/60-2,3),
                'gap front, rear',f.get(9,{}).get('ds'),f.get(13,{}).get('ds'),
                'signal',[(q[0] if q else ()) for q in r],
                'front reserve',[round(q[2].get((18,9),float('nan')),2) if q else None for q in r],
                'rear reserve',[round(q[2].get((13,18),float('nan')),2) if q else None for q in r],
                'with gentle front',[round(q[2].get((18,9),float('nan')),2) if q else None for q in lift])
print('Summary',modes)
