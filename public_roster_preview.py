"""Screen prior public braking-profile compression, with no read of future states."""
from math import sin, cos, sqrt
from ast import literal_eval
from pathlib import Path
from roster_perceived_preview import read
import sys

DT=.05
HORIZON=3.

def profiles(path):
    o={}
    native={}
    for l in Path(path).open():
        q=l.split(maxsplit=3)
        if len(q)<4:continue
        if q[0]=='CLUSTER_PUBLIC': o[tuple(map(int,q[1:3]))]=literal_eval(q[3])
        if q[0]=='CLUSTER_CAR':
            b=dict(t.split('=',1) for t in q[3].split() if '=' in t)
            native[tuple(map(int,q[1:3]))]=tuple(float(b[x]) for x in ('safe','v_req','brake','throttle'))
    return o,native

def model(ego, f, profile, delay, drift, offset_public, schedule, comfortable=7.5):
    # Route is uncertain: separately evaluate retained track-t and an observed
    # bounded drift, smoothly attached to the public trajectory where chosen.
    def ref(s,i):
        q=max(0.0,min(len(profile)-1.,s/10.))
        a=min(len(profile)-2,int(q)); t=q-a
        return (1.-t)*profile[a][i]+t*profile[a+1][i]
    phys={i: f[i].get('a',16.) for i in f}
    x={i:p['ds'] for i,p in f.items()}
    v={i:p['sd'] for i,p in f.items()}
    initial=dict(x)
    footprints={i: (p['hl'],p['hw']) for i,p in f.items()}
    worst_pair={}
    first={}
    reserves={}
    reached=set()
    pace={i:max(.94,min(1.05,p['sd']/ref(p['ds'],0))) for i,p in f.items()}
    # Each car computes its own public-profile braking and can also respond to
    # traffic. Peer response is hypothetical, not its hidden future controls.
    detected={}
    past=[]
    for j in range(1,int(HORIZON/DT)+1):
        time=(j-1)*DT
        t={}; d={}
        for i,p in f.items():
            lane_drift=max(-1.5,min(1.5,p['td']))*min(.35,time) if drift else 0.
            guide=ref(x[i],1)-ref(initial[i],1) if offset_public else 0.
            t[i]=p['t']+lane_drift+guide
            yaw=ref(x[i],2) if offset_public else p['yaw']
            L,W=footprints[i]; a,b=abs(cos(yaw)),abs(sin(yaw))
            d[i]=(L*a+W*b,L*b+W*a)
        axis={}
        for i in f:
            opts=[]
            for k in f:
                if i==k:continue
                if abs(t[k]-t[i])>d[k][1]+d[i][1]+.15:continue
                # Test ego vs each relevant peer (including rear), independent
                # from the choice of nearest car for driver reaction.
                if i==ego or k==ego:reached.add((i,k))
                bumper=x[k]-x[i]-d[k][0]-d[i][0]
                if x[k]>=x[i]:
                    if i==ego or k==ego:
                        pair=(i,k)
                        worst_pair[pair]=min(worst_pair.get(pair,1e4),bumper)
                        if bumper<0. and pair not in first:first[pair]=time
                        if bumper<=30. and v[i]>v[k]+.4:
                            floor=max(0.,v[k]-12.)
                            def rollout(speed,cap):
                                return (speed*speed-floor*floor)/(2*cap)
                            need=max(0.,v[i]*delay+rollout(v[i],phys[i])-rollout(v[k],phys[k]))
                            reserves[pair]=min(reserves.get(pair,float("inf")),bumper-need)
                    opts.append((bumper,k))
            if opts:axis[i]=min(opts)
        past.append(axis)
        a_cmd={}
        reaction_steps=int(delay/DT+.5)
        sensing=past[max(0,j-1-reaction_steps)]
        for i,p in f.items():
            # Public upper speed can be reached with the configured comfortable
            # brake approach. Max grip is not automatically the chosen pace.
            future=[sqrt((pace[i]*S[0])**2+2*comfortable*max(0.,10*r-x[i]))
                    for r,S in enumerate(profile) if x[i]<=10*r<=x[i]+220.]
            desired=min(future,default=pace[i]*ref(x[i],0))
            free=max(-phys[i],min(1.4,(desired-v[i])/.26))
            if p['brake']>=3. and time<.35:
                free=min(free,-min(phys[i],p['brake']))
            if i in sensing:
                g,k=sensing[i]
                # Bounded response to noticed closure, not omniscient braking.
                if g<max(1.,v[i]*.33) and v[i]>=v[k]-.22:
                    closing=v[i]-v[k]
                    response=(max(1.,v[i]*.32)-g)*.65+max(0.,closing)*1.65
                    free=min(free,-min(phys[i],response))
                    if i not in detected:detected[i]=time
            if i==ego and time<1.1 and schedule:
                free=min(free,-schedule*min(1.,(time+.05)/.25))
            a_cmd[i]=free
        for i in f:
            x[i]+=v[i]*DT+.5*a_cmd[i]*DT*DT
            v[i]=max(0.,v[i]+a_cmd[i]*DT)
    return dict(bumper=worst_pair,reserve=reserves,first=first,reached=reached,detected=detected,
                completeness=max(x.values())<=290.,progress=x[ego])

def assess(e,f,p,actions=(0.,1.,2.)):
    return {a:[model(e,f,p,d,m,h,a) for d in (.18,.34) for m in (False,True)
        for h in (False,True)] for a in actions}
def summary(z,ego):
    # Only full-race contact is evidence that the warning was realized.
    no_projected_touch=all(r['completeness'] and not r['first'] for r in z)
    pair=lambda positive:min((b for r in z for (i,k),b in r['bumper'].items() if
                               (i==ego if positive else k==ego)),default=float('inf'))
    def reserved(front):
        return min((b for r in z for (i,k),b in r['reserve'].items() if (i==ego if front else k==ego)),default=float("inf"))
    return (tuple(round(w,2) for w in (pair(True),pair(False))),no_projected_touch,
        sorted(set(k for r in z for k in r['first'])),
        tuple(round(w,2) for w in (reserved(True),reserved(False))))

if __name__=='__main__':
    path=sys.argv[1]; frames=read(path); priors,native=profiles(path); ego=18
    for tick in sorted(frames):
        if tick%12 or (tick,ego) not in priors:continue
        f=frames[tick][ego]
        if ego not in f:continue
        a=assess(ego,f,priors[tick,ego])
        print(round(tick/60-2,2),'stock=',native[tick,ego], 'profile=',[(i*10,round(x[0],1)) for i,x in enumerate(priors[tick,ego])][::3],
              'front/rear bumper m, no projected touch, projected pair contacts, reserve m=',{k:summary(w,ego) for k,w in a.items()})
