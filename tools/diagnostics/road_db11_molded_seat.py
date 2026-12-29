"""DB11 AMR visual driver seat, fitted to 12 exact static V17 skin meshes.
Reference: docs/road-db11-mc20-reference.md, OEM 2019 AMR photos and specs;
source RoadDb11Mc20Cabin.h Chair/BackAt. Actual external vehicle/driver fixed.
"""
from road_molded_seat import *

def dedup(t):
    a=np.ascontiguousarray(t.reshape(-1,9));_,i=np.unique(a.view(np.dtype((np.void,a.dtype.itemsize*9))).ravel(),return_index=True);return a[i].reshape(-1,3,3)

def support(t,mesh,H,name):
    verts,inv=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=inv.reshape(-1,3);sel=(abs(verts[:,1]-H[1])<=13)&((verts[:,2]<H[2])&(verts[:,0]>H[0]-15)&(verts[:,0]<H[0]+23) if name=='Cushion' else (verts[:,0]<H[0]-5)&(verts[:,2]>=H[2])&(verts[:,2]<91.));ids=np.where(sel)[0];g=TriangleHash(mesh,3.);near=np.zeros(len(verts),dtype=bool);gaps=[]
    for i in ids:
        q=verts[i];j=g.query(q-2.,q+2.)
        if len(j):d=float(point_surface_dist(q[None,:],mesh[j])[0]);gaps.append(d);near[i]=d<=.30
    triangles=verts[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(triangles[:,1]-triangles[:,0],triangles[:,2]-triangles[:,0]),axis=1).sum()/2.) if len(triangles) else 0.
    return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';skins=np.load(p/'road-db11-operator-static-skins.npy',mmap_mode='r');fam,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.11.bin');H=np.array([-21.,-37.,40.35]);dy=H[1];assert fam==11 and skins.shape==(12,34668,3,3)
    union=dedup(np.asarray(skins).reshape(-1,3,3));print('union exact unique triangles',len(union),'of',12*34668,flush=True);body=TriangleHash(union,3.);rear=TriangleHash(union[:,:,[2,1,0]],3.);hard=TriangleHash(merged(parts,(1,2,3)),5.);results={};grids=[];mounts=[]
    # 38 x43cm low cushion. Actual original source length31.93/width43.71;
    # extend the visual pad slightly to supporting proximal thigh, no wheel or
    # pedal change. Actual pan top and floor leave only low profile construction.
    xs=np.linspace(-37.,1.,29);ys=np.linspace(dy-21.5,dy+21.5,27);X,Y=np.meshgrid(xs,ys,indexing='ij');U=abs(Y-dy)/21.5;cap=np.full(X.shape,np.inf);anchor=31.9+.09*(X-H[0])+1.10*U**4
    for i,x in enumerate(xs):
        for j,y in enumerate(ys):
            q=[z for z in body.vertical_hits(x,y) if 28.<z<55.]
            if q:
                cap[i,j]=min(q)-.08
                if H[0]-14.<x<H[0]+19. and abs(y-dy)<17.:anchor[i,j]=max(anchor[i,j],min(41.,cap[i,j]))
    cushion=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor)
    # Base is shallow, mechanically separate from cushion, at approved floor.
    BX,BY=np.meshgrid(np.linspace(-34.,-2.,11),np.linspace(dy-14.,dy+14.,11),indexing='ij');base=np.stack([BX,BY,np.full_like(BX,27.80)],axis=-1)
    # BackAt original 26cm longitudinal chord, 13.5+9.7*Bell shoulder width,
    # superellipse cross section; use source lateral projection but fit real
    # adult posterior. Seat-specific shape independent of other car seats.
    bz=np.linspace(31.,93.,43);T=np.linspace(0,1,len(bz));ease=lambda x:np.clip(x,0,1)**2*(3-2*np.clip(x,0,1));bw=13.5+9.7*np.exp(-((T-.48)/.34)**2)-5.68*ease((T-.77)/.23)
    def shaped(zs,ws,head=False):
        V=np.linspace(-1.,1.,29);Z,V0=np.meshgrid(zs,V,indexing='ij');Y=dy+ws[:,None]*V0;caps=np.full(Z.shape,np.inf);centre=[]
        for i,z in enumerate(zs):
            rr=[]
            for y in (dy-3.,dy,dy+3.):
                q=[x for x in rear.vertical_hits(z,y) if -90.<x<H[0]+5.]
                if q:rr.append(min(q)-(1.0 if head else .10))
            centre.append(min(rr) if rr else np.nan)
            for j,y in enumerate(Y[i]):
                q=[x for x in rear.vertical_hits(z,y) if -90.<x<H[0]+5.]
                if q:caps[i,j]=min(q)-(1.0 if head else .10)
        c=np.asarray(centre);ok=np.isfinite(c)
        if ok.sum()<3:raise ValueError('insufficient actual support rays')
        c=np.interp(zs,zs[ok],c[ok]);c=np.convolve(np.pad(c,2,mode='edge'),[.10,.20,.40,.20,.10],mode='valid');u=abs(V0);D=np.maximum(0.,1-u**(2/.60))**(.72/2);tt=np.linspace(0,1,len(zs))[:,None];proj=(4.4+3.5*np.exp(-((tt-.45)/.32)**2)*u*u)*D+4.4*u*u-4.4;anchor=c[:,None]+proj
        if head:
            top=float(np.min(caps[(Z>=zs.min()+.48*np.ptp(zs))&np.isfinite(caps)]));nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=top-.65*nz**2-.35*u*u
        return build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor)
    back=shaped(bz,bw);hz=np.linspace(92.,110.,19);hw=12.3*(.85+.15*np.sin(np.pi*(hz-hz.min())/(hz.max()-hz.min())));head=shaped(hz,hw,True)
    # One exact projected correction with the M2 validated geometry procedure.
    for name,grid,axis,thick,lim in [('Base',base,2,1.45,0.),('Cushion',cushion,2,2.2,1.25),('Back',back,0,3.1,1.75),('Head',head,0,3.5,1.)]:
        gg,t,rec=seat_mesh(grid,axis,thick,body,union,lim);rec['hard']=len(hard.intersection_pairs(t));rec['bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()];rec['frame_crossings']=[0]*len(skins) if rec['remaining']==0 else [len(TriangleHash(s,3.).intersection_pairs(t)) for s in skins];rec['max_adjacent_step_cm']=float(max(abs(np.diff(gg[:,:,axis],axis=0)).max(),abs(np.diff(gg[:,:,axis],axis=1)).max()));
        if name in ('Cushion','Back'):rec['central_support']=[support(s,t,H,name) for s in skins]
        print(name,{k:v for k,v in rec.items() if k!='central_support'},'support range',[(min(x['vertices'] for x in rec['central_support']),max(x['vertices'] for x in rec['central_support'])),(min(x['face_area_cm2'] for x in rec['central_support']),max(x['face_area_cm2'] for x in rec['central_support']))] if 'central_support' in rec else '',flush=True);results[name]=rec;grids.append((name,gg,axis,thick))
    # Mount rails exact to foam underside, integrated upper bridge under head pad.
    gm={name:g for name,g,axis,thick in grids};cush=gm['Cushion'];bg=gm['Back'];hg=gm['Head'];railtris=[]
    for yy in (dy-7.,dy+7.):
        xx=np.linspace(-31.,-4.,18);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
        for i,x in enumerate(xx):
            for j,y in enumerate(yv):z=float(np.interp(x,cush[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in cush]))-2.2;top[i,j]=[x,y,z+.015]
        v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.76;railtris.append(v[ix])
    mounts.append(('BaseRails',np.concatenate(railtris)));zs=np.linspace(84.,94.,15);yv=np.linspace(dy-10.,dy+10.,17);bridge=np.zeros((len(zs),len(yv),3));bc=bg.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),bg[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in bg]))-2.45;hx=float(np.interp(y,hg[0,:,1],hg[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    v,ix=closed_grid(bridge,[-1,0,0],2.3);mounts.append(('UpperBridge',v[ix]))
    for name,t in mounts:
        r=dict(triangles=len(t),body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]);results[name]=r;print(name,r,flush=True)
    proof=dict(family=11,source='RoadDb11Mc20Cabin.h + original modeled visual width/contour; docs/road-db11-mc20-reference.md, OEM 2019 AMR images/seat reference',static_skins=len(skins),unique_union=len(union),results=results,limitations='Visual ergonomic source-shaped contour, not OEM CAD. Static exact body triangle input only, actual dynamic QA still required. Lime center stripe should be face color, no raised collision geometry.')
    (p/'road-db11-independent-molded-seat-proof.json').write_text(json.dumps(proof,indent=2))
    if any(x.get('remaining',x.get('body',0)) or x['hard'] for x in results.values()):return
    lines=['// DB11 AMR visual low sport seat, exact 12 static skin proof, actual render required.']
    for name,g,axis,thick in grids:
        n,k=g.shape[:2];pr='Db11Molded'+name;D=-np.eye(3)[axis];lines +=[f'static constexpr int32 {pr}Rows={n}, {pr}Cols={k};',f'static constexpr double {pr}Thickness={thick};',f'static const FVector {pr}Direction=FVector('+','.join(f'{x:.7f}' for x in D)+');',f'static const FVector {pr}Surface[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in g.reshape(-1,3)]+['};']
    (p/'RoadDb11MoldedSeatCandidate.inl').write_text('\n'.join(lines)+'\n');lines=['// Same exact DB11 molded seat mounting triangle soups in car coordinates.']
    for name,t in mounts:
        pr='Db11Molded'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadDb11MoldedSeatMounts.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
