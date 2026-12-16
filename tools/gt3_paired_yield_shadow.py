"""Compare an exact StartYield stamp with time-synchronised body occupancy.

The same speed law is observed under alternative inputs. Substituting
the ego guide for an unknown rival destination is a diagnostic contrast,
not an assertion of what the rival intends or permission to issue pedals.
"""
import argparse, ast, math, re
from pathlib import Path

SOME=re.compile(r"Some\((\([^)]*\))\)")

def rows(path):
    for line in Path(path).read_text(encoding='utf8').splitlines():
        if not line.startswith('yield_tube,') or not line.endswith(']'):continue
        a=line.split(',',16)
        if len(a)<17:continue
        base=[float(n) for n in a[1:16]]
        s=SOME.sub(r'\1',a[16])
        try:
            legacy,substituted,closure,peer,u=ast.literal_eval(s)
        except (SyntaxError,ValueError):continue
        yield base,legacy,substituted,closure,peer,u

def assess(row):
    base,legacy,substituted,closure,peer,samples=row
    tick, which, s,t,v,age,horizon,ego_l,ego_w,v_safe,ehl,ehw,yt,solo,react=base
    p,ds,ct,sv,cy,l,w,yaw=peer
    pl=l*abs(math.cos(yaw))+w*abs(math.sin(yaw))
    pw=w*abs(math.cos(yaw))+l*abs(math.sin(yaw))
    def minimum(column,limit):
        res=[]
        for dt,ds,base,target,other,lo,hi in samples:
            if dt>limit+1e-9:break
            y=base if column==0 else target
            px=hi-y-(ego_w-ehw); nx=y-lo-(ego_w-ehw)
            long=abs(ds)-ego_l-pl-(age+dt)**2
            lat=abs(y-other)-ego_w-pw-(age+dt)**2
            res.append((min(max(long,lat),px,nx),dt,long,lat))
        return min(res)
    widths=ehw+w
    inside=min(ct,solo)-widths-.3<=t<=max(ct,solo)+widths+.3
    crossed=(abs(ct-solo)>widths+.3 and inside)
    dot=(cy-yt)*math.copysign(1.,t-ct)
    elapsed=(abs(ct-t)-widths)/max(dot,1.e-10)
    return dict(tick=int(tick),car=int(which),peer=p,s=round(s,3),v=round(v*3.6,3),p_v=round(sv*3.6,3),
        ordinary=v_safe,cap=round(legacy[0]*3.6,3),reverse_s=round(ds,3),
        t=(round(t,3),round(ct,3),round(solo,3)),dot=round(dot,3),implied=crossed,
        first_lateral_cross=round(elapsed,3),wake_t=horizon,native=legacy,wrong_destination=substituted,
        instantaneous_closure=closure,body_prefix=minimum(0,min(horizon,.9)),
        alternative_body_prefix=minimum(1,min(horizon,.9)),body_point9=minimum(0,.9),
        alternative_body_point9=minimum(1,.9))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('trace');p.add_argument('--car',type=int,default=2)
    a=p.parse_args()
    data=[assess(r) for r in rows(a.trace) if r[0][1]==a.car]
    for r in data:print(r)

