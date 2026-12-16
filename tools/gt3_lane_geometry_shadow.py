"""Read-only C² same-side smoothing audit of observed absolute native lanes.

No new merge target. Native lane authoring is decomposed first; smoothing is a
shadow reference only. All route evidence retains real car state timestamps.
"""
from __future__ import annotations
import argparse, ast, math
from pathlib import Path
import numpy as np
from scipy.interpolate import CubicSpline, BPoly
from gt3_stale_lane_postmortem import samples as return7

def geometry_points(path,tick):
    prefix=f'authored7,{tick},'
    raw=next(l[len(prefix):] for l in Path(path).read_text(encoding='utf-8').splitlines() if l.startswith(prefix) and l.endswith(']'))
    aa=ast.literal_eval(raw)
    return np.array([r[0] for r in aa]),np.array([r[1] for r in aa])

def decompose(path,tick):
    f,a=geometry_points(path,tick)
    st,y,x,z,lx,lz,basek,calc,exact,wl,wr=f.T
    line,lo,hi,mid,d,raw,rl,rh,clamped,tab=a.T
    flags=[(ss,round(t,6),round(ll,6),round(hh,6),round(m,6),round(yy,6),
            round(kr,6),round(kw,6),'low' if t<ll else 'high' if t>hh else 'free')
           for ss,yy,t,ll,hh,m,kr,kw in zip(st,y,line,lo,hi,mid,calc,exact) if 944<=ss<=966]
    print('raw decomposition',tick,'grid d',d[0],'per-lane clamp delta',np.max(abs(raw-clamped)),
          'table vs plan',np.max(abs(tab-y)))
    for x0 in flags: print(x0)
    return f,a

def flatten_between(st, old, start, end):
    """Keep exact end jets; no extrapolated q-target or owner replacement."""
    orig=CubicSpline(st,old)
    jets=[[float(orig(x,j)) for j in range(3)] for x in (start,end)]
    blend=BPoly.from_derivatives([start,end],jets,extrapolate=False)
    def sample(x, order=0):
        x=np.asarray(x)
        return np.where((x>=start)&(x<=end),blend(x,order),orig(x,order))
    return sample,orig,blend

def evaluate(f,base_route,candidate,v=61.36248,hl=2.2575118,hw=1.0260878,start=925.,end=980.):
    st,y,x,z,lx,lz,basek,calc,exact,wl,wr=f.T
    xx=np.linspace(start-3.,end+3.,int((end-start+6.)*20)+1)
    def proj(fn):
        u=fn(xx)
        X=CubicSpline(st,x)(xx)+u*CubicSpline(st,lx)(xx)
        Z=CubicSpline(st,z)(xx)+u*CubicSpline(st,lz)(xx)
        Xs=CubicSpline(xx,X); Zs=CubicSpline(xx,Z)
        w=np.hypot(Xs(xx,1),Zs(xx,1))
        k=(Xs(xx,1)*Zs(xx,2)-Zs(xx,1)*Xs(xx,2))/np.maximum(w,.001)**3
        yaw=np.arctan2(fn(xx,1),1-np.interp(xx,st,basek)*u)
        width=hl*abs(np.sin(yaw))+hw*abs(np.cos(yaw))
        margin=np.minimum(u+np.interp(xx,st,wr)-width,np.interp(xx,st,wl)-u-width)
        tangent_x=CubicSpline(st,x)(xx,1)
        tangent_z=CubicSpline(st,z)(xx,1)
        advance=tangent_x*Xs(xx,1)+tangent_z*Zs(xx,1)
        return (float(np.max(np.abs(k))),float(np.min(margin)),float(np.min(advance)),
                float(np.min(u)),float(np.max(u)),k)
    a=proj(base_route);b=proj(candidate)
    return dict(old=a[:-1],smooth=b[:-1],max_abs_change=float(np.max(abs(candidate(xx)-base_route(xx)))),
                largest_rightward=float(np.min(candidate(xx)-base_route(xx))),
                estimated_lat_accel=(v*v*a[0],v*v*b[0]))

