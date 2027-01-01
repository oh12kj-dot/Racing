"""Diagnose actual M2 chair overlap using existing UE poses, no geometry edits."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose

def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';current=p/'runtime-road-m2-cayman-seat-export';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[3];_,parts=load_export(current/'cockpit.txt.fit-export.03.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;prof=json.loads((base/'exact-glove-v17-m2-batch.json').read_text())['hands'];h=np.array([-36.,-37.,49.2853]);S=np.eye(3);C=np.array([6.,-37.,74.]);p0={'pelvis':(np.eye(3),h+r['pelvis'])};names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];geo={k:TriangleHash(parts[i],3.) for k,i in [('cushion',4),('back',5)]};results=[];skins=[];traces=[]
 for event,sub,tag in [('neutral','runtime-road-v17-seat-final','m2-neutral'),('held','runtime-road-common-inertial-proof','m2-shift')]:
  log=(p/sub/f'cockpit.txt.{tag}').read_text();Q,act,err=parse_pose(log,r);pitch=float(re.search(r'inertial_pitch_deg=('+NUM+r')',log)[1]) if 'inertial_pitch_deg=' in log else 0.;ly=float(re.search(r'load_y=('+NUM+r')',log)[1]) if 'load_y=' in log else 0.;roll=float(np.clip(-ly*.12,-1.8,1.8));reach=float(re.search(r' reach=('+NUM+r')',log)[1]);B=rot_y(-(pitch-3.*reach))@axis_rot([1.,0.,0.],-roll)@S;pivot=h+S@r['spine_lower'];up=lambda n:pivot+B@(r[n]-r['spine_lower']);err_root=float(np.linalg.norm(up('clavicle_R')-act['clavicle_R'][1]));ps=dict(p0)
  for key in ('spine_lower','spine_upper','chest'):ps[key]=(B,up(key))
  ps['neck']=(np.eye(3),up('neck'));ps['head']=(np.eye(3),up('neck')+r['head']-r['neck']);ps.update(act)
  for side in ('R','L'):
   for key,z in prof[side]['wheel_local_joints'].items():
    if key!='hand_'+side:ps[key]=(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm']))
  v=deform_skin(m,ps);tri=m.triangles[~np.any(np.isin(dom[m.triangles],[n for n in m.names if any(x in n for x in ("thumb","index","middle","ring","little","hand"))]),axis=1)];t=v[tri];rec=dict(event=event,reference_error=err,clavicle_root_error=err_root,reach=reach,results={})
  for k,i in [('cushion',4),('back',5)]:
   pairs=geo[k].intersection_pairs(t);
   if not len(pairs):rec["results"][k]=dict(count=0);continue;
   ids=np.unique(pairs[:,0]);jc=np.unique(pairs[:,1]);u,ct=np.unique(dom[tri[ids]],return_counts=True);hits=t[ids];cabhit=parts[i][jc];torso=pairs[~np.any(np.isin(dom[tri[pairs[:,0]]],['neck','head']),axis=1)];
   # Signed local plane spans directly from intersecting body and seat faces.
   A=parts[i][pairs[:,1]];V=t[pairs[:,0]];N=np.cross(A[:,1]-A[:,0],A[:,2]-A[:,0]);N/=np.maximum(np.linalg.norm(N,axis=1)[:,None],1e-12);D=np.sum((V-A[:,:1])*N[:,None],axis=-1);span=np.minimum(abs(D.min(1)),abs(D.max(1)));region=np.mean(A,axis=1);roles={'lower_back_or_cushion':region[:,2]<60.,'mid_back':(region[:,2]>=60.)&(region[:,2]<90.),'headrest':region[:,2]>=90.};rec['results'][k]=dict(count=len(pairs),torso_count=len(torso),bones={str(a):int(b) for a,b in zip(u,ct)},bounds=[hits.reshape(-1,3).min(0).tolist(),hits.reshape(-1,3).max(0).tolist()],cabin_bounds=[cabhit.reshape(-1,3).min(0).tolist(),cabhit.reshape(-1,3).max(0).tolist()],local_plane_span_max=float((D.max(1)-D.min(1)).max()),min_two_sided_extent_max=float(span.max()),by_height={a:dict(count=int(mask.sum()),span_max=float((D[mask].max(1)-D[mask].min(1)).max()) if mask.any() else 0) for a,mask in roles.items()});
  print(rec,flush=True);results.append(rec);skins.append(v);traces.append(t)
 # Separate source-proportioned contoured cushion and seat back, retaining
 # original outer span; no sparse lateral interpolation of arm/leg rays.
 from road_camaro_lowseat import closed_grid
 bodytri=np.concatenate(traces);body=TriangleHash(bodytri,3.);rear=TriangleHash(bodytri[:,:,[2,1,0]],3.);hard=TriangleHash(merged(parts,(1,2,3)),5.)
 xs=np.linspace(-61.,-4.,30);ys=np.linspace(-59.,-15.,25);seat=np.zeros((len(xs),len(ys),3));back=np.zeros((37,len(ys),3));zs=np.linspace(39.,110.,37)
 for i,x in enumerate(xs):
  for j,y in enumerate(ys):
   q=[z for z in body.vertical_hits(x,y) if 30.<z<58.];u=abs(y-h[1])/22.;z0=38.8+.01*(x+36)+1.10*u**4
   if q:z0=min(z0,min(q)-.12)
   seat[i,j]=[x,y,z0]
 for i,z in enumerate(zs):
  T=np.clip((z-37.5)/51.35,0,1);w=22.-max(0.,z-88.)*0.45
  # Back lumbar centre is based on actual joint support rays; constrain
  # relative shoulder/lateral bolsters by the source insert's 3.11cm square
  # contour, taper head restraint to original width. Do not follow limbs.
  centre=[]
  for y in (h[1]-4,h[1],h[1]+4):
   q=[x for x in rear.vertical_hits(z,y) if -90.<x<-33.]
   if q:centre.append(min(q)-.15)
  xc=min(centre) if centre else float(np.interp(z,[39.,85.,110.],[-53.,-70.,-74.]))
  for j,u in enumerate(np.linspace(-1.,1.,len(ys))):
   y=h[1]+u*w;xx=xc+3.11*u*u;q=[x for x in rear.vertical_hits(z,y) if -90.<x<-33.]
   if q:xx=min(xx,min(q)-.15)
   back[i,j]=[xx,y,z]
 # Single geometric correction based on exact surface intersection and a
 # bounded local 2mm rearward cap; reject deep conflicts without tuning.
 data={};candidate=[]
 def support(v,gg,tt,key):
  sel=(abs(v[:,1]-h[1])<=13)&(np.isin(dom,['pelvis','thigh_R','thigh_L'])&(v[:,2]<h[2]) if key=='cushion' else np.isin(dom,['pelvis','spine_lower','spine_upper','chest'])&(v[:,0]<h[0]-5));ids=np.where(sel)[0];gaps={}
  for ii in ids:
   x=v[ii];near=gg.query(x-2.,x+2.)
   if len(near):gaps[int(ii)]=float(point_surface_dist(x[None,:],tt[near])[0])
  return dict(near=sum(x<=.3 for x in gaps.values()),min_gap=min(gaps.values(),default=99.))
 for key,grid,axis in [('cushion',seat,[0,0,-1]),('back',back,[-1,0,0])]:
  ori=grid.copy();vv,ii=closed_grid(grid,axis,2.2);tt=vv[ii];hit=body.intersection_pairs(tt);flat=grid.reshape(-1,3);js=np.unique(ii[np.unique(hit[:,0])].ravel()%len(flat));flat[js]+=np.array(axis)*.2;vv,ii=closed_grid(grid,axis,2.2);tt=vv[ii];gg=TriangleHash(tt,3.);out=dict(initial_body=len(hit),after_body=len(body.intersection_pairs(tt)),hard=len(hard.intersection_pairs(tt)),support=[support(v,gg,tt,key) for v in skins],move_cm=float(np.linalg.norm(grid-ori,axis=-1).max()),bounds=[vv.min(0).tolist(),vv.max(0).tolist()]);print(key,out,flush=True);data[key]=out;candidate.append((key,grid))
 (p/'road-m2-source-profile-seat-candidate-proof.json').write_text(json.dumps(dict(actual=results,candidate=data,reference='BMW M2 M Sport seat, OEM 2023/2024 more pronounced side bolsters and adjustable head restraints; this is proportioned modeled contour, not OEM CAD. source RoadNewCoupeCabin.h insert 3.11*U^2, existing width 44cm; no independent physical dimensions.'),indent=2))
 if all(not v['after_body'] and not v['hard'] and all(s['near']>0 for s in v['support']) for v in data.values()):
  out=['// Diagnostic M2 source-profile seat; not approved.']
  for key,g in candidate:
   n,k=g.shape[:2];prefix='M2Profile'+key.capitalize();out +=[f'static constexpr int32 {prefix}Rows={n}, {prefix}Cols={k};',f'static const FVector {prefix}Surface[]={{']+['    FVector('+','.join(f'{a:.7f}' for a in x)+'),' for x in g.reshape(-1,3)]+['};']
  (p/'RoadM2SourceProfileSeatCandidate.inl').write_text('\n'.join(out)+'\n')
if __name__=='__main__':main()
