"""Actual contact-wrench analysis of the matched local recovery fixture."""
from pathlib import Path
from collections import defaultdict
import json

def count(path):
    pairs=defaultdict(list)
    for line in path.read_text().splitlines():
        z=line.split()
        if not z or z[0]!='CONTACT':continue
        tick,i,j=map(int,z[1:4]); f=float(z[-1]); t=tick/240-2
        key=(i,j); a=pairs[key]
        if not a or t-a[-1]['last']>2.:
            a.append(dict(start=t,last=t,peak=0.,impulse=0.,s=float(z[4]),pair=key))
        g=a[-1];g['last']=t;g['peak']=max(g['peak'],f);g['impulse']+=f/240.
    return sorted((r for a in pairs.values() for r in a),key=lambda x:x['start'])
def brief(e):
    return dict(episodes=len(e), peak20k=sum(x['peak']>=20000 for x in e),
                impulse1000=sum(x['impulse']>=1000 for x in e),
                total_impulse=round(sum(x['impulse'] for x in e),2))
for mode in ('stock','damped'):
    p=Path(f'forces-{mode}-37.err')
    if not p.with_suffix('.log').exists():continue
    rows=count(p)
    report={'variant':mode,'whole_window':brief(rows),'post_divergence':brief([r for r in rows if r['last']>=200.15]),
            'late_events':[r for r in rows if r['last']>=200.15]}
    print(json.dumps(report),flush=True)
