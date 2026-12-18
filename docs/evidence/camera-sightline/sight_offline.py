# Offline reproduction of the wall-only sightline model (VenueScene::RequiredLift) for fixed rigs.
import json, math, sys
import numpy as np
R=r'C:\AI\App_Dev\Racing\assets\tracks'
fr=json.load(open(R+r'\aoyama_ring.frames.json'))
L=fr['length']
F=np.array(fr['frames'])  # s x y z latx laty latz nrmx nrmy nrmz wl wr curv
S=F[:,0]
def ue(sim): # sim (x,y,z) -> UE cm
    return 100.0*np.array([sim[0],sim[2],sim[1]])
def at(s):
    s=s%L
    i=np.searchsorted(S,s,side='right')-1
    i=min(i,len(S)-1)
    a=F[i]; b=F[i+1] if i+1<len(S) else F[0]
    end=S[i+1] if i+1<len(S) else L
    f=(s-a[0])/(end-a[0]) if end>a[0] else 0
    pos=a[1:4]+(b[1:4]-a[1:4])*f
    lat=a[4:7]+(b[4:7]-a[4:7])*f; lat/=np.linalg.norm(lat)
    nrm=a[7:10]+(b[7:10]-a[7:10])*f; nrm/=np.linalg.norm(nrm)
    return pos,lat,nrm
def toue(s,t,up=0.0):
    p,l,n=at(s); return ue(p+l*t+n*up)
walls=[]
WC=3200.0
for w in fr['venue_barriers']:
    st=w['stations']
    for i in range(1,len(st)):
        A=ue(st[i-1]['top']); B=ue(st[i]['top'])
        if w.get('keep_legacy_boards'): A=A+[0,0,95]; B=B+[0,0,95]
        walls.append((A,B,w['id']))
WA=np.array([w[0] for w in walls]); WB=np.array([w[1] for w in walls])
def cross(ax,ay,bx,by): return ax*by-ay*bx
def req_lift(eye,aim,margin=24.0):
    # vectorised WallLift over all segments with bbox prefilter
    lo=np.minimum(eye[:2],aim[:2])-WC; hi=np.maximum(eye[:2],aim[:2])+WC
    m=(np.maximum(WA[:,0],WB[:,0])>=lo[0])&(np.minimum(WA[:,0],WB[:,0])<=hi[0])&(np.maximum(WA[:,1],WB[:,1])>=lo[1])&(np.minimum(WA[:,1],WB[:,1])<=hi[1])
    A=WA[m];B=WB[m]
    if len(A)==0: return 0.0,None
    r=aim-eye
    s=B-A; d=A-eye
    den=cross(r[0],r[1],s[:,0],s[:,1])
    ok=np.abs(den)>=1e-5
    den=np.where(ok,den,1.0)
    T=cross(d[:,0],d[:,1],s[:,0],s[:,1])/den
    U=cross(d[:,0],d[:,1],r[0],r[1])/den
    ok&=(T>0)&(T<0.995)&(U>=0)&(U<=1)
    if not ok.any(): return 0.0,None
    obst=A[:,2]+(B[:,2]-A[:,2])*U+margin
    lift=(obst-(eye[2]+(aim[2]-eye[2])*T))/(1-T)
    lift=np.where(ok,lift,0.0)
    j=int(np.argmax(lift))
    return max(0.0,float(lift[j])),j
cams=json.load(open(R+r'\aoyama_ring.cameras.json'))['cameras']
rig_s=[c['s'] for c in cams]
def delta(a,b):
    d=(b-a)%L
    if d>L/2: d-=L
    return d
def pick(cs):
    best=None;bd=1e9;near=None;nd=1e9
    for i,rs in enumerate(rig_s):
        d=delta(cs,rs)
        if 30<=d<=400 and d<bd: bd=d;best=i
        if abs(d)<nd: nd=abs(d);near=i
    return best if best is not None else near
def eye_of(i,h):
    c=cams[i]; return toue(c['s'],c['t'],h)
if __name__=='__main__':
    kind=sys.argv[1] if len(sys.argv)>1 else 'long'
    h={'long':7.0,'low':2.9}[kind]
    tline=float(sys.argv[2]) if len(sys.argv)>2 else 0.0
    # per cut position: lift at cut, then tracking path till rig lost (>120 m past) or 12 s
    tot=0;blocked_cut=0;blocked_path=0;frames=0;resid_frames=0;maxres=0
    bad=[]
    for s0 in np.arange(0,L,10.0):
        i=pick(s0); eye=eye_of(i,h)
        car=toue(s0,tline,0.62)
        l0,_=req_lift(eye,car)
        tot+=1
        if l0>0: blocked_cut+=1
        eye0=eye+np.array([0,0,min(l0,1650.0)])
        v=60.0 # m/s
        resid=0;n=0;worst=0;ws=None
        s=s0
        while delta(rig_s[i],s%L)<=120.0 and (s-s0)<v*12:
            s+=10.0
            car=toue(s,tline,0.62)
            l,_=req_lift(eye0,car)
            n+=1
            if l>0: resid+=1; 
            if l>worst: worst=l; ws=s
        frames+=n;resid_frames+=resid
        if resid>0: bad.append((s0,i,round(l0),resid,n,round(worst),round(ws%L)))
    print(kind,'t=',tline,'cuts',tot,'blocked at cut',blocked_cut,'path samples',frames,'residual blocked',resid_frames)
    for b in bad[:40]: print(b)
