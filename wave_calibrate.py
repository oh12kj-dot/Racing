"""Fixed calibration and untouched pack/branch holdouts for a causal brake-wave model."""
from pathlib import Path
import sys,math,json
import numpy as np
from wave_world_bodies import wrapd,rig,world,body_gap,reserve_warning

def load(path):
    from collections import defaultdict
    cats=defaultdict(dict); delayed=defaultdict(dict)
    for line in Path(path).open():
        w=line.split()
        if len(w)<8:continue
        if w[0]=='CLUSTER_CAR':
            k,i=map(int,w[1:3]);s,t,v,yaw=map(float,w[3:7]); f=dict(z.split('=',1) for z in w[7:] if '=' in z)
            cats[k][i]=(s,t,v,yaw,float(f['brake']),float(f['a'].split('/')[0]),float(f['safe']),f['pit']=='true' or f['retire']=='true')
        elif w[0]=='CLUSTER_PEER':
            k,i,j=map(int,w[1:4])
            p=dict((u,float(y)) for u,y in (n.split('=') for n in w[4:]))
            delayed[k,i][j]=(p['ds'],p['t'],p['sd'],p['yaw'],p['brake'],p['td'])
    return cats,delayed

def feature(i,f,lagged):
    p=f[i]
    u=max(2.,p[2]); own=lagged.get(i,p)
    others=[]
    for j,c in f.items():
        if i==j:continue
        ds=wrapd(c[0]-p[0]); long=(rig(i)[0]+rig(j)[0])
        if not 0.<=ds<=min(52.,max(18.,u*.80)):continue
        torso=abs(c[1]-p[1])
        W=rig(i)[1]+rig(j)[1]+.55*(abs(c[3])+abs(p[3]))
        if torso>W+.20:continue
        q=lagged.get(j,c)
        g=ds-long
        others.append((g,u-c[2],max(0.,q[4]),torso,j))
    others.sort()
    if others:
        g,closing,b,side,_=others[0]
        time=max(0.,g)/u
        tight=max(0.,.48-time)
        gain=max(0.,1.-time/.90)
        wave=max((c[2]*max(0.,1.-max(0.,c[0])/(u*.90)) for c in others),default=0.)
    else:
        tight=closing=gain=b=wave=0.
    return [1.,max(-1.2,min(1.2,own[4]/12.)),u/75.,tight,gain*max(0.,closing)/10.,
            gain*b/12.,wave/12.]

def train(cats,lagged,end=630., aligned=None):
    # Labels are one solver interval later, and never available as input.
    # We fit only ordinary moving, non-pit peers and report holdouts separately.
    xs=[];ys=[]
    for k,f in cats.items():
        if not 573.<=k/60-2<end or k%6 or k-12 not in cats or k+12 not in cats:continue
        for i,z in f.items():
            h=cats[k-12].get(i); target=cats[k+12].get(i)
            if not h or not target or target[-1] or z[-1] or z[2]<14. or abs(z[3])>.35:continue
            # Per-driver learned inputs are delayed view; use no other car truth.
            old=cats.get(k-24,{}).get(i,h)
            loc={i:(h[0],h[1],h[2],h[3],max(-3.,min(24.,(old[2]-h[2])/.2)))}
            for j,(ds,t,v,y,b,td) in lagged[k,i].items():loc[j]=(h[0]+ds,t,v,y,b)
            if aligned is not None:
                corrected=aligned(cats,lagged,k,i)
                if corrected is None:
                    continue
                loc=corrected[0]
            xs.append(feature(i,loc,loc))
            ys.append(max(-18.,min(6.,(target[2]-z[2])/.2)))
    X=np.array(xs); Y=np.array(ys)
    reg=np.eye(X.shape[1])*.8;reg[0,0]=0
    from scipy.optimize import lsq_linear
    Xr=np.concatenate((X,np.diag(np.sqrt(reg.diagonal()))))
    Yr=np.concatenate((Y,np.zeros(X.shape[1])))
    w=lsq_linear(Xr,Yr,bounds=([-np.inf]*7,[np.inf,0,0,0,0,0,0])).x
    print('fixed train 573-630s, examples',len(Y),'coefficients',w.round(3),'train RMSE',np.sqrt(np.mean((X@w-Y)**2)).round(3))
    return w

