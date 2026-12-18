# Offline estimate (walls only, no terrain) of the lift a cut needs under the old policy (lines near the car + road edges
# for rejection only) and under the road-width envelope that replaced it. See docs/camera-sightline.md.
import os, sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from sight_offline import *
def width(s):
    s=s%L; i=min(np.searchsorted(S,s,side='right')-1,len(S)-1); a=F[i]; return a[10],a[11]  # wl, wr
# path from s0: stations every 10 m up to reach
def reach_of(i,s0,v=60.0): return min(max(35.0,v)*10.0, delta(s0,rig_s[i])+120.0)
def cost(i,h,s0,t0,mode,lat_step=2.0):
    eye=eye_of(i,h); r=reach_of(i,s0)
    worst=0.0;road=0.0;env=0.0;k=0
    s=s0
    while s<=s0+max(0.0,r)+1e-9:
        wl,wr=width(s)
        if mode in('cur','curenv'):
            for off in (0.0,3.0,-3.0):
                t=min(max(t0+off,-wr),wl); worst=max(worst,req_lift(eye,toue(s,t,0.62))[0])
            if k%2==0:
                for t in (-wr,wl): road=max(road,req_lift(eye,toue(s,t,0.62))[0])
        if mode in('env',):
            n=max(2,int(np.ceil((wl+wr)/lat_step))+1)
            for t in np.linspace(-wr,wl,n): env=max(env,req_lift(eye,toue(s,t,0.62))[0])
        k+=1; s+=10.0
    return worst,road,env
def run(kind,t0,cap=1400.0):
    h={'long':7.0,'low':2.9}[kind]
    out=[]
    for s0 in np.arange(0,L,40.0):
        i0=pick(s0)
        cur=[];
        # candidate rigs in window
        cand=[i for i in range(len(rig_s)) if 30<=delta(s0,rig_s[i])<=400]
        if i0 not in cand: cand.append(i0)
        res={}
        for i in cand:
            w,r,_=cost(i,h,s0,t0,'cur'); _,_,e=cost(i,h,s0,t0,'env')
            res[i]=(w,r,e)
        # P0: lift=worst; reject if worst or road>cap. choose pick, else rig with lift 30 less
        def choose(key):
            c=lambda i:key(res[i])
            if c(i0)<=0: return i0
            best=i0
            for i in cand:
                if c(i)<c(best)-30: best=i
            return best
        a=choose(lambda x:max(x[0],x[1]) if True else x[0]); 
        # P0 as implemented: ranking by max(worst,road) (the SightLift returns max) but applied lift=worst
        p0=res[a]; p0_rej=max(p0[0],p0[1])>cap; p0_lift=p0[0]; p0_late=max(p0[0],p0[1],p0[2])-p0[0]
        b=choose(lambda x:max(x[0],x[2]))
        p1=res[b]; p1_lift=max(p1[0],p1[2]); p1_rej=p1_lift>cap
        out.append((s0,a,p0_lift,max(p0[0],p0[1]),p0[2],p0_rej,b,p1_lift,p1_rej))
    o=np.array([(x[2],x[3],x[4],x[5],x[7],x[8]) for x in out],dtype=float)
    n=len(out)
    print(f'{kind} t0={t0}: cuts={n}  P0: rejected={int(o[:,3].sum())} meanlift={o[~(o[:,3]>0),0].mean():.0f}  env_over_lift_gt100(cut lift lower than true envelope by >100cm)={int(((o[:,2]-o[:,0])>100).sum())}  | P1(env): rejected={int(o[:,5].sum())} meanlift={o[~(o[:,5]>0),4].mean():.0f}')
    return out
if __name__=='__main__':
    for kind in ('long','low'):
        run(kind,-3.0)
