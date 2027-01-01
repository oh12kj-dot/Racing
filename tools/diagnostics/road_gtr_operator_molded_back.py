"""GT-R revised full shoulder/back envelope after exact lower-clock grip.
Preserve passed actual neutral/brake and fixed buckle notch, add six source
static ±actual peak/neutral states, no vehicle exterior/head/body scaling.
Only the shaped back & corresponding upper bridge may change. OEM performance
bucket profile follows RoadHeroCabin; proof is exact mesh diagnostic, not CAD.
"""
from road_molded_seat import *
from road_gtr_operator_full_static import readgrids

def dedup(t):
    a=np.ascontiguousarray(t.reshape(-1,9));_,i=np.unique(a.view(np.dtype((np.void,a.dtype.itemsize*9))).ravel(),return_index=True);return a[i].reshape(-1,3,3)

def main():
    p=Path('target/driver-redesign-20261229');files=sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-gtr-*.bin'));live=[load_skin(f) for f in files];extra=np.load(p/'road-gtr-new-operator-static-skins.npy',mmap_mode='r');assert len(live)==2 and extra.shape==(6,34668,3,3);skins=[*live,*extra];union=dedup(np.concatenate(skins).astype(np.float32));body=TriangleHash(union,3.);rear=TriangleHash(union[:,:,[2,1,0]],3.);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.06.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.);H=np.array([-18.,-38.,44.0355]);dy=H[1]
    # Preserve current seat grid plane dimensions/taper. The buckle access notch
    # is measured relative to actual fixed source stalk (X-32..-25,Y-23..-18).
    src=(p/'RoadGtrMoldedSeatCandidate.inl').read_text();tag='GtrMoldedBack';nr,nc=map(int,re.search(tag+r'Rows=(\d+), '+tag+r'Cols=(\d+)',src).groups());old=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(tag+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);Y=old[:,:,1];Z=old[:,:,2];zs=Z[:,0];U=np.linspace(-1.,1.,nc)[None,:];caps=np.full(Y.shape,np.inf);center=[]
    for i,z in enumerate(zs):
        rr=[]
        for y in (dy-3.,dy,dy+3.):
            q=[x for x in rear.vertical_hits(z,y) if -105.<x<H[0]+4.]
            if q:rr.append(min(q)-.10)
        center.append(min(rr) if rr else np.nan)
        for j,y in enumerate(Y[i]):
            q=[x for x in rear.vertical_hits(z,y) if -105.<x<H[0]+4.]
            if q:caps[i,j]=min(q)-.10
    cc=np.asarray(center);ok=np.isfinite(cc);assert ok.sum()>3;cc=np.interp(zs,zs[ok],cc[ok]);cc=np.convolve(np.pad(cc,2,mode='edge'),[.10,.20,.40,.20,.10],mode='valid');anchor=cc[:,None]+2.8*U**2*(1.-.25*np.linspace(0,1,nr)[:,None]);g=build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor)
    # Reconstruct only upper contour from enlarged exact shoulder envelope;
    # keep the already accepted lower/buckle portion bit-identical if valid.
    blend=np.clip((Z-62.)/6.,0,1);blend=blend*blend*(3.-2.*blend);g[:,:,0]=(1.-blend)*old[:,:,0]+blend*g[:,:,0]
    gg,t,rec=seat_mesh(g,0,4.,body,union,1.75)
    # Existing source-compatible slope bound <= 1.20 via monotone exact graph
    # projection. This cannot push any front vertex into the modeled occupant.
    import heapq
    val=gg[:,:,0].copy();r,c=val.shape;heap=[(float(val[i,j]),i,j) for i in range(r) for j in range(c)];heapq.heapify(heap)
    while heap:
        x,i,j=heapq.heappop(heap)
        if x>val[i,j]+1.e-10:continue
        for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
            if not(0<=a<r and 0<=b<c):continue
            y=x+1.20*float(np.linalg.norm(gg[i,j,1:]-gg[a,b,1:]));
            if val[a,b]>y+1e-10:val[a,b]=y;heapq.heappush(heap,(y,a,b))
    rec['extra_slope_relief_cm']=float((gg[:,:,0]-val).max());gg[:,:,0]=val;v,ix=closed_grid(gg,[-1,0,0],4.);t=v[ix]
    # Sparse posterior rays miss thin oblique triangle footprints; the previous
    # single footprint pass left a bounded residual on one exact static frame.
    # Complete the continuous front-envelope constraint at those actual faces,
    # not another global retreat or a clearance/acceptance relaxation.
    pairs=body.intersection_pairs(t);local=np.zeros(r*c);details=[]
    for a,b in pairs:
        d=pair_relief(t[a],union[b],0)+.06;details.append((int(a),int(b),float(d),t[a].tolist()))
        for j in ix[a]%(r*c):local[j]=max(local[j],d)
    rec['residual_face_projection']={'pairs':len(pairs),'max_cm':float(local.max()),'examples':details[:3]}
    if float(local.max())<=.3:
        val-=local.reshape(r,c);heap=[(float(val[i,j]),i,j) for i in range(r) for j in range(c)];heapq.heapify(heap)
        while heap:
            x,i,j=heapq.heappop(heap)
            if x>val[i,j]+1.e-10:continue
            for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1)):
                if not(0<=a<r and 0<=b<c):continue
                y=x+1.20*float(np.linalg.norm(gg[i,j,1:]-gg[a,b,1:]));
                if val[a,b]>y+1e-10:val[a,b]=y;heapq.heappush(heap,(y,a,b))
        gg[:,:,0]=val;v,ix=closed_grid(gg,[-1,0,0],4.);t=v[ix]
    rec.update(remaining=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),frames=[len(TriangleHash(s,3.).intersection_pairs(t)) for s in skins],max_rear_change_cm=float((old[:,:,0]-gg[:,:,0]).max()),max_forward_change_cm=float((gg[:,:,0]-old[:,:,0]).max()),max_adjacent_step_cm=float(max(abs(np.diff(val,axis=0)).max(),abs(np.diff(val,axis=1)).max())),lower_unchanged=bool(np.array_equal(gg[Z<62.],old[Z<62.])))
    def support(s):
        v,ix=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);sel=(abs(v[:,1]-dy)<=13)&(v[:,0]<H[0]-5)&(v[:,2]>=H[2])&(v[:,2]<92.);ids=np.where(sel)[0];h=TriangleHash(t,3.);near=np.zeros(len(v),dtype=bool);gaps=[]
        for i in ids:
            q=v[i];j=h.query(q-2.,q+2.)
            if len(j):d=float(point_surface_dist(q[None,:],t[j])[0]);gaps.append(d);near[i]=d<=.30
        tt=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(tt[:,1]-tt[:,0],tt[:,2]-tt[:,0]),axis=1).sum()/2.) if len(tt) else 0.;return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)
    rec['support']=[support(s) for s in skins];print('Back',rec,flush=True)
    # Regenerate upper bridge between new back and UNCHANGED actual head pad,
    # keeping body/hard clear and support inset consistent with original shell.
    tag='GtrMoldedHead';nr,nc=map(int,re.search(tag+r'Rows=(\d+), '+tag+r'Cols=(\d+)',src).groups());head=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(tag+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);zs=np.linspace(87.,97.,15);yv=np.linspace(dy-9.,dy+9.,17);bridge=np.zeros((len(zs),len(yv),3));bc=gg.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),gg[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in gg]))-2.45;hx=float(np.interp(y,head[0,:,1],head[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    v,ix=closed_grid(bridge,[-1,0,0],2.3);mount=v[ix];mountrec=dict(body=len(body.intersection_pairs(mount)),hard=len(hard.intersection_pairs(mount)),triangles=len(mount));print('UpperBridge',mountrec,flush=True)
    proof=dict(back=rec,upperbridge=mountrec,live_frames=[f.name for f in files],static_states=6,unique_union=len(union),limitations='Actual neutral/brake plus reconstructed static signed peak arm/body with source steering adjustment; actual turn bones/gaze previously unavailable. Static current RFIT only, no product/runtime claim.')
    (p/'road-gtr-operator-molded-back-proof.json').write_text(json.dumps(proof,indent=2))
    if rec['remaining'] or rec['hard'] or mountrec['body'] or mountrec['hard']:return
    n,k=gg.shape[:2];lines=['// GT-R operator revised shoulder/back: replace ONLY GtrMoldedBack definitions.',f'static constexpr int32 GtrMoldedBackRows={n}, GtrMoldedBackCols={k};','static constexpr double GtrMoldedBackThickness=4.0;','static const FVector GtrMoldedBackDirection=FVector(-1,0,0);','static const FVector GtrMoldedBackSurface[]={']+['    FVector('+','.join(f'{z:.7f}' for z in xyz)+'),' for xyz in gg.reshape(-1,3)]+['};'];(p/'RoadGtrOperatorMoldedBack.inl').write_text('\n'.join(lines)+'\n');lines=['// GT-R operator revised upper bridge: replace only GtrMoldedUpperBridge definitions.',f'static constexpr int32 GtrMoldedUpperBridgeTriangleCount={len(mount)};','static const FVector GtrMoldedUpperBridgeTriangles[]={']+['    FVector('+','.join(f'{z:.7f}' for z in xyz)+'),' for xyz in mount.reshape(-1,3)]+['};'];(p/'RoadGtrOperatorUpperBridge.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()