def initial(cats,delay,k,ego):
    p=cats[k][ego]
    old=cats.get(k-12,{}).get(ego,p)
    f={ego:(p[0],p[1],p[2],p[3],max(-3.,min(24.,(old[2]-p[2])/.2)))}
    for j,(ds,t,v,y,b,td) in delay[k,ego].items():
        if -110<=ds<=145.:
            f[j]=(p[0]+ds,t,v,y,b)
    td={j:d[-1] for j,d in delay[k,ego].items()}
    td[ego]=(p[1]-old[1])/.2
    return f,td

def predict(f,td,ego,w,drift,delay,horizon=3.):
    from collections import deque
    base=dict(f); hist=deque([dict(f)]*(delay+1),maxlen=delay+1)
    nearest={}
    for step in range(round(horizon*10)+1):
        eb=world(*f[ego][:2],f[ego][3],ego)
        for j,p in f.items():
            if j==ego:continue
            distance=abs(wrapd(p[0]-f[ego][0]))
            if distance>55.:continue
            b=world(*p[:2],p[3],j)
            longitudinal,lateral,sep=body_gap(eb,b)
            q=nearest.setdefault(j, [float('inf')]*3)
            q[0]=min(q[0],sep)
            if lateral<.10:q[1]=min(q[1],longitudinal)
            if reserve_warning(longitudinal,lateral,sep):q[2]=min(q[2],step*.1)
        # Coupling between simulated peers is calculated from histories of
        # hypothetical particles seeded from ego observations, not their truths.
        prev=hist[0]
        new={}
        for j,p in f.items():
            rate=float(np.dot(w,feature(j,prev,prev)))
            rate=max(-20.,min(5.,rate))
            speed=max(0.,p[2]+.1*rate)
            dl=max(-2.,min(2.,td.get(j,0.))) if drift else 0.
            lat=base[j][1]+dl*min(.55,(step+1)*.1)
            yaw=base[j][3] if step<=4 else max(-.35,min(.35,math.atan2(dl,max(2.,speed))))
            new[j]=(p[0]+.05*(p[2]+speed),lat,speed,yaw,-rate)
        f=new
        hist.append(new)
    return nearest

def verdict(episodes, complete, speed_induced_margin=2.):
    if not complete or not episodes or any(e is None for e in episodes):
        return 'incomplete'
    cross=[math.isfinite(e[2]) for e in episodes]
    if any(cross) and not all(cross):
        return 'incomplete: possible closure'
    finite=[e[0] for e in episodes if math.isfinite(e[0])]
    if len(finite)!=len(episodes) or max(finite)-min(finite)>speed_induced_margin:
        return 'incomplete: spread'
    return 'warning' if all(cross) else 'clear'

def truth(cats,k,ego,js,horizon=3.):
    z={j:[float('inf')]*3 for j in js}
    for i in range(round(horizon*20)+1):
        u=cats.get(k+i*3,{})
        if ego not in u:return None
        ev=u[ego]; a=world(ev[0],ev[1],ev[3],ego)
        for j,d in z.items():
            if j not in u:return None
            p=u[j]; b=world(p[0],p[1],p[3],j)
            long,lat,sep=body_gap(a,b); d[0]=min(d[0],sep)
            if lat<.1:d[1]=min(d[1],long)
            if reserve_warning(long,lat,sep):d[2]=min(d[2],i*.05)
    return z

if __name__=='__main__':
    wps,dp=load('wave-cluster-on.txt')
    w=train(wps,dp)
    target, lag=load('wave-public-roster.txt')
    # Truth appended from exact archived replay only after inference.
    for sec in (653.,654.,654.5,655.,655.5,655.8,656.):
        k=round((sec+2)*60)
        f,td=initial(target,lag,k,18)
        out=[predict(f,td,18,w,m,d) for m in (False,True) for d in (1,3)]
        y=truth(wps,k,18,[9,13])
        print(sec, 'actual',y,'hypotheses', [{j:r.get(j) for j in (9,13)} for r in out])

