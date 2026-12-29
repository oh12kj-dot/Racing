"""GT-R independently molded sculpted performance bucket seat prototype.
Nissan official GT-R release: sculpted performance bucket seats;
https://global.nissannews.com/en/releases/071024-01-e
Use exact captured adult geometry and current source RFIT. No body/exterior
changes. Preserve source pad planform, bolster profile and driver-side support.
"""
from road_molded_seat import *

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';files=sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-gtr-*.bin'));skins=[load_skin(f) for f in files];fam,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.06.bin');assert fam==6 and len(skins)==2;H=np.array([-18.,-38.,44.0355]);dy=H[1];union=np.concatenate(skins);body=TriangleHash(union,3.);rear=TriangleHash(union[:,:,[2,1,0]],3.);hard=TriangleHash(merged(parts,(1,2,3)),5.);results={};grids=[];mounts=[]
    # Current source cushion depth47.9cm and original half width23.6cm;
    # retain its length with slightly narrowed side trim to clear actual console/sill.
    xs=np.linspace(-39.,8.,32);ys=np.linspace(dy-21.5,dy+21.5,29);X,Y=np.meshgrid(xs,ys,indexing='ij');U=abs(Y-dy)/21.5;cap=np.full(X.shape,np.inf);L=(X+39.)/47.;anchor=31.7-2.81*L+3.89*np.exp(-((L-.68)/.54)**2)+4.5*np.clip((U-.55)/.45,0,1)**2*(3.-2.*np.clip((U-.55)/.45,0,1))
    # Sample the notch in its final Y coordinates, rather than pushing
    # already-supported cushion points sideways into the proximal thigh.
    # Exact fixed buckle bounds and smooth plateau as above; no hard-trim edits.
    u=np.clip(np.maximum(np.maximum(-34.5-X,X+23.),0)/3.,0,1);window=1.-u*u*(3.-2.*u)
    for i in range(len(xs)):
        oldmax=float(Y[i].max());q=np.clip((Y[i]+28.)/(oldmax+28.),0,1);Y[i]-=(oldmax+23.9)*q*window[i]
    for i,x in enumerate(xs):
        for j,y in enumerate(Y[i]):
            z=[z for z in body.vertical_hits(x,y) if 30.<z<60.]
            if z:
                cap[i,j]=min(z)-.08
                if H[0]-19.<x<H[0]+23. and abs(y-dy)<17.:anchor[i,j]=max(anchor[i,j],min(38.33,cap[i,j]))
    cushion=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor)
    BX,BY=np.meshgrid(np.linspace(-34.,2.,13),np.linspace(dy-14.,dy+14.,13),indexing='ij');base=np.stack([BX,BY,np.full_like(BX,27.8)],axis=-1)
    # Authoritative current RoadHeroCabin back profile has central gradual
    # taper and side bolsters with padded head support. Retain its
    # lateral profile; independent upper pad + structural bridge form a single
    # supported sport-seat shell when installed. No detached floating pad.
    bz=np.linspace(33.,94.,41);T=np.linspace(0,1,len(bz));ease=lambda t:t*t*(3-2*t);bw=22.5+(18.55-22.5)*ease(T)
    def shaped(zs,ws,head=False):
        V=np.linspace(-1.,1.,29);Z,V0=np.meshgrid(zs,V,indexing='ij');Y=dy+ws[:,None]*V0;caps=np.full(Z.shape,np.inf);centre=[]
        for i,z in enumerate(zs):
            rr=[]
            for y in (dy-3.,dy,dy+3.):
                q=[x for x in rear.vertical_hits(z,y) if -105.<x<H[0]+4.]
                if q:rr.append(min(q)-(1.0 if head else .10))
            centre.append(min(rr) if rr else np.nan)
            for j,y in enumerate(Y[i]):
                q=[x for x in rear.vertical_hits(z,y) if -105.<x<H[0]+4.]
                if q:caps[i,j]=min(q)-(1.0 if head else .10)
        c=np.asarray(centre);ok=np.isfinite(c)
        if ok.sum()<3:raise ValueError('insufficient actual support rays')
        c=np.interp(zs,zs[ok],c[ok]);c=np.convolve(np.pad(c,2,mode='edge'),[.10,.20,.40,.20,.10],mode='valid');u=abs(V0);anchor=c[:,None]+2.8*u**2*(1.-.25*np.linspace(0,1,len(zs))[:,None])
        if head:
            top=float(np.min(caps[(Z>=zs.min()+.48*np.ptp(zs))&np.isfinite(caps)]));nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=top-.65*nz*nz-.35*u*u
        return build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor)
    back=shaped(bz,bw);hz=np.linspace(93.,113.3,21);hw=11.*(.85+.15*np.sin(np.pi*(hz-hz.min())/(hz.max()-hz.min())));head=shaped(hz,hw,True)
    def support(t,mesh,name):
        v,inv=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=inv.reshape(-1,3);sel=(abs(v[:,1]-dy)<=13)&((v[:,2]<H[2])&(v[:,0]>H[0]-15)&(v[:,0]<H[0]+23) if name=='Cushion' else (v[:,0]<H[0]-5)&(v[:,2]>=H[2])&(v[:,2]<96.));ids=np.where(sel)[0];g=TriangleHash(mesh,3.);near=np.zeros(len(v),dtype=bool);gaps=[]
        for i in ids:
            q=v[i];j=g.query(q-2.,q+2.)
            if len(j):gap=float(point_surface_dist(q[None,:],mesh[j])[0]);gaps.append(gap);near[i]=gap<=.30
        tt=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(tt[:,1]-tt[:,0],tt[:,2]-tt[:,0]),axis=1).sum()/2.) if len(tt) else 0.
        return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)
    def back_residual(gg,t,thick):
        # Only the exact ten neutral residual crossings: weighted projected
        # constraints over this local patch, no global retreat or repeat loop.
        q=body.intersection_pairs(t);vv=t[q[:,0]].reshape(-1,3);lo,hi=vv.min(0),vv.max(0);fade=2.5
        gd=np.maximum(np.maximum(lo-gg,gg-hi),0);u=np.clip(gd[:,:,1:].max(2)/fade,0,1);w=1.-u*u*(3.-2.*u);v0,ix=closed_grid(gg,[-1,0,0],thick);wt=np.tile(w.ravel(),2)[ix];h=TriangleHash(union[:,:,[1,2,0]],3.);required=0.
        for fi in np.flatnonzero(np.any(wt>0,axis=1)):
            a=t[fi];aa=a[:,1:];pa=np.column_stack([aa,np.ones(3)])
            if abs(np.linalg.det(pa))<1e-8:continue
            for j in h.query(np.r_[aa.min(0),-1e3],np.r_[aa.max(0),a[:,0].max()+.055]):
                b=union[j];bb=b[:,1:];pb=np.column_stack([bb,np.ones(3)])
                if abs(np.linalg.det(pb))<1e-8:continue
                poly=clip_polygon(aa,bb)
                if not len(poly):continue
                ps=np.column_stack([poly,np.ones(len(poly))]);delta=ps@(np.linalg.solve(pa,a[:,0])-np.linalg.solve(pb,b[:,0]));uv=ps@np.linalg.solve(pa,wt[fi]);required=max(required,float(np.max((delta+.055)/np.maximum(uv,1e-10))))
        if required>.75:return gg,t,dict(additional_rejected_depth_cm=required)
        qg=gg.copy();qg[:,:,0]-=np.ceil(required*1e4)/1e4*w;v,ix=closed_grid(qg,[-1,0,0],thick);tt=v[ix];return qg,tt,dict(additional_relief_cm=required,additional_bounds=[lo.tolist(),hi.tolist()],additional_fade_cm=fade,remaining=len(body.intersection_pairs(tt)))
    def slope_limit(g,axis,limit):
        # Maximal feasible smooth surface <= proven original at each node.
        # Multi-source shortest-path solves all adjacent slope inequalities
        # deterministically (only moves padding away from the body).
        import heapq
        ii=[a for a in range(3) if a!=axis];r,c=g.shape[:2];val=g[:,:,axis].copy();heap=[(float(val[i,j]),i,j) for i in range(r) for j in range(c)];heapq.heapify(heap)
        while heap:
            x,i,j=heapq.heappop(heap)
            if x>val[i,j]+1.e-10:continue
            for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
                if not(0<=a<r and 0<=b<c):continue
                y=x+limit*float(np.linalg.norm(g[i,j,ii]-g[a,b,ii]))
                if val[a,b]>y+1e-10:val[a,b]=y;heapq.heappush(heap,(y,a,b))
        out=g.copy();out[:,:,axis]=val;return out,float((g[:,:,axis]-val).max())
    def max_slope(g,axis):
        ii=[a for a in range(3) if a!=axis];res=[]
        for direction in (0,1):
            d=np.diff(g,axis=direction);a=abs(d[:,:,axis]);plan=np.linalg.norm(d[:,:,ii],axis=2);ratio=a/plan;q=np.unravel_index(ratio.argmax(),ratio.shape);j=list(q);j[direction]+=1;res.append(dict(slope=float(ratio[q]),step=float(a[q]),spacing=float(plan[q]),a=g[q].tolist(),b=g[tuple(j)].tolist()))
        return max(res,key=lambda v:v['slope'])
    for name,grid,axis,thick,lim in [('Base',base,2,3.7,0.),('Cushion',cushion,2,2.5,1.25),('Back',back,0,4.,1.75),('Head',head,0,4.,1.)]:
        gg,t,rec=seat_mesh(grid,axis,thick,body,union,lim)
        if name=='Back' and 0<rec['remaining']<=10:
            gg,t,relief=back_residual(gg,t,thick);rec.update(relief)
        if name=='Back' and rec['remaining']==0:
            # Actual retained buckle/stalk (RoadHeroCabin FrontChair) occupies
            # X[-32.003,-25.397], Y[-23.341,-18.159], Z[29.499,42.501].
            # Access notch only in inner seat edge around the mechanism. No
            # buckle relocation; taper over measured footprint plus 2.5 cm
            # margin, preserve all centre upholstery and fixed outside shell.
            before=t;gg=gg.copy();dim=0 if name=='Cushion' else 2;low,high=(-34.5,-23.) if name=='Cushion' else (32.,45.);u=np.clip(np.maximum(np.maximum(low-gg[:,:,dim],gg[:,:,dim]-high),0)/3.,0,1);window=1.-u*u*(3.-2.*u)
            for row in range(len(gg)):
                oldmax=float(gg[row,:,1].max());start=-28.;goal=-23.9
                if oldmax<=goal:continue
                q=np.clip((gg[row,:,1]-start)/(oldmax-start),0,1);gg[row,:,1]-=(oldmax-goal)*q*window[row]
            v,ix=closed_grid(gg,-np.eye(3)[axis],thick);t=v[ix];n0=np.cross(before[:,1]-before[:,0],before[:,2]-before[:,0]);n1=np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]);rec.update(buckle_access_notch=dict(edge_goal_y=-23.9,plateau_cm=[low,high],fade_cm=3.,winding_preserved=bool(np.all(np.einsum('ij,ij->i',n0,n1)>0))),remaining=len(body.intersection_pairs(t)))
        if name in ('Cushion','Back') and rec['remaining']==0:
            sp=max_slope(gg,axis);gg,extra=slope_limit(gg,axis,1.10 if name=='Cushion' else 1.20);v,i=closed_grid(gg,-np.eye(3)[axis],thick);t=v[i];rec.update(slope_original=sp,slope_final=max_slope(gg,axis),slope_limit_max_extra_cm=extra,remaining=len(body.intersection_pairs(t)))
        rec['hard']=len(hard.intersection_pairs(t));rec['bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()];rec['frame_crossings']=[len(TriangleHash(s,3.).intersection_pairs(t)) for s in skins];rec['max_adjacent_step_cm']=float(max(abs(np.diff(gg[:,:,axis],axis=0)).max(),abs(np.diff(gg[:,:,axis],axis=1)).max()));
        if rec['hard']:
            hh=hard.intersection_pairs(t);v=t[hh[:,0]].reshape(-1,3);w=hard.triangles[hh[:,1]].reshape(-1,3);rec['hard_hit_bounds']=[v.min(0).tolist(),v.max(0).tolist()];rec['hard_cabin_bounds']=[w.min(0).tolist(),w.max(0).tolist()];rec['hard_parts']={str(k):len(TriangleHash(parts[k],5.).intersection_pairs(t)) for k in (1,2,3)}
        if name in ('Cushion','Back'):rec['support']=[support(s,t,name) for s in skins]
        results[name]=rec;grids.append((name,gg,axis,thick));print(name,rec,flush=True)
    # Explicitly fail before proposing mounts if any major pad shape fails.
    proof=dict(family=6,source='Current RoadHeroCabin.h GT-R Cushion/SeatBack profile and official Nissan GT-R release sculpted performance bucket seats',frames=[f.name for f in files],results=results,limitations='Source-inspired visual molded contour, not OEM CAD; exact current RFIT and live skin only. Requires mounting proof and actual QA.')
    (p/'road-gtr-independent-molded-seat-proof.json').write_text(json.dumps(proof,indent=2))
    if any(x.get('remaining',0) or x['hard'] for x in results.values()):return
    gm={name:g for name,g,axis,thick in grids};cush=gm['Cushion'];bg=gm['Back'];hg=gm['Head'];railtris=[]
    for yy in (dy-7.,dy+7.):
        xx=np.linspace(-31.,-2.,19);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
        for i,x in enumerate(xx):
            for j,y in enumerate(yv):z=float(np.interp(x,cush[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in cush]))-2.5;top[i,j]=[x,y,z+.015]
        v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.76;railtris.append(v[ix])
    mounts.append(('BaseRails',np.concatenate(railtris)));zs=np.linspace(87.,97.,15);yv=np.linspace(dy-9.,dy+9.,17);bridge=np.zeros((len(zs),len(yv),3));bc=bg.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),bg[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in bg]))-2.45;hx=float(np.interp(y,hg[0,:,1],hg[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    v,ix=closed_grid(bridge,[-1,0,0],2.3);mounts.append(('UpperBridge',v[ix]))
    for name,t in mounts:
        r=dict(triangles=len(t),body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]);results[name]=r;print(name,r,flush=True)
    (p/'road-gtr-independent-molded-seat-proof.json').write_text(json.dumps(proof,indent=2))
    if any(x.get('remaining',x.get('body',0)) or x['hard'] for x in results.values()):return
    lines=['// GT-R visual sculpted performance seat, exact captured skin proof; actual render required.']
    for name,g,axis,thick in grids:
        n,k=g.shape[:2];pr='GtrMolded'+name;D=-np.eye(3)[axis];lines +=[f'static constexpr int32 {pr}Rows={n}, {pr}Cols={k};',f'static constexpr double {pr}Thickness={thick};',f'static const FVector {pr}Direction=FVector('+','.join(f'{x:.7f}' for x in D)+');',f'static const FVector {pr}Surface[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in g.reshape(-1,3)]+['};']
    (p/'RoadGtrMoldedSeatCandidate.inl').write_text('\n'.join(lines)+'\n');lines=['// Exact candidate mounting triangle soups, car coordinates.']
    for name,t in mounts:
        pr='GtrMolded'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadGtrMoldedSeatMounts.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
