"""Native moving-route receipt plus a modest non-actuated response check."""
import argparse, math
from pathlib import Path
import numpy as np
from gt3_moving_return_authority_shadow import split,rustliteral,body

def full_rows(file):
 for line in Path(file).read_text(encoding='utf8').splitlines():
    if not line.startswith('release_full,') or not line.endswith(']]'):continue
    z=split(line)
    if len(z)!=21:continue
    _,tk,ego,*_=z
    vals=np.array([float(a) for a in z[3:17]])
    owner=z[17]
    flags=rustliteral(z[18])
    peer,opp,mode,cap,beta,heading,all_peers=split(z[19][1:-1])
    path=np.array(rustliteral(z[20]))
    yield int(tk),int(ego),vals,owner,flags,(int(peer),int(opp),mode.strip(),float(cap),float(beta),float(heading),rustliteral(all_peers)),path

def assess(vals,m,road,accel):
    s,t,v,request,scenario,current,target,left,err_raw,err_clip,brake,tau,react,age=vals
    sid,op,mode,cap,beta,heading,near=m
    own_age=math.ceil(react*60.)/60.
    h=tau+max(.35,react)
    steps=np.arange(math.ceil(h*60.)+1)/60.
    tt=np.minimum(steps,h)
    powered=np.maximum(0.,tt-tau)
    ds=v*(own_age+tt)+.5*accel*powered**2
    v_new=v+accel*powered
    ar=road[:,0]-s
    # The five extra metres are a geometry probe, not a new ownership lease.
    end_uncertainty = (own_age+h)**2 # same 2 m/s^2 allowance as traffic gate
    if ds[-1]+end_uncertainty>min(ar[-1],left) or np.any(np.diff(ar)<=0.):
        return None
    x=np.array([np.interp(ds,ar,road[:,i]) for i in range(1,15)])
    raw,clip,hl,hw,wl,wr,lo,hi,k,profile,drive,grip,lw,rw=x
    raw=raw+err_raw
    clip=clip+err_clip
    paint_raw=np.min(np.minimum(raw+rw-hw,lw-raw-hw))
    paint_clipped=np.min(np.minimum(clip+rw-hw,lw-clip-hw))
    circ=np.min(grip-v_new*v_new*abs(k))
    headroom=np.min(profile-v_new)
    current=np.min(drive-accel)
    peers=[]
    for cid,gap,y,spd,vy,psi,L,W,_sep in near:
        gl,gw=body(L,W,psi)
        at=age+tt
        peer_s=gap+spd*at; peer_t=y+vy*at
        uncertain=np.maximum(at,own_age+tt)**2
        sep_s=abs(peer_s-ds)-gl-hl-uncertain
        sep_t=abs(peer_t-clip)-gw-hw-uncertain
        protected=np.maximum(sep_s-10.,sep_t-1.)
        physical=np.maximum(sep_s,sep_t)
        i=int(np.argmin(protected)); j=int(np.argmin(physical))
        peers.append((cid,float(protected[i]),float(physical[j]),float(tt[i]),float(tt[j])))
    peers.sort(key=lambda q:q[1])
    return (float(paint_raw),float(paint_clipped),float(circ),float(headroom),float(current),
        float(v_new[-1]),float(h), peers)

def static(vals,road):
    err=vals[8]
    raw,clip,hl,hw,wlo,whi,lo,hi,k,profile,drive,grip,lw,rw=road[:,1:].T
    p=raw+err
    requested=p+(vals[3]-vals[6])
    painted=np.minimum(p-hw+rw,lw-p-hw)
    req=np.minimum(requested-hw+rw,lw-requested-hw)
    robust=np.minimum(raw-hw+rw,lw-raw-hw)-abs(err)-.30
    ix=int(np.argmin(robust)); idx=int(np.argmin(painted))
    return tuple(map(float,(np.min(painted),robust[ix],road[idx,0],road[ix,0],np.min(req))))

if __name__=='__main__':
 p=argparse.ArgumentParser()
 p.add_argument('log',type=Path);p.add_argument('--car',type=int);p.add_argument('--begin',type=float,default=0.)
 p.add_argument('--end',type=float,default=120.);p.add_argument('--accel',type=float,default=1.0)
 a=p.parse_args()
 for tick,ego,vals,owner,flags,m,road in full_rows(a.log):
    tm=(tick-120)/60.
    if (a.car is not None and a.car!=ego) or not a.begin<=tm<=a.end:continue
    print(tick,ego,tm,owner,vals[:10].round(3).tolist(),flags,m[:4],
          'full',static(vals,road),'baseline',assess(vals,m,road,0.),'accelerate',assess(vals,m,road,a.accel))
