"""Audit return-side pace reference independently of the original opponent."""
import argparse,ast,math,re
from pathlib import Path
import numpy as np

def rustliteral(raw):
    return ast.literal_eval(re.sub(r'\b(true|false)\b',lambda q:q[1].title(),raw))

def split(raw):
    pieces=[];d=0;start=0
    for ix,c in enumerate(raw):
        if c in '([{':d+=1
        elif c in ')]}':d-=1
        elif c==',' and d==0:pieces.append(raw[start:ix]);start=ix+1
    pieces.append(raw[start:])
    return pieces
def route(raw):
    if raw=='None':return None
    raw=raw.removeprefix('Some((').removesuffix('))')
    o,tar,cur,completed,align,continuation,age,own,geom=split(raw)
    return o,float(tar),float(cur),rustliteral(completed),rustliteral(align),rustliteral(continuation),float(age),float(own),np.array(rustliteral(geom))

def body(l,w,ang):
    return l*abs(math.cos(ang))+w*abs(math.sin(ang)),w*abs(math.cos(ang))+l*abs(math.sin(ang))

def report(log):
    for line in Path(log).read_text(encoding='utf8').splitlines():
        if not line.startswith('move_rel,'):continue
        out=split(line)
        if len(out)!=17:continue
        _tag,itick,ci,op,pi,s,t,v,pv,cap,mode,lead,flags,rd,peers,front,proof=out
        tick,car,opp,peer_id=map(int,(itick,ci,op,pi))
        s,t,v,pv,cap=map(float,(s,t,v,pv,cap))
        rs=route(rd)
        if rs is None:continue
        owner,target,current,complete,align,continuation,age,own_age,g=rs
        r=rustliteral(peers); f=rustliteral(front); bits=rustliteral(flags)
        chosen=next(p for p in r if p[0]==peer_id)
        sep=chosen[-1]
        near=next((z for z in f if z[1]>0),None)
        def risk(z,raw=False):
            _,ds,y,vs,vt,psi,l,w=z[:8]
            pl,pw=body(l,w,psi)
            T=g[:,0]; x=g[:,1]-s
            # Both original observation epochs are advanced to the same time.
            pred=vs
            xx=ds+pred*(age+T)-x
            yy=y+vt*(age+T)-g[:,3 if raw else 2]
            u=(np.maximum(age,own_age)+T)**2
            lon=abs(xx)-pl-g[:,4]-u
            lat=abs(yy)-pw-g[:,5]-u
            m=np.maximum(lon,lat)
            j=int(np.argmin(m))
            return float(m[j]),float(T[j]),float(lon[j]),float(lat[j])
        def painted(raw):
            y=g[:,3 if raw else 2]
            return float(np.min(np.minimum(y-g[:,6]-g[:,5],g[:,7]-y-g[:,5])))
        yield dict(tick=tick,car=car,peer=peer_id,opp=opp,s=s,t=t,v=v*3.6,
            cap=cap*3.6,mode=mode,lead=lead,chosen=chosen,peer_risk=risk(chosen),peer_raw=risk(chosen,True),
            allside=[(z[0],*risk(z)[:2]) for z in r],front=[(z[0],round(z[1],3),*risk(z)[:2]) for z in f],
            paint=(painted(False),painted(True)),path=(owner,target,current,complete,align,continuation),
            gates=bits,proof=proof)

if __name__=='__main__':
 p=argparse.ArgumentParser()
 p.add_argument('trace',type=Path);p.add_argument('--car',type=int);p.add_argument('--after',type=int,default=0);p.add_argument('--through',type=int,default=12000)
 a=p.parse_args()
 for z in report(a.trace):
    if a.car is not None and a.car!=z['car']:continue
    if a.after<=z['tick']<=a.through:print(z)
