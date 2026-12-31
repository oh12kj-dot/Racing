"""ZR1 visual molded seat from 12 exact static full-body candidate skin frames.
Shared road_molded_seat projection and geometry; no OEM CAD or dynamic claim.
"""
from road_molded_seat import *
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');v=np.load(p/'zr1-fullbody-lower-clock-skins.npy');skins=[s[m.triangles] for s in v];H=np.array([-22.,-35.,42.85]);h=H;dy=H[1];bt=np.concatenate(skins);# deduplicate exactly invariant triangle poses, retain all distinct
 bt=np.unique(bt.reshape(-1,9),axis=0).reshape(-1,3,3);body=TriangleHash(bt,3.);rear=TriangleHash(bt[:,:,[2,1,0]],3.);trim=np.load(p/'zr1-trim-profile-fit-part2.npy');hard=TriangleHash(np.concatenate([parts[1],trim,parts[3]]),4.);floor=TriangleHash(parts[2],3.)
 # Authored 56cm seat cushion translated along normal seat track +16cm;
 # visual lower shell 46cm width as source; no re-scale of human.
 xs=np.linspace(-55.,1.,32);ys=np.linspace(-23.,23.,27);X,Y=np.meshgrid(xs,dy+ys,indexing='ij');cap=np.full(X.shape,np.inf);anchor=32.5+.045*(X-h[0])+1.6*(abs(ys)[None,:]/23.)**4
 for i,x in enumerate(xs):
  for j,y in enumerate(dy+ys):
   q=[z for z in body.vertical_hits(x,y) if 28.<z<55.]
   if q:
    cap[i,j]=min(q)-.10
    if h[0]-17.<x<h[0]+24. and abs(y-dy)<18:anchor[i,j]=max(anchor[i,j],min(36.,cap[i,j]))
 cushion=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor)
 # Cushion profile same measured adult seat height. Separate 3cm pad and
 # small mounting plinth keep a believable thickness above actual carpet.
 # Base surface will be computed after final cushion lower bound.
 def molded_back(zs,ws,kind):
  U=np.linspace(-1.,1.,27);Z,U0=np.meshgrid(zs,U,indexing='ij');Y=dy+ws[:,None]*U0;center=[];caps=np.full(Z.shape,np.inf)
  for i,z in enumerate(zs):
   ray=[]
   for y in (dy-3.,dy,dy+3.):
    q=[x for x in rear.vertical_hits(z,y) if -110.<x<h[0]+4.]
    if q:ray.append(min(q)-(1.0 if kind=='head' else .10))
   center.append(min(ray) if ray else np.nan)
   for j,y in enumerate(Y[i]):
    q=[x for x in rear.vertical_hits(z,y) if -110.<x<h[0]+4.]
    if q:caps[i,j]=min(q)-(1.0 if kind=='head' else .10)
  center=np.asarray(center);ok=np.isfinite(center)
  if ok.sum()<3:raise ValueError('too few posterior rays '+kind)
  center=np.interp(zs,zs[ok],center[ok]);center=np.convolve(np.pad(center,2,mode='edge'),[.1,.2,.4,.2,.1],mode='valid');anchor=center[:,None]+(.6 if kind=='head' else 3.1)*U0**2
  if kind=='head':
   top=float(np.min(caps[(Z>=float(zs.min()+.48*np.ptp(zs)))&np.isfinite(caps)]));nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=top-.65*nz**2-.35*U0**2
  return build_molded_grid(np.zeros_like(Z),Y,Z,0,caps,anchor)
 bz=np.linspace(34.,89.,35);bw=21.3-4.*(bz-bz.min())/np.ptp(bz);back=molded_back(bz,bw,'back');hz=np.linspace(89.,105.,16);hw=11.4*(.85+.15*np.sin(np.pi*(hz-hz.min())/np.ptp(hz)));head=molded_back(hz,hw,'head')
 def support(t,mesh,name):
  verts,inv=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=inv.reshape(-1,3);sel=(abs(verts[:,1]-dy)<=13)&((verts[:,2]<h[2])&(verts[:,0]>h[0]-15)&(verts[:,0]<h[0]+26) if name=='Cushion' else (verts[:,0]<h[0]-5)&(verts[:,2]>=h[2])&(verts[:,2]<89.));ids=np.where(sel)[0];g=TriangleHash(mesh,3.);near=np.zeros(len(verts),dtype=bool);gaps=[]
  for i in ids:
   q=verts[i];j=g.query(q-2.,q+2.)
   if len(j):
    d=float(point_surface_dist(q[None,:],mesh[j])[0]);gaps.append(d);near[i]=d<=.30
  triangles=verts[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(triangles[:,1]-triangles[:,0],triangles[:,2]-triangles[:,0]),axis=1).sum()/2.) if len(triangles) else 0.
  return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)
 results={};grids=[];meshes=[]
 for name,g,axis,thick,lim in [('Cushion',cushion,2,3.0,1.4),('Back',back,0,3.5,1.75),('Head',head,0,4.,1.)]:
  g,t,rec=seat_mesh(g,axis,thick,body,bt,lim)
  if name=='Back' and 0<rec['remaining']<=10:
   g,t,r2=seat_mesh(g,axis,thick,body,bt,.5);rec['residual_refinement']=r2;rec['remaining']=r2['remaining']
  if name=='Cushion':
   vv,ii=closed_grid(g,[0,0,-1],thick);tt=vv[ii];pairs=hard.intersection_pairs(tt);hot=hard.triangles[np.unique(pairs[:,1])] if len(pairs) else np.empty((0,3,3));ct=tt[np.unique(pairs[:,0])] if len(pairs) else np.empty((0,3,3))
   if len(pairs):
    rec['hard_original_pairs']=int(len(pairs));rec['hard_original_bounds']=[hot.reshape(-1,3).min(0).tolist(),hot.reshape(-1,3).max(0).tolist()];rec['seat_edge_hit_bounds']=[ct.reshape(-1,3).min(0).tolist(),ct.reshape(-1,3).max(0).tolist()]
    print('cushion exact hard',rec['hard_original_bounds'],rec['seat_edge_hit_bounds'],flush=True)
    # Only if the actual interfering trim is at inboard edge. Reduce
    # driver's upholstered cheek by bounded actual measured side relief.
    if ct[:,:,1].min()>dy+15.:
     flat=g.reshape(-1,3);n=len(flat);delta=np.zeros(n)
     for a,b in pairs:
      cut=float(hard.triangles[b,:,1].min())-.10
      for j in ii[a]%n:delta[j]=max(delta[j],float(flat[j,1]-cut))
     rec['inboard_relief_max_cm']=float(delta.max())
     if delta.max()<=3.0:
      d0=delta.reshape(g.shape[:2]);pad=np.pad(d0,1,mode='edge');smo=np.maximum(d0,.5*(pad[:-2,1:-1]+pad[2:,1:-1]+pad[1:-1,:-2]+pad[1:-1,2:])/4.)
      g[:,:,1]-=smo;vv,ii=closed_grid(g,[0,0,-1],thick);t=vv[ii];rec['remaining']=len(body.intersection_pairs(t))
  rec['hard']=int(len(hard.intersection_pairs(t)));rec['bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]
  if name!='Head':
   # seat_mesh proves exact union 0; individual all 12 support values retained.
   rec['central_support']=[support(s,t,name) for s in skins]
  results[name]=rec;grids.append((name,g,axis,thick));meshes.append(t);print(name,rec,flush=True)
 # Pedestal base with actual floor +0.03 support. Keep upper plate below
 # cushion underside and mount 4 rectangular feet at floor if package passes.
 if not any(r['remaining'] or r['hard'] for r in results.values()):
  from road_zr1_pedal_mount_screen import box
  g=grids[0][1];topz=float(g[:,:,2].min()-3.0)-.03;mounts=[]
  for x in(-40.,-13.):
   for y in(dy-13.,dy+13.):
    ff=[]
    for xx in np.linspace(x-2,x+2,5):
     for yy in np.linspace(y-1.5,y+1.5,5):
      z=floor.vertical_hits(xx,yy);z=z[(z>=24)&(z<=30)]
      if len(z):ff.append(float(z.max()))
    if not ff or topz<=max(ff)+.03:mounts.append(dict(reject='floor stack insufficient',floor=max(ff,default=99.),top=topz));continue
    lo=[x-2,y-1.5,max(ff)+.03];hi=[x+2,y+1.5,topz];t=box(lo,hi);mounts.append(dict(lo=lo,hi=hi,hard=len(hard.intersection_pairs(t)),body_cross=len(body.intersection_pairs(t)),floor_gap_max=lo[2]-min(ff)));meshes.append(t)
  results['Base']=mounts;print('Base',mounts,flush=True)
 result=dict(results=results,statement='exact static union 12 cases, original body, v2-only visual seat source dimensions and adjustable seat displacement; no OEM CAD/dynamic fit')
 (p/'zr1-molded-seat-static-proof.json').write_text(json.dumps(result,indent=2))
 # Keep candidate only if all surfaces, mount and real contact support pass.
 if any(results[n]['remaining'] or results[n]['hard'] for n in ('Cushion','Back','Head')) or not results.get('Base') or any('reject'in r or r['hard'] or r['body_cross'] for r in results['Base']):return
 if any(min(x['face_area_cm2'] for x in results[n]['central_support'])<15. for n in ('Cushion','Back')):return
 lines=['// ZR1 exact static ergonomic seat; V2-only diagnostic candidate, no OEM CAD.']
 for n,a,axis,t in grids:
  prefix='ZR1Molded'+n;direction=-np.eye(3)[axis];lines += [f'static constexpr int32 {prefix}Rows={a.shape[0]}, {prefix}Cols={a.shape[1]};',f'static constexpr double {prefix}Thickness={t};',f'static const FVector {prefix}Direction=FVector('+','.join(str(x)for x in direction)+');',f'static const FVector {prefix}Surface[]={{']+['    FVector('+','.join(f'{x:.7f}' for x in q)+'),' for q in a.reshape(-1,3)]+['};']
 (p/'RoadZR1MoldedSeatCandidate.inl').write_text('\n'.join(lines)+'\n');np.save(p/'zr1-molded-seat-static-triangles.npy',np.concatenate(meshes))
if __name__=='__main__':main()