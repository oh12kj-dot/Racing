from pathlib import Path
from wave_calibrate import *
from wave_calibration_clock import corrected,packets
import sys
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import read,events

def held_lead_screen(f,ego,peer,adec):
    if not f or ego not in f or peer not in f:return 'incomplete'
    o,l=f[ego],f[peer]
    if wrapd(l[0]-o[0])<=0:return 'not-ahead'
    a=world(o[0],o[1],o[3],ego); b=world(l[0],l[1],l[3],peer)
    gap,side,sep=body_gap(a,b)
    # A measured deceleration on a causally aligned, overlapping projected
    # riding lane is required. Pure side-by-side proximity is not enough.
    if side>=0 or l[4]<4.:return 'unsupported'
    # Competing bounded scenarios; this is a feasibility check, not a cap.
    stages=(max(2.,l[4]*.7),l[4],min(18.,l[4]*1.2))
    v,u=o[2],l[2]
    def area(speed,dec,span):
        at=min(speed/dec,span)
        return speed*at-.5*dec*at**2
    values=[min(gap+area(u,b,k*.05)-max(0.,v*reaction+area(v,adec,max(0.,k*.05-reaction)))
                for k in range(61) if k*.05>=reaction)
            for b in stages for reaction in (.1,.2,.3)]
    return ('reserve-needed' if max(values)<1. else 'uncertain' if min(values)<1. else 'clear')
if __name__=='__main__':
    path=Path('../wave-independent-observer-20261212/clean-packet-full.txt')
    obs,view=load(path); meta=packets(path)
    from collections import Counter
    totals=Counter(); scenes=0
    for t,ego,peer in events(read(path.with_suffix('.csv')),8):
        k0=round((t+2)*60/3)*3
        y=truth(obs,k0,ego,[peer])
        if y is None or y[peer][0]<1. or math.isfinite(y[peer][2]):continue
        scenes+=1
        for k in range(k0-60,k0+3,3):
            f=corrected(obs,view,meta,k,ego)
            if f is not None:
                result=held_lead_screen(f[0],ego,peer,obs[k][ego][5])
                totals[result]+=1
                if result in ('reserve-needed','uncertain'):
                    print('successful pass lead-in risk',round(k/60-2,2),ego,peer,result)
    print(scenes,'verified passes, prior 1s scene bins',totals)
