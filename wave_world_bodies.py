# Ground-truth positions are held out as labels. Prediction starts from ego's
# observed roster only; runtime may not read a different driver's true pose.
from pathlib import Path
import json,math
import numpy as np
from bisect import bisect_right
ROOT=Path(__file__).parent
a=json.loads((ROOT/'assets/tracks/aoyama_ring.frames.json').read_text())
LENGTH=a['length']
FRAMES=a['frames']
STATIONS=[q[0] for q in FRAMES]
DIMS=[json.loads((ROOT/f'assets/vehicles/gt3_{x}.spec.json').read_text())['dimensions'] for x in ('crest','flare','ridge','mesa','ion')]
MODELS=[0,1,2,3,4,2]
def rig(i):
    z=DIMS[MODELS[(i-1)%6]]
    return z['length']*.5,z['width']*.5
def wrapd(x):
    return (x+LENGTH*.5)%LENGTH-LENGTH*.5
def world(s,t,psi,i=None,extents=None):
    s %= LENGTH
    j=max(0,bisect_right(STATIONS,s)-1)
    a,b=FRAMES[j],FRAMES[(j+1)%len(FRAMES)]
    gap=(b[0]-a[0])%LENGTH
    p=(s-a[0])/gap if gap>1e-12 else 0.
    pos=np.array((a[1]+(b[1]-a[1])*p,a[3]+(b[3]-a[3])*p))
    lat=np.array((a[4]+(b[4]-a[4])*p,a[6]+(b[6]-a[6])*p))
    lat=lat/max(1e-8,np.linalg.norm(lat))
    forward=np.array((-lat[1],lat[0]))
    c,d=math.cos(psi),math.sin(psi)
    return (pos+lat*t,forward*c+lat*d,lat*c-forward*d,*(extents if extents is not None else rig(i)))
def body_gap(a,b):
    # Short positive body separation across at least one SAT axis versus
    # negative overlap. Return ego-axis signed bumper and transverse clearance
    # separately to detect safe overtakes without smuggling in same-station.
    center=b[0]-a[0]
    def gap(axis):
        radius=sum(z[3]*abs(axis@z[1])+z[4]*abs(axis@z[2]) for z in (a,b))
        return abs(center@axis)-radius
    return gap(a[1]),gap(a[2]),max(gap(u) for u in (a[1],a[2],b[1],b[2]))
def reserve_warning(bumper, across, sat):
    return sat<=0. or (across<-.1 and bumper<1.)

if __name__=='__main__':
    a=world(3110.,-5.7,0.,18); b=world(3126.,-5.7,0.,9)
    dx,dt,sep=body_gap(a,b)
    assert 10.<dx<12., (dx,dt,sep)
    assert dt<0 and sep>0
    assert body_gap(a,world(3111.,-1.7,0.,9))[2]>0
