"""Compare observer logs without slowing players, lifting flags, or changing physics."""
from pathlib import Path
import hashlib
import json
import sys

home=Path(__file__).resolve().parent
# seed, UI id of active rejoin, following UI IDs, event window (seconds)
cases=[
    (1,20,(17,24),(308,320)),
    (4,14,(7,12),(393,412)),
    (37,2,(6,8),(196,217)),
]

def digest_match(a,b):
    with a.open('rb') as x, b.open('rb') as y:
        return all(p == y.read(len(p)) for p in iter(lambda: x.read(1024*512),b''))

def spans(ticks):
    out=[]
    for k in sorted(set(ticks)):
        if not out or k-out[-1][-1]>12:out.append([])
        out[-1].append(k)
    return [[round((z[0]-120)/60,2),round((z[-1]-120)/60,2),round(0.2*len(z),2)] for z in out]

for mode in sys.argv[1:] or ['low']:
    for seed,obstacle,followers,(lo,hi) in cases:
        p=home/f'{mode}-{seed}.err'
        if not p.exists():continue
        obs=[]; caps={f:[] for f in followers}
        for l in p.read_text().splitlines():
            z=l.split()
            if not z or z[0] not in ('LOW','FLAG'):continue
            tick,car=int(z[1]),int(z[2])+1
            if z[0]=='FLAG' and car==obstacle and z[3]=='true':
                obs.append(tick)
            elif z[0]=='LOW' and car in caps and lo <= (tick-120)/60 <= hi and z[6]=='true':
                try: cap=float(z[10])
                except ValueError:continue
                if cap<21 and 8 <= float(z[5]) <= 21:
                    caps[car].append(tick)
        a=p.with_suffix('.csv'); b=home.parent/'race-passing-20261212'/f'queueonly-{seed}.csv'
        print(json.dumps(dict(mode=mode,seed=seed,obstruction=obstacle,exact_stock_prefix=digest_match(a,b),
            flagged_ranges=[s for s in spans(obs) if s[1]>=lo and s[0]<=hi],
            following_local_yellow_under_75={str(f):spans(ticks) for f,ticks in caps.items()})))
