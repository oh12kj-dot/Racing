"""MC20 new lower-clock profile exact static whole-body candidate."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');rest=m.rest;prof=json.loads((base/'exact-glove-v17-mc20-lower-clock-reach.json').read_text())['hands'];rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);C=f['wheel']+np.array([-2.,0.,3.]);p0=test_candidate(f,parts,m,load_profile(base,12),{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f['wheel'])@rot_y(14.)
 src=(root/'ue/Source/RaceSpectator/RoadMC20LowSeat.inl').read_text()
 def seat(key):
  nr,nc=map(int,re.search(r'MC20'+key+r'Rows=(\d+), MC20'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'MC20'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return TriangleHash(v[i],3.)
 sr=(root/'ue/Source/RaceSpectator/RoadMC20Footrest.inl').read_text();v=np.array([list(map(float,x)) for x in re.findall(r'M.Vertex\(FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',sr)]);footrest=TriangleHash(v.reshape(-1,3,3),2.5);geom={'hard':hard,'seat_cushion':seat('Cushion'),'seat_back':seat('Back'),'footrest':footrest}
 results=[];traces=[];skins=[]
 for roll in (0.,-37.4493,37.4493):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(p0);arm=[]
  for side in ('R','L'):
   grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];options=[]
   for pro in (0.,5.,8.):
    for pole in (-.45,-.20,.12):
     q=arm_pose(rest,side,h,B,w,wr,pro,pole,-.42)
     if q is not None:options.append(q)
   if not options:raise ValueError('arm')
   q=min(options,key=lambda x:x[1]);ps.update(q[0]);ps.update(grip);arm.append([q[2],q[3],q[4]])
  wh=TriangleHash(wl@Q.T+C,2.5)
  for pedal,theta in [(1,-25.),(2,-16.)]:
   pp=dict(ps)
   for side,angle0,k0 in [('R',5.,None),('L',theta,pedal)]:
    cal=next((x for x in rows if x['family_id']==12 and x['pedal']==k0),None);a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];ank=np.array([40.64094,-56.,30.360564649550554]) if cal is None else np.array(cal['neutral_ankle_cm']);boot=p0[c][0] if cal is None else rot_y(-cal['neutral_pitch_deg']);knee,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),angle0)@(knee-hip);pp[a]=(align(rest[b]-rest[a],k-hip),hip);pp[b]=(align(rest[c]-rest[b],ank-k),k);pp[c]=(boot,ank)
   v=deform_skin(m,pp);t=v[m.triangles];res={};details={}
   for key,g in dict(geom,wheel=wh).items():
    hit=g.intersection_pairs(t);res[key]=int(len(hit))
    if len(hit):
     i=np.unique(hit[:,0]);u,n=np.unique(dom[m.triangles[i]],return_counts=True);details[key]={'bones':{str(a):int(b) for a,b in zip(u,n)},'bounds':[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()]}
   rec=dict(roll=roll,pedal=pedal,arm=arm,counts=res,details=details);results.append(rec);traces.append(t);skins.append(v)

 # Reconstruct the current back grid exactly. Correct only vertices in the
 # collision support envelope, using the actual intersection triangles.
 nr,nc=map(int,re.search(r'MC20BackRows=(\d+), MC20BackCols=(\d+)',src).groups());old=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'MC20BackSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);g=old.copy()
 # Original MC20 authored BackAt front contour: Side=sign(cos)*abs(cos)^.60,
 # Depth=abs(sin)^.72; front X relative central at each row is
 # (4.4+3.5*Bell((T-.45)/.32)*Side²)*Depth+4.4*Side²-4.4.
 # Preserve actual central support from old measured grid. Limit only outer
 # lateral wing projection to that existing photo-referenced source profile,
 # instead of mapping absent lateral posterior rays or arms into upholstery.
 original_projection=[];source_projection=[];capped_projection=[]
 for i in range(nr):
  T=i/(nr-1);centre=old[i,nc//2,0];width=max(abs(old[i,:,1]-h[1]));side=np.minimum(1.,abs(old[i,:,1]-h[1])/width)
  dep=np.maximum(0.,1-side**(2/.60))**(.72/2)
  # Bell in RoadPressTools = exp(-x*x); only used as source profile.
  cap=(4.4+3.5*np.exp(-((T-.45)/.32)**2)*side**2)*dep+4.4*side**2-4.4
  outer=abs(old[i,:,1]-h[1])>13.;g[i,outer,0]=np.minimum(g[i,outer,0],centre+cap[outer])
  original_projection.append(float((old[i,:,0]-centre).max()));source_projection.append(float(cap.max()));capped_projection.append(float((g[i,:,0]-centre).max()))
 before_local=g.copy();alltri=np.concatenate(traces);body=TriangleHash(alltri,3.)
 for n in range(3):
  vs,ix=closed_grid(g,[-1,0,0],2.2);pairs=body.intersection_pairs(vs[ix]);print('union',n,len(pairs),flush=True)
  if not len(pairs):break
  flat=g.reshape(-1,3);count=len(flat)
  for sf,bf in pairs:
   cap=float(alltri[bf,:,0].min())-.12
   for j in ix[sf]%count:
    if flat[j,0]>cap:flat[j,0]=cap
 vs,ix=closed_grid(g,[-1,0,0],2.2);tt=vs[ix];cand=TriangleHash(tt,3.);v0,i0=closed_grid(old,[-1,0,0],2.2);original=TriangleHash(v0[i0],3.);delta=old[:,:,0]-g[:,:,0];idx=np.unravel_index(np.argmax(delta),delta.shape);central=[];areas=[]
 # Actual central lower posterior vertex support and triangle-weighted area
 # estimates, checking each of the six poses. Face contributes its area
 # only if all vertices have exact distance <=.3; no AABB false contact.
 def support(v,g0,t0):
  sel=(np.abs(v[:,1]-h[1])<=13)&(v[:,0]<h[0]-5.)&np.isin(dom,['pelvis','spine_lower','spine_upper','chest']);ids=np.where(sel)[0];gaps={}
  for ii in ids:
   x=v[ii];near=g0.query(x-2.,x+2.)
   if len(near):gaps[int(ii)]=float(point_surface_dist(x[None,:],t0[near])[0])
  ok=np.zeros(len(v),dtype=bool);ok[[i for i,d in gaps.items() if d<=.3]]=True;tri=m.triangles[np.all(ok[m.triangles],axis=1)];area=float(np.linalg.norm(np.cross(v[tri[:,1]]-v[tri[:,0]],v[tri[:,2]]-v[tri[:,0]]),axis=1).sum()/2) if len(tri) else 0.
  return dict(near=int(ok.sum()),min_gap=min(gaps.values(),default=99.),area_cm2=area,count=len(ids))
 for v in skins:central.append(dict(before=support(v,original,v0[i0]),after=support(v,cand,tt)))
 summary=dict(source_wing_projection_max=float(max(source_projection)),old_projection_max=float(max(original_projection)),capped_projection_max=float(max(capped_projection)),max_postcap_local_retreat=float(np.max(before_local[:,:,0]-g[:,:,0])),body_crosses=len(body.intersection_pairs(tt)),hard_crosses=len(hard.intersection_pairs(tt)),max_retreat_cm=float(delta[idx]),max_retreat_original=old[idx].tolist(),max_retreat_after=g[idx].tolist(),moved_vertices=int((delta>.01).sum()),central_max_retreat=float(delta[np.abs(old[:,:,1]-h[1])<=13].max()),central_contact=central)
 print(summary,flush=True)
 with (p/'road-mc20-realstyle-back-union-proof.json').open('x') as o:json.dump(dict(results=results,summary=summary),o,indent=2)
 if summary['body_crosses'] or summary['hard_crosses']:return
 # Preserve even nonpassing physical shape in target only for inspection;
 # parent must judge max/region and support, no production source alteration.
 lines=['// MC20 lower-clock six-pose diagnostic seatback; not yet approved.',
 'static constexpr int32 MC20RealStyleBackRows='+str(nr)+', MC20RealStyleBackCols='+str(nc)+';',
 'static const FVector MC20RealStyleBackSurface[]={']
 for q in g.reshape(-1,3):lines.append('    FVector('+','.join(f'{float(x):.7f}' for x in q)+'),')
 lines.append('};');(p/'RoadMC20RealStyleBackCandidate.inl').write_text('\n'.join(lines)+'\n',encoding='utf-8')
if __name__=='__main__':main()
