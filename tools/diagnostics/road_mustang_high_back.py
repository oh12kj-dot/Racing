"""Independent high-back Mustang visual seat, retain already clear source cushion.
Ford 2024 manual p119: adjustable head restraint, top aligned with occupant head.
https://www.fordservicecontent.com/Ford_Content/Catalog/owner_information/2024_Ford_Mustang_Owners_Manual_version_2_om_EN-AU.pdf#page=119
Existing source RoadCoach.h full back topology doesn't fit adult; no unsupported headrest translation.
"""
from road_molded_seat import *

def main():
    p=Path('target/driver-redesign-20261229');files=sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-mustang-*.bin'));skins=[load_skin(f) for f in files];assert len(skins)==3
    _,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.02.bin');n=len(parts[4]);cushion=parts[6][:n];oldback=parts[6][n:];hard=TriangleHash(merged(parts,(1,2,3)),5.);union=np.concatenate(skins);body=TriangleHash(union,3.);rear=TriangleHash(union[:,:,[2,1,0]],3.);H=np.array([-32.,-37.,50.512]);dy=H[1]
    # Source main back 50.8cm high; adult shoulder is near z96.1, so a
    # continuous upper extension joins restraint around actual adult head.
    # Width follows actual source B/W, tapers above shoulder in production
    # upper-shoulder sport-seat outline. No change to car structure or seat H.
    bz=np.linspace(39.,104.,43);T=np.linspace(0.,1.,len(bz));u=np.clip((bz-38.3)/50.8,0,1);bw=20.7+3.3*np.exp(-((u-.67)/.19)**2)-4.8*u*u;bw*=1.-.45*np.clip((bz-90.)/14.,0,1)**2
    def shaped(zs,ws,head=False):
        V=np.linspace(-1.,1.,29);Z,V0=np.meshgrid(zs,V,indexing='ij');Y=dy+ws[:,None]*V0;caps=np.full(Z.shape,np.inf);centre=[]
        for i,z in enumerate(zs):
            rr=[]
            for y in (dy-3.,dy,dy+3.):
                q=[x for x in rear.vertical_hits(z,y) if -125.<x<H[0]+4.]
                if q:rr.append(min(q)-(1.0 if head else .10))
            centre.append(min(rr) if rr else np.nan)
            for j,y in enumerate(Y[i]):
                q=[x for x in rear.vertical_hits(z,y) if -125.<x<H[0]+4.]
                if q:caps[i,j]=min(q)-(1.0 if head else .10)
        c=np.asarray(centre);ok=np.isfinite(c);assert ok.sum()>3
        c=np.interp(zs,zs[ok],c[ok]);c=np.convolve(np.pad(c,2,mode='edge'),[.10,.20,.40,.20,.10],mode='valid');u=abs(V0);anchor=c[:,None]+3.5*u**2*(1.-.25*np.linspace(0,1,len(zs))[:,None])
        if head:
            # Upper helmet clearance should not retreat the entire lumbar pad.
            nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=c[:,None]-.65*nz*nz-.35*u*u
        return build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor)
    back=shaped(bz,bw);hz=np.linspace(109.,131.,23);hw=11.5*(.85+.15*np.sin(np.pi*(hz-hz.min())/np.ptp(hz)));head=shaped(hz,hw,True)
    def info(mesh):return dict(body=[len(TriangleHash(s,3.).intersection_pairs(mesh)) for s in skins],hard=len(hard.intersection_pairs(mesh)),bounds=[mesh.reshape(-1,3).min(0).tolist(),mesh.reshape(-1,3).max(0).tolist()])
    def support(s,mesh):
        v,ix=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);sel=(abs(v[:,1]-dy)<=13)&(v[:,0]<H[0]-5)&(v[:,2]>=H[2])&(v[:,2]<98.);h=TriangleHash(mesh,3.);near=np.zeros(len(v),dtype=bool);gaps=[]
        for i in np.where(sel)[0]:
            q=v[i];j=h.query(q-2.,q+2.)
            if len(j):d=float(point_surface_dist(q[None,:],mesh[j])[0]);gaps.append(d);near[i]=d<=.3
        tt=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(tt[:,1]-tt[:,0],tt[:,2]-tt[:,0]),axis=1).sum()/2.) if len(tt) else 0.;return dict(area_cm2=area,min_gap_cm=min(gaps,default=99.),vertices=int(near.sum()))
    # The first exact shape identified sparse oblique upper-shoulder residuals
    # and a neck-bridge collision from raw linear interpolation. Use one
    # posterior projected-face constraint plus slope-continuity on both.
    def constrained(g,t,thick,limit):
        import heapq
        r,c=g.shape[:2];v,ix=closed_grid(g,[-1,0,0],thick);pairs=body.intersection_pairs(v[ix]);d=np.zeros(r*c)
        for a,b in pairs:
            q=pair_relief(v[ix][a],union[b],0)+.06
            for k in ix[a]%(r*c):d[k]=max(d[k],q)
        if d.max()>limit:return g,t,dict(rejected_depth_cm=float(d.max()))
        val=g[:,:,0]-d.reshape(r,c);heap=[(float(val[i,j]),i,j) for i in range(r) for j in range(c)];heapq.heapify(heap)
        while heap:
            x,i,j=heapq.heappop(heap)
            if x>val[i,j]+1.e-10:continue
            for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
                if not(0<=a<r and 0<=b<c):continue
                y=x+1.2*np.linalg.norm(g[i,j,1:]-g[a,b,1:]);
                if val[a,b]>y+1.e-10:val[a,b]=y;heapq.heappush(heap,(float(y),a,b))
        g=g.copy();g[:,:,0]=val;v,ix=closed_grid(g,[-1,0,0],thick);return g,v[ix],dict(face_constraints=len(pairs),max_exact_cm=float(d.max()))
    records={};grids=[]
    for name,gg,thick,limit in [('Back',back,4.,1.75),('Head',head,4.,1.0)]:
        g,t,r=seat_mesh(gg,0,thick,body,union,limit);g,t,rr=constrained(g,t,thick,.40);r.update(rr);r.update(info(t));r["remaining"]=sum(r["body"]);r['max_adjacent_step_cm']=float(max(abs(np.diff(g[:,:,0],axis=0)).max(),abs(np.diff(g[:,:,0],axis=1)).max()));
        if name=='Back':r['support']=[support(s,t) for s in skins]
        records[name]=r;grids.append((name,g,t,thick));print(name,r,flush=True)
    bg=grids[0][1];hg=grids[1][1];zs=np.linspace(98.,114.,21);yv=np.linspace(dy-6.,dy+6.,15);bridge=np.zeros((len(zs),len(yv),3));bc=bg.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),bg[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in bg]))-2.45;hx=float(np.interp(y,hg[0,:,1],hg[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    initial_bridge=bridge.copy()
    for i,z in enumerate(zs):
        for j,y in enumerate(yv):
            q=[x for x in rear.vertical_hits(z,y) if -125.<x<H[0]+4.]
            if q:bridge[i,j,0]=min(bridge[i,j,0],min(q)-.20)
    v,ix=closed_grid(bridge,[-1,0,0],2.3);bridge,mount,rr=constrained(bridge,v[ix],2.3,.5);records['Bridge']=info(mount);records['Bridge'].update(rr);records['Bridge']['posterior_corridor_max_cm']=float((initial_bridge[:,:,0]-bridge[:,:,0]).max());records['Bridge']['lower_overlap']=len(TriangleHash(grids[0][2],3.).intersection_pairs(mount));records['Bridge']['upper_overlap']=len(TriangleHash(grids[1][2],3.).intersection_pairs(mount));print('Bridge',records['Bridge'],flush=True)
    # Back-to-original-bottom anchor overlap, in source geometry, not floating.
    lower_overlap=[]
    for i in [0,1,2,3]:
        row=bg[i];t=grids[0][2];sl=t[t[:,:,2].min(1)<=row[0,2]+1e-5];lower_overlap.append(len(TriangleHash(cushion,4.).intersection_pairs(sl)));print('Lower',i,float(row[0,2]),lower_overlap[-1],flush=True)
    proof=dict(old_back=info(oldback),original_cushion=info(cushion),new=records,lower_mount_overlap=lower_overlap,frames=[f.name for f in files],limitations='Exact static live frames, source-shaped seat, no OEM CAD or runtime claim. Original source cushion retained.')
    (p/'road-mustang-high-back-proof.json').write_text(json.dumps(proof,indent=2))
    if any(sum(r['body']) or r['hard'] for r in records.values()):return
    # Save candidates only after exact body and hard checks; physical lower
    # attachment and independent source seat material integration still review.
    lines=['// Mustang visual high-back seat and restraint, original cushion retained.']
    for name,g,t,thick in grids:
        n,k=g.shape[:2];pr='MustangMolded'+name;lines +=[f'static constexpr int32 {pr}Rows={n}, {pr}Cols={k};',f'static constexpr double {pr}Thickness={thick};',f'static const FVector {pr}Direction=FVector(-1,0,0);',f'static const FVector {pr}Surface[]={{']+['    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in g.reshape(-1,3)]+['};']
    lines +=[f'static constexpr int32 MustangMoldedBridgeTriangleCount={len(mount)};', 'static const FVector MustangMoldedBridgeTriangles[]={']+['    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in mount.reshape(-1,3)]+['};'];(p/'RoadMustangHighBackCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
