# Offline need [cm] of rig 14 (LongLens, 7 m) for lateral positions across and beyond the road at the hairpin entry
# (seed 1812594826 shot 421.633 s): the need grows by hundreds of cm per metre once the car runs wide.
import os, sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from sight_offline import *
def width(s):
    s=s%L; i=min(np.searchsorted(S,s,side='right')-1,len(S)-1); a=F[i]; return a[10],a[11]
eye=eye_of(14,7.0)
for s in (3320,3330,3340,3345,3350,3352,3355,3360):
    wl,wr=width(s)
    row=[]
    for t in (-wr,0,3,5,6,6.3,6.6,wl,wl+1,wl+2):
        row.append((round(t,1),round(req_lift(eye,toue(s,t,0.62))[0])))
    print(s,'wl',round(wl,2),'wr',round(wr,2),row)
