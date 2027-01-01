"""Diagnose actual M2 chair overlap using existing UE poses, no geometry edits."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose

def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[3];_,parts=load_export(base/'cockpit.txt.fit-export.03.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;prof=json.loads((base/'exact-glove-v17-m2-batch.json').read_text())['hands'];h=np.array([-36.,-37.,49.2853]);S=np.eye(3);C=np.array([6.,-37.,74.]);p0={'pelvis':(np.eye(3),h+r['pelvis'])};names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];geo={k:TriangleHash(parts[i],3.) for k,i in [('cushion',4),('back',5)]};results=[]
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
  print(rec,flush=True);results.append(rec)
 (p/'road-m2-actual-seat-overlap-proof.json').write_text(json.dumps(results,indent=2))
if __name__=='__main__':main()