def side_fit(f, base, smooth, row, own_half=(2.2575118,1.0260878), hmax=None, ordinary=True, test_peers=None, brake=0.):
    tick,vls,gate,span,rf,car_roster=row
    s,t,v,age,react,_,_,_=vls
    hl,hw=own_half
    st,_y,x,z,lx,lz,roadk,_calc,_exact,wl,wr=f.T
    hmax=age+react if hmax is None else hmax
    use=car_roster if test_peers is None else test_peers
    cmds=np.linspace(0,hmax,int(math.ceil(hmax*60))+1)
    min_margin=[float('inf')]*2
    min_paint=[float('inf')]*2
    failure=[None,None]
    steer_delta=0.
    ymin=[float('inf')]*2
    for dt in cmds:
        a=age+dt
        now=s+v*a-0.5*brake*max(0.,dt-age-react)**2
        if now<st[0] or now>st[-1]:
            raise ValueError('outside sampled exact world geometry')
        k0=float(np.interp(now,st,roadk))
        change=abs(float(smooth(now)-base(now)))
        steer_delta=max(steer_delta,change)
        for i,route in enumerate((base,smooth)):
            y=float(route(now)+t-base(s))
            yaw=math.atan2(float(route(now,1)),1-k0*y)
            le=hl*abs(math.cos(yaw))+hw*abs(math.sin(yaw))
            we=hw*abs(math.cos(yaw))+hl*abs(math.sin(yaw))
            paint=min(y+np.interp(now,st,wr)-we,np.interp(now,st,wl)-y-we)
            min_paint[i]=min(min_paint[i],paint)
            ymin[i]=min(ymin[i],y)
            if paint<0 and failure[i] is None:
                failure[i]=('paint',round(float(dt),3),round(float(paint),3))
            for car,ds,ty,sv,tv,L,W,psi in use:
                lh=L*abs(math.cos(psi))+W*abs(math.sin(psi))
                wh=W*abs(math.cos(psi))+L*abs(math.sin(psi))
                u=a*a
                g=abs(ds+(sv-v)*a)-le-lh-u-(10. if ordinary else 0.)
                b=abs(ty+tv*a-y)-we-wh-u-(1. if ordinary else 0.)
                m=max(g,b)
                min_margin[i]=min(min_margin[i],m)
                if m<0 and failure[i] is None:
                    failure[i]=('peer',car,round(float(dt),3),round(g,3),round(b,3))
    return dict(tick=tick,s=s,v=v*3.6,h=hmax,
                margin=[round(x,4) for x in min_margin],paint=[round(x,4) for x in min_paint],
                veto=failure,shape_delta=round(steer_delta,4))

def non_actuated_brake_need(f,shape,row):
    tick,vals,_gate,_span,fr,_=row
    s,t,v,age,react,hl,hw,stop=vals
    st,y,X,Z,lx,lz,basek,calc,exact,wl,wr=f.T
    xx=np.linspace(max(st[0]+1.,s),min(st[-1]-1.,s+fr[-1,0]),801)
    ys=shape(xx)
    px=CubicSpline(xx,CubicSpline(st,X)(xx)+ys*CubicSpline(st,lx)(xx))
    pz=CubicSpline(xx,CubicSpline(st,Z)(xx)+ys*CubicSpline(st,lz)(xx))
    w=np.hypot(px(xx,1),pz(xx,1))
    k=np.abs(px(xx,1)*pz(xx,2)-pz(xx,1)*px(xx,2))/np.maximum(w,.001)**3
    available=np.interp(xx-s,fr[:,0],fr[:,-1])
    ceiling=np.minimum(np.interp(xx-s,fr[:,0],fr[:,-2])**2,
        .95*available/np.maximum(k,.0001))
    dx=xx-s-v*(2*age+react)
    needed=np.maximum(0.,v*v-ceiling)
    prior=np.where(dx<=0)[0]
    if any(needed[prior]>.01):return ('pre-response',float(xx[prior[needed[prior].argmax()]]))
    req=needed/np.maximum(.1,2*dx)
    i=int(req.argmax())
    return float(req[i]),float(xx[i]),float(k[i]),float(math.sqrt(ceiling[i])*3.6)

def mirror_lane(f, authored):
    st,y,*_=f.T
    line,clo,chi,centre,d,raw,lo,hi,deck,tab=authored.T
    # Counterpart derived from the same measured corridor and lane width,
    # not mislabelled as an actual other car's executed state.
    mirror=np.clip(centre-d,lo,hi)
    return mirror

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('trace');p.add_argument('--tick',type=int,default=1560)
 a=p.parse_args();f,d=decompose(a.trace,a.tick)
 # As a feasibility witness only, hold the measured absolute lane versus
 # its fixed end jets around the measured curvature knot. Does not use a
 # race seed, rank, or proposed terminal lane change.
 x=f[:,0];y=f[:,1]
 shadow,base,spline=flatten_between(x,y,925.,980.)
 print('fixed end jets',evaluate(f,base,shadow))
 m=mirror_lane(f,d)
 sm,orig,_=flatten_between(x,m,925.,980.)
 print('mirror counterpart geometry',evaluate(f,orig,sm))
 for row in return7(a.trace):
    if row[0] not in (1560,1656,1662,1680):continue
    if row[0]==1560:
        demand=non_actuated_brake_need(f,shadow,row)
        print('same-pose brake demand', demand)
        if demand[0]!='pre-response':
            print('one jointly predicted speed path',side_fit(f,base,shadow,row,hmax=2.3,brake=demand[0]))
    if row[1][0]<x[0]:continue
    print('side actual',side_fit(f,base,shadow,row))
    print('side actual physical only',side_fit(f,base,shadow,row,ordinary=False))
    print('side extended',side_fit(f,base,shadow,row,hmax=1.5))

