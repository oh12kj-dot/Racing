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
        if ']],[' not in a[16] or not a[16].endswith(']'):continue
        fr,peers=a[16].split(']],[')
        yield tick,car,vals,sample,clear,np.array(ast.literal_eval(fr+']]')),ast.literal_eval('['+peers)

def shapes(vals,f,peers=()):
    s,t,v,psi,g,L,R,react,hl,hw,_=vals
    x,ref,k,wl,wr,lo,hi,z,h,zk,hk,p,grip=f.T
    # Both native curves share the same initial state and tracking error.
    err=t-z[0]
    assert abs(z[0]-h[0])<1e-8
    # C² phase reshaping inside the same stock Lane transaction: both
    # endpoints and the handoff station/owner are identical to stock.
    # Never migrate across the reference or add a later shoulder owner.
    u=np.clip(x/L,0.,1.)
    f=u*u*u*(10.+u*(-15.+6.*u))
    held=h-z
    bump=np.where(x<L,held*(1.-f),0.)
    held_release=z+bump+err
    def curvature(y):
        d=np.gradient(y,x,edge_order=2)
        a=np.arctan2(d,1-k*y)
        return (k+np.gradient(a,x,edge_order=2))/np.hypot(1.-k*y,d)
    out={
        'stock zero': (z+err,zk),
        'retain within original handoff': (held_release, zk+curvature(held_release)-curvature(z+err)),
        'keep observed shoulder, then return': (h+err,hk),
    }
    # Bearing, not signed offset relative to solo line. Only genuine
    # observed overlap, not a car far ahead creating a hypothetical block.
    h0=hl*abs(math.cos(psi))+hw*abs(math.sin(psi))
    w0=hw*abs(math.cos(psi))+hl*abs(math.sin(psi))
    adjacent=[]
    for id,ds,ct,cv,cy,ch,cw,ya in peers:
        hh=ch*abs(math.cos(ya))+cw*abs(math.sin(ya))
        ww=cw*abs(math.cos(ya))+ch*abs(math.sin(ya))
        sep=ct-t
        if abs(ds)<h0+hh and w0+ww<abs(sep)<w0+ww+4.0:
            adjacent.append((abs(sep),id,sep))
    if adjacent:
        chosen=min(adjacent)
        away=z+err-math.copysign(1.,chosen[2])*abs(bump)
        out['away from real peer, same handoff']=(away,zk+curvature(away)-curvature(z+err))
    return out

def screen(row,name,h,ordinary=True, *, residual=None):
    tick,car,vals,sample,clear,f,peers=row
    s,t,v,psi,g,L,R,react,hl,hw,_=vals
    x,ref,k,wl,wr,lo,hi,z,side,zk,hk,p,grip=f.T
    path,curve=shapes(vals,f,peers)[name]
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

def actual_stock_and_shadow(row,drive,name='retain within original handoff'):
    tick,car,vals,sample,clear,f,peers=row
    s,t,v,psi,g,L,R,react,hl,hw,_=vals
    x,ref,k,wl,wr,lo,hi,z,side,zk,hk,p,grip=f.T
    later={(int(q['tick'])+120,int(q['car'])):q for q in csv.DictReader(Path(drive).open(encoding='utf8'))}
    known={q[0]:q[5:7] for q in peers}
    known[car]=(hl,hw)
    # Actual native positions are evaluation only. Policy can never see
    # these at admission. An unknown-body peer gets an upper envelope.
    if not clear:return None
    shape,cpath=shapes(vals,f,peers)[name]
    gdiff=shape-shapes(vals,f)['stock zero'][0]
    slope=np.gradient(gdiff,x,edge_order=2)
    result=[]
    for world in sorted({k[0] for k in later if k[1]==car and k[0]>=tick}):
        own=later[world,car]
        xx=float(own['s'])-s
        if xx<0:continue
        if xx>L+23.:break
        y0=float(own['t']); yaw=abs(float(own['heading'])); speed=float(own['v'])/3.6
        y1=y0+float(np.interp(xx,x,gdiff))
        yaw1=yaw+abs(math.atan(float(np.interp(xx,x,slope))))
        if abs(xx)>x[-1]:break
        v_lim=float(np.interp(xx,x,grip))
        curv1=float(np.interp(xx,x,cpath))
        bounds=[float(np.interp(xx,x,n)) for n in (wl,wr)]
        arms=[]
        for center,angle in ((y0,yaw),(y1,yaw1)):
            a=abs(math.cos(angle))*hl+abs(math.sin(angle))*hw
            b=abs(math.cos(angle))*hw+abs(math.sin(angle))*hl
            physical_rear=[]
            for oid in range(1,25):
                if oid==car or (world,oid) not in later:continue
                p0=later[world,oid]
                s1=float(p0['s']);t1=float(p0['t']);psi1=abs(float(p0['heading']))
                h1,w1=known.get(oid,(2.504,1.03))
                a1=h1*abs(math.cos(psi1))+w1*abs(math.sin(psi1))
                b1=w1*abs(math.cos(psi1))+h1*abs(math.sin(psi1))
                physical_rear.append((max(abs(s1-(s+xx))-a-a1,abs(t1-center)-b-b1),oid))
            arms.append((min(bounds[0]-center-b,bounds[1]+center-b),min(physical_rear)))
        result.append((world,xx,y0,y1,float(own['v']),float(own['br']),float(own['steer']),
                       float(own['hit']),v_lim-speed*speed*abs(curv1),*arms))
    return result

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
        results=[(n,screen(row,n,0.6,False),screen(row,n,0.6,True),screen(row,n,(v[5]/v[2]-(tick-sample)/60.) if n in ('retain within original handoff','away from real peer, same handoff') else complete,True)) for n in shapes(v,fr,peers)]
        print(tick,car,round(v[0],2),clear,'g-L-R',tuple(round(x,2) for x in v[4:7]),round(complete,2),results)
    return rows

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('trace');p.add_argument('--drive');p.add_argument('--car',type=int,default=1);a=p.parse_args()
    rows=compare(a.trace)
    if a.drive:
        witness=next((r for r in rows if r[1]==a.car and r[4]),None)
        if witness:
            data=actual_stock_and_shadow(witness,a.drive)
            print('stock-world fitted pair',len(data),'states',data[0],data[-1])
            print('stock min paint,peer', min(q[-2][0] for q in data),min(q[-2][1] for q in data))
            print('shadow min paint,peer,grip',min(q[-1][0] for q in data),min(q[-1][1] for q in data),min(q[-3] for q in data))

