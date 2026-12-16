"""Read-only C² same-side smoothing audit of observed absolute native lanes.

No new merge target. Native lane authoring is decomposed first; smoothing is a
shadow reference only. All route evidence retains real car state timestamps.
"""
from __future__ import annotations
import argparse, ast, math
from pathlib import Path
import numpy as np
from scipy.interpolate import CubicSpline, BPoly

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

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('trace');p.add_argument('--tick',type=int,default=1560)
 a=p.parse_args();f,d=decompose(a.trace,a.tick)
 # As a feasibility witness only, hold the measured absolute lane versus
 # its fixed end jets around the measured curvature knot. Does not use a
 # race seed, rank, or proposed terminal lane change.
 x=f[:,0];y=f[:,1]
 shadow,base,spline=flatten_between(x,y,925.,980.)
 print('fixed end jets',evaluate(f,base,shadow))

