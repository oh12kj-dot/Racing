import numpy as np
from sight_offline import *
from sight_select import path_cost
def cand(s0): return [i for i,rs in enumerate(rig_s) if 30<=delta(s0,rs)<=400]
for kind,h in (('long',7.0),('low',2.9)):
  for tline in (0.0,):
    B=[];S=[]
    for s0 in np.arange(0,L,20.0):
        i0=pick(s0)
        cs=set(cand(s0))|{i0}
        cost={i:path_cost(i,h,s0,tline,gap=25.0) for i in cs}
        # baseline: cut-time-only lift then residual along path
        eye=eye_of(i0,h); l0,_=req_lift(eye,toue(s0,tline,0.62)); l0=min(l0,1650.)
        resid=max(0.0,cost[i0]-l0)
        B.append((l0,resid))
        best=i0 if cost[i0]<=0 else min(cs,key=lambda i:(cost[i],i!=i0))
        S.append(cost[best])
    B=np.array(B);S=np.array(S)
    print(kind,'baseline: cut-lift>0',(B[:,0]>0).sum(),'residual hidden after cut lift',(B[:,1]>0).sum(),' cap-clamped',(np.array([path_cost(pick(s),h,s,tline,gap=25.) for s in np.arange(0,L,20.0)])>1650).sum())
    print(kind,'selected: path-lift>0',(S>0).sum(),' >150',(S>150).sum(),' >450',(S>450).sum(),' >1650',(S>1650).sum(),' of',len(S))
