"""Pure stock Paired GT3 funnel witnesses. Nothing actuates an alternative."""
import argparse, ast, csv, math
from pathlib import Path
import numpy as np

def cases(path):
    for line in Path(path).read_text(encoding='utf8').splitlines():
        if not line.startswith('native_funnel,'):continue
        a=line.split(',',16)
        if len(a)!=17:continue
        tick,car=int(a[1]),int(a[2])
        vals=list(map(float,a[3:14]))
        sample=int(a[14].removeprefix('Some(').removesuffix(')'))
        clear=a[15]=='true'
        fr,peers=a[16].split(']],[')
        yield tick,car,vals,sample,clear,np.array(ast.literal_eval(fr+']]')),ast.literal_eval('['+peers)

def shapes(vals,f):
    s,t,v,psi,g,L,R,react,hl,hw,_=vals
    x,ref,k,wl,wr,lo,hi,z,h,zk,hk,p,grip=f.T
    # Both native curves share the same initial state and tracking error.
    err=t-z[0]
    assert abs(z[0]-h[0])<1e-8
    return {'stock zero':(z+err,zk),'keep observed shoulder, then return':(h+err,hk)}

def screen(row,name,h,ordinary=True, *, residual=None):
    tick,car,vals,sample,clear,f,peers=row
    s,t,v,psi,g,L,R,react,hl,hw,_=vals
    x,ref,k,wl,wr,lo,hi,z,side,zk,hk,p,grip=f.T
    path,curve=shapes(vals,f)[name]
    yprime=np.gradient(path,x,edge_order=2)
    angle=np.arctan2(yprime,1-k*path)
    le=hl*abs(np.cos(angle))+hw*abs(np.sin(angle))
    we=hl*abs(np.sin(angle))+hw*abs(np.cos(angle))
    we=np.maximum(we,hl*abs(math.sin(psi))+hw*abs(math.cos(psi)))
    t_age=(tick-sample)/60
    mins=[math.inf,math.inf,math.inf]
    events=[]
    def note(label,dt,rem,car=None):
        events.append((label,round(dt,3),float(rem),car))
    for n in range(math.ceil(h*60)+1):
        dt=min(n/60.,h)
        move=v*(dt+t_age)
        if move>x[-1]:return ('ran out of geometry',round(dt,3))
        y,wl0,wr0,kc,a,hw1,hl1,native_v=[float(np.interp(move,x,d)) for d in (path,wl,wr,curve,grip,we,le,p)]
        edge=min(y+wr0-hw1,wl0-y-hw1)
        gm=a-v*v*abs(kc)
        if edge<0 and not any(c[0]=='paint' for c in events):note('paint',dt,edge)
        if gm<0 and not any(c[0]=='grip' for c in events):note('grip',dt,gm)
        mins[0]=min(mins[0],edge);mins[1]=min(mins[1],gm)
        a0=dt+t_age
        for oid,ds,ct,cv,vy,ch,cw,yaw in peers:
            hl2=ch*abs(math.cos(yaw))+cw*abs(math.sin(yaw))
            hw2=ch*abs(math.sin(yaw))+cw*abs(math.cos(yaw))
            # Geometric and physical safety-screen families reported
            # distinctly, not a substitute for native retaining gate.
            us=2*a0*a0 if ordinary else a0*a0
            ut=2*a0*a0 if ordinary else a0*a0
            if residual is not None:
                us=max(us,residual[0](dt));ut=max(ut,residual[1](dt))
            long=abs(ds+cv*a0-move)-hl1-hl2-us-(10. if ordinary else 0.)
            lat=abs(ct+vy*a0-y)-hw1-hw2-ut-(1. if ordinary else 0.)
            reach=max(long,lat)
            mins[2]=min(mins[2],reach)
            if reach<0 and not any(c[0]=='peer' for c in events):
                note('peer',dt,reach,oid)
    return events,tuple(round(n,3) for n in mins)

def compare(path):
    rows=list(cases(path))
    unique={}
    for row in rows:unique.setdefault((row[1],row[4]),row)
    print('rows',len(rows),'first gated origins',len(unique))
    print('earliest',[(r[0],r[1],round(r[2][0],1),r[4],round(r[2][4],2)) for r in list(unique.values())[:14]])
    for row in unique.values():
        tick,car,v,sample,clear,fr,peers=row
        if abs(v[4])<.1:continue
        complete=(v[5]+v[6])/v[2]-(tick-sample)/60.
        results=[(n,screen(row,n,0.6,False),screen(row,n,0.6,True),screen(row,n,complete,True)) for n in shapes(v,fr)]
        print(tick,car,round(v[0],2),clear,'g-L-R',tuple(round(x,2) for x in v[4:7]),round(complete,2),results)
    return rows

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('trace');a=p.parse_args()
    compare(a.trace)

