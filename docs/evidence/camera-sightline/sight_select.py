import sys, numpy as np
from sight_offline import *
def path_cost(i,h,s0,tline,lift_cap=1650.0,gap=0.0):
    eye=eye_of(i,h)
    worst=0.0
    s=s0; v=60.0
    while (s-s0)<=v*8 and delta(rig_s[i],s%L)<=120.0:
        for off in ([0.0,gap] if gap else [0.0]):
            l,_=req_lift(eye,toue(s+off,tline,0.62))
            worst=max(worst,l)
        s+=15.0
    return worst
def cands(s0,wide):
    out=[]
    for i,rs in enumerate(rig_s):
        d=delta(s0,rs)
        if 30<=d<=400: out.append(i)
        elif wide and -120<=d<30: out.append(i)
    return out
def run(kind,tline,gap):
    h={'long':7.0,'low':2.9}[kind]
    n=0;base_bad=0;sel_bad=0;sel_bad_wide=0;changed=0;base_lift=[];sel_lift=[]
    for s0 in np.arange(0,L,20.0):
        i0=pick(s0)
        c0=path_cost(i0,h,s0,tline,gap=gap)
        cs=cands(s0,False); cw=cands(s0,True)
        if i0 not in cs: cs=cs+[i0]
        cost={i:path_cost(i,h,s0,tline,gap=gap) for i in set(cs+cw)}
        # selection: keep original if clear; else min cost over candidates
        def choose(cset):
            if cost[i0]<=0: return i0
            return min(cset,key=lambda i:(cost[i], i!=i0))
        a=choose(cs); b=choose(list(set(cw)|{i0}))
        n+=1
        base_bad+=c0>0; sel_bad+=cost[a]>0; sel_bad_wide+=cost[b]>0
        changed+=a!=i0
        base_lift.append(c0); sel_lift.append(cost[b])
    print(f'{kind} t={tline} gap={gap}: cuts={n} blocked(base)={base_bad} blocked(sel ahead-only)={sel_bad} blocked(sel +close-behind)={sel_bad_wide} changed={changed} meanlift base={np.mean(base_lift):.0f} sel={np.mean(sel_lift):.0f}')
if __name__=='__main__':
    for kind in ('long','low'):
        for t in (0.0,):
            for gap in (0.0,25.0):
                run(kind,t,gap)
