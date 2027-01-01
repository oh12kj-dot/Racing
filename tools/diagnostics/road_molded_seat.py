"""Independent measured ergonomic Road sport-seat shell construction.
No UE, no body/control changes; input is exact captured cabin-space skin triangles.
Model geometry is a visual ergonomic approximation, not OEM CAD.  Four parts:
seat support pedestal, cushion, shaped back, and independent head restraint.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
import struct

def load_skin(path):
    data=Path(path).read_bytes()
    # RFIT-like triangle chunk exports or raw triangle count+float32 points.
    if data[:4]==b'RFIT':
        magic,ver,fam,count=struct.unpack_from('<IIii',data);off=16;chunks={}
        if ver!=1:raise ValueError('unexpected exact skin RFIT version')
        for k in range(count):
            kind,n=struct.unpack_from('<ii',data,off);off+=8;chunks[kind]=np.frombuffer(data,dtype='<f4',count=n*9,offset=off).reshape(-1,3,3);off+=36*n
        if off!=len(data) or 20 not in chunks:raise ValueError('expected complete exact body part20')
        t=chunks[20]
    elif len(data)>=4 and len(data)==4+36*struct.unpack_from('<I',data)[0]:
        t=np.frombuffer(data,dtype='<f4',offset=4).reshape(-1,3,3)
    else:raise ValueError('unknown exact skin-dump format: '+str(path))
    if len(t)<1000 or not np.isfinite(t).all():raise ValueError('invalid body skin triangles')
    return np.asarray(t,dtype=float)

def smooth_shape(anchor,cap,steps=40):
    """Projected smoothing of one continuous molded surface; never exceed sampled posterior constraints."""
    g=np.minimum(anchor,cap)
    for _ in range(steps):
        p=np.pad(g,1,mode='edge');avg=(p[:-2,1:-1]+p[2:,1:-1]+p[1:-1,:-2]+p[1:-1,2:])/4
        g=np.minimum(.29*anchor+.71*avg,cap)
    return g

def clip_polygon(poly,tri):
    """Clip convex projected polygon against triangle, retaining coincident edges."""
    ab=tri[1]-tri[0];ac=tri[2]-tri[0];orient=ab[0]*ac[1]-ab[1]*ac[0];ori=1. if orient>=0. else -1.
    for a,b in zip(tri,np.roll(tri,-1,axis=0)):
        if len(poly)==0:break
        out=[];d=lambda p:ori*((b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0]));old=poly[-1];dp=d(old)
        for cur in poly:
            dc=d(cur)
            if (dc>=-1e-10)!=(dp>=-1e-10):out.append(old+(cur-old)*dp/(dp-dc))
            if dc>=-1e-10:out.append(cur)
            old,dp=cur,dc
        poly=np.asarray(out)
    return poly

def pair_relief(a,b,axis):
    """Exact greatest front-surface plane overlap along the support normal over projected triangle intersection."""
    ii=[i for i in range(3) if i!=axis];aa=a[:,ii];bb=b[:,ii]
    pa=np.column_stack([aa,np.ones(3)]);pb=np.column_stack([bb,np.ones(3)])
    if min(abs(np.linalg.det(pa)),abs(np.linalg.det(pb)))<1e-8:return .10
    poly=clip_polygon(aa,bb)
    if not len(poly):return 0.
    d=(np.column_stack([poly,np.ones(len(poly))])@(np.linalg.solve(pa,a[:,axis])-np.linalg.solve(pb,b[:,axis])))
    return max(0.,float(d.max()))

def build_molded_grid(x,y,z,axis,cap,anchor):
    result=np.empty(x.shape+(3,));result[:,:,0]=x;result[:,:,1]=y;result[:,:,2]=z;result[:,:,axis]=smooth_shape(anchor,cap);return result

def seat_mesh(grid,axis,thickness,body,bodytri,max_local):
    # One exact intersection-driven projection of the molded surface, followed
    # by smoothing the finite local relief without violating affected vertices.
    # This is not a global clearance offset: pair relief is computed across the
    # actual triangle footprints; any impossible required displacement fails.
    direction=np.zeros(3);direction[axis]=-1.;v,i=closed_grid(grid,direction,thickness);tt=v[i];pairs=body.intersection_pairs(tt);n=grid.shape[0]*grid.shape[1];local=np.zeros(n)
    for a,b in pairs:
        d=pair_relief(tt[a],bodytri[b],axis)+.06
        for j in i[a]%n:local[j]=max(local[j],d)
    maxd=float(local.max())
    if maxd>max_local:return grid,tt,dict(initial_crossings=len(pairs),remaining=len(pairs),max_required_relief_cm=maxd,rejected='local relief exceeds molded-shape allowance')
    # Slightly blend neighbouring relief only, preserving the already proved
    # exact lower bound at intersecting face vertices.
    d=local.reshape(grid.shape[:2]);p=np.pad(d,1,mode='edge');sm=(p[:-2,1:-1]+p[2:,1:-1]+p[1:-1,:-2]+p[1:-1,2:])/4;delta=np.maximum(d,.5*sm)
    g=grid.copy();g[:,:,axis]-=delta;v,i=closed_grid(g,direction,thickness);tt=v[i];remaining=body.intersection_pairs(tt)
    return g,tt,dict(initial_crossings=len(pairs),remaining=len(remaining),max_required_relief_cm=maxd)

def profile_seat(family,parts,skins):
    # M2 source position, Cayman translated/reclined source; retain the actual
    # vehicle-specific 57cm length, 44cm cushion width in its installed frame.
    H=np.array([-36.,-37.,49.2853]) if family==3 else np.array([-24.,-37.,49.2853]);dy=H[1];dx=H[0]+36.;bodytri=np.concatenate(skins);body=TriangleHash(bodytri,3.);rear=TriangleHash(bodytri[:,:,[2,1,0]],3.);hard=TriangleHash(merged(parts,(1,2,3)),5.)
    # Separate central backrest and head restraint; side wings have the source
    # insert's maximal 3.11cm nominal depth, taper around shoulders.
    xs=np.linspace(-61.+dx,-4.+dx,32);ys=np.linspace(-22.,22.,27);u=ys/22.;X,Y=np.meshgrid(xs,dy+ys,indexing='ij');cap=np.full(X.shape,np.inf);anchor=38.8+.01*(X-H[0])+1.1*(abs(u)[None,:]**4)
    for i,x in enumerate(xs):
        for j,y in enumerate(dy+ys):
            q=[z for z in body.vertical_hits(x,y) if 30.<z<58.]
            if q:
                cap[i,j]=min(q)-.08
                # Pad underside supports the glutes and proximal thighs;
                # do not sculpt toward the elevated knees or exceed original seat top.
                if H[0]-20.<x<H[0]+20. and abs(y-dy)<17.:anchor[i,j]=max(anchor[i,j],min(42.8,cap[i,j]))
    cushion=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor)
    # Separate base/hardware support from the padded seat. Anchored at original
    # authored floor, retains seat height while limiting visible thickness.
    BX,BY=np.meshgrid(np.linspace(-56.+dx,-12.+dx,9),np.linspace(dy-15.,dy+15.,9),indexing='ij');base=np.stack([BX,BY,np.full_like(BX,34.4)],axis=-1)
    # Real head restraint is adjustable, independent of the backrest. Use exact
    # all-frame helmet posterior, a 1cm nominal clearance, and source width.
    def molded_back(zs,ws,kind):
        U=np.linspace(-1.,1.,27);Z,U0=np.meshgrid(zs,U,indexing='ij');Y=dy+ws[:,None]*U0;center=[];caps=np.full(Z.shape,np.inf)
        for i,z in enumerate(zs):
            ray=[]
            for y in (dy-3.,dy,dy+3.):
                q=[x for x in rear.vertical_hits(z,y) if -110.<x<H[0]+4.]
                if q:ray.append(min(q)-(1.0 if kind=='head' else .10))
            center.append(min(ray) if ray else np.nan)
            for j,y in enumerate(Y[i]):
                q=[x for x in rear.vertical_hits(z,y) if -110.<x<H[0]+4.]
                if q:caps[i,j]=min(q)-(1.0 if kind=='head' else .10)
        center=np.asarray(center);ok=np.isfinite(center)
        if ok.sum()<3:raise ValueError('too few actual posterior center rays '+kind)
        center=np.interp(zs,zs[ok],center[ok]);p=np.pad(center,2,mode='edge');center=np.convolve(p,[.10,.20,.40,.20,.10],mode='valid');amp=(.6 if kind=='head' else 3.11);anchor=center[:,None]+amp*U0**2
        if kind=='head':
            # Actual helmet rear surface, NOT the neck contour. Separate
            # adjustable pad is almost vertical, with visibly rounded edges.
            # The bottom can have natural neck clearance and does not need to touch.
            top=float(np.min(caps[(Z>=float(zs.min()+.48*np.ptp(zs)))&np.isfinite(caps)]));nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=top-.65*nz**2-.35*U0**2
        g=build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor);return g
    S=rot_y(-30.) if family==4 else np.eye(3);local_skins=[(t-H)@S+H for t in skins] if family==4 else skins;local_bodytri=np.concatenate(local_skins);local_body=TriangleHash(local_bodytri,3.) if family==4 else body
    if family==4:rear=TriangleHash(local_bodytri[:,:,[2,1,0]],3.)
    bz=np.linspace(39.,105. if family==4 else 96.,41 if family==4 else 37);bw=22.-3.4*np.clip((bz-75.)/(bz.max()-75.),0.,1);back=molded_back(bz,bw,'back')
    hz=np.linspace(103. if family==4 else 96.,128. if family==4 else 110.6,22 if family==4 else 15);hw=12.3*(.85+.15*np.sin(np.pi*(hz-hz.min())/(hz.max()-hz.min())));head=molded_back(hz,hw,'head')
    components=[('Base',base,2,15.30,0.),('Cushion',cushion,2,4.0,1.25),('Back',back,0,4.0,1.75),('Head',head,0,4.0,1.0)]
    def support(t,mesh,name):
        verts,inv=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=inv.reshape(-1,3);sel=(abs(verts[:,1]-dy)<=13)&((verts[:,2]<H[2])&(verts[:,0]>H[0]-15)&(verts[:,0]<H[0]+26) if name=="Cushion" else (verts[:,0]<H[0]-5)&(verts[:,2]>=H[2])&(verts[:,2]<92.));ids=np.where(sel)[0];g=TriangleHash(mesh,3.);near=np.zeros(len(verts),dtype=bool);gaps=[]
        for i in ids:
            q=verts[i];j=g.query(q-2.,q+2.)
            if len(j):
                d=float(point_surface_dist(q[None,:],mesh[j])[0]);gaps.append(d);near[i]=d<=.30
        triangles=verts[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(triangles[:,1]-triangles[:,0],triangles[:,2]-triangles[:,0]),axis=1).sum()/2.) if len(triangles) else 0.
        return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)
    grids=[];results={}
    for name,g,axis,thick,lim in components:
        loc=family==4 and name in ('Back','Head');g,t,rec=seat_mesh(g,axis,thick,local_body if loc else body,local_bodytri if loc else bodytri,lim);rec['max_adjacent_step_cm']=float(max(np.max(abs(np.diff(g[:,:,axis],axis=0))),np.max(abs(np.diff(g[:,:,axis],axis=1)))));direction=-np.eye(3)[axis];
        if loc:g=(g-H)@S.T+H;t=(t-H)@S.T+H;direction=S@direction
        rec['closure_direction']=direction.tolist();rec['hard']=len(hard.intersection_pairs(t));rec['bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()];rec['frame_crossings']=[len(TriangleHash(s,3.).intersection_pairs(t)) for s in skins]
        if name in ('Cushion','Back'):rec['central_support']=[support(s,t,name) for s in skins]
        results[name]=rec;grids.append((name,g,direction,thick));print(name,rec,flush=True)
    return results,grids

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--family',type=int,choices=(3,4),required=True);ap.add_argument('--skin',type=Path,nargs='+',required=True);ap.add_argument('--geometry',type=Path,required=True);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--inl',type=Path,required=True);a=ap.parse_args();fam,parts=load_export(a.geometry)
    if fam!=a.family:raise ValueError('geometry family mismatch')
    skins=[load_skin(x) for x in a.skin];r,g=profile_seat(fam,parts,skins);a.out.write_text(json.dumps(dict(family=fam,skins=[str(x) for x in a.skin],results=r,limitations='OEM-inspired visual ergonomic mold, not OEM CAD; exact captured body triangles and actual cabin hard mesh only; support and dynamic frames must be checked.'),indent=2))
    if not all(not x['remaining'] and not x['hard'] and max(x['frame_crossings'])==0 for x in r.values()):return
    prefix='M2Molded' if fam==3 else 'CaymanMolded';lines=['// Diagnostic independent molded seat, actual fit proof required.']
    for name,grid,direction,thick in g:
        n,k=grid.shape[:2];lines +=[f'static constexpr int32 {prefix}{name}Rows={n}, {prefix}{name}Cols={k};',f'static constexpr double {prefix}{name}Thickness={thick};',f'static const FVector {prefix}{name}Direction=FVector('+','.join(f'{v:.9f}' for v in direction)+');',f'static const FVector {prefix}{name}Surface[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in grid.reshape(-1,3)]+['};']
    a.inl.write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
