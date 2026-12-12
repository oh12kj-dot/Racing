"""Frozen old and live delayed views; no physics or active policy writes."""
from pathlib import Path
from collections import defaultdict
import sys

def trace(p):
 for line in Path(p).open():
    row=line.split()
    if not row or row[0]!='TOW_PERMISSION':continue
    tick,e,l=map(int,row[1:4])
    data=dict(z.split('=',1) for z in row[4:])
    for name in ('old','proposed','gap','deficit','rear','cap'):data[name]=float(data[name])
    yield tick,e,l,data

def replay(data, strict=False):
    states={}
    for tick,e,l,d in data:
        t=tick/60-2
        branch=d['brake']=='true'
        raw_gap=d['deficit']
        prev,peer,val,ramp,age=states.get(e,(tick,l,0.,False,0.))
        dt=min(.10,max(.0,(tick-prev)/60.))
        if peer!=l or tick-prev>42:
            val=0.; ramp=False; age=0.
        # Re-entry requires actually regained margin across a continuous
        # observation window, not disappearance of the public slowdown.
        if branch and raw_gap>1. and (not strict or d['kind']=='2'):
            ramp=True; age=0.
        elif ramp and raw_gap<=-.8 and d['rear']>=2.:
            age+=dt
            if age>=.55:ramp=False
        else: age=0.
        if ramp: target=min(1.,max(val,raw_gap/10.))
        else:target=0.0
        rate=.85*min(1.,max(0.,d['rear']/14.))
        val+=max(-.55*dt,min(rate*dt,target-val))
        states[e]=(tick,l,val,ramp,age)
        yield t,e,l,d,(val if not strict or d['kind']=='2' else 0.0),ramp

if __name__=='__main__':
 for p in sys.argv[1:]:
    print(p)
    st=list(replay(trace(p)))
    narrower=list(replay(trace(p),strict=True))
    for t,e,l,d,val,ramp in st:
      if e==18 and l==9 and round(t*10)%5==0:
          print(t,d['old'],d['proposed'],round(val,3),ramp,d['rear'],d['deficit'])
    print('V1 actor-samples above .1 length',sum(x[3]['proposed']-x[3]['old']>.1 for x in st),'of',len(st))
    print('V2 duration while retained at >.15',sum(x[4]>.15 for x in st),'strict kind2',sum(x[4]>.15 for x in narrower),'of',len(st))
    print('strict #18 #9',[(x[0],round(x[4],2)) for x in narrower if x[1:3]==(18,9) and x[0] in (634.5,635.,640.,644.,645.,649.)])

