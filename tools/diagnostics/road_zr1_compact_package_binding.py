"""Verify ZR1 compact source package uses original tunnel, calibrated FK and exact runtime constants."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from scipy.spatial import cKDTree
from scipy.spatial.transform import Rotation
from export_calibrated_grips import fmt,GROUPS

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');old=parts[2].astype(float);new=np.load(p/'zr1-trim-profile-fit-part2.npy');delta=new-old;changed=np.any(abs(delta)>1e-12,axis=(1,2));ids=np.where(changed)[0]
 ss=[(-87,11.5,28.,49.),(-58,12.5,28.,54.),(-19,13.,28.,54.),(2,12.,31.,59.),(22,14.,34.,65.),(43,16.,36.,73.),(55,13.,41.,75.)];a=np.arange(24)*2*np.pi/24;R=lambda v:np.sign(v)*abs(v)**.58
 rings=np.array([np.column_stack([np.full(24,x),w*R(np.cos(a)),.5*(t+b+(t-b)*R(np.sin(a)))])for x,w,b,t in ss]);ref=np.concatenate([rings.reshape(-1,3),np.array([[x,0,(b+t)/2]for x,w,b,t in(ss[0],ss[-1])])]);dd,ii=cKDTree(ref).query(old.reshape(-1,3));match=np.all((dd<.0025).reshape(-1,3),axis=1);newref=ref.copy()
 for j in range(3,6):
  for k in range(24):
   if ref[j*24+k,1]<-1e-6:newref[j*24+k,1]*=10.2/ss[j][1]
 pred=old+((newref[ii]-ref[ii])*(dd[:,None]<.0025)).reshape(old.shape);outside=(~match)&np.any(abs(pred-old)>1e-12,axis=(1,2));assert len(ids)==94 and not outside.any() and np.array_equal(pred,new)
 m=load_v15(p/'driver-crest-v17-anatomical.glb');names=np.array(m.names);weights=np.sum(np.isin(names[m.joints],['pelvis']+[n+'_'+s for n in ('thigh','shin','foot')for s in ('L','R')])*m.weights,axis=1);lower=np.load(p/'zr1-compact-wall-mounted-full-lower-skins.npy',mmap_mode='r');upper=np.load(p/'zr1-fullbody-lower-clock-skins.npy',mmap_mode='r');ut=m.triangles[~np.any(weights[m.triangles]>1e-6,axis=1)];lo=old[changed].reshape(-1,3).min(0);hi=old[changed].reshape(-1,3).max(0)
 crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
 gs=TriangleHash(old[changed],2.5);rows=[len(gs.intersection_pairs(crop(v)))for v in lower];us=[len(gs.intersection_pairs(crop(v[ut])))for v in upper]
 # Only the changed 94 faces need rechecking for new seat and controls.
 src=(p/'RoadZR1CompactMountedSeatCandidate.inl').read_text();seat=[]
 for k,d,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+k;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);vv,ix=closed_grid(g,d,t);seat.append(vv[ix])
 sm=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',(p/'RoadZR1CompactMountedSeatMountCandidate.inl').read_text()),dtype=float).reshape(-1,3,3);seat.append(sm);sr=[len(gs.intersection_pairs(crop(v)))for v in seat]
 v=np.load(p/'zr1-compact-wall-mounted-control-meshes.npz');operator=[]
 for k,y in[(1,-39.),(2,-31.)]:
  pivot=np.array([91.,y,47.])
  for t in np.linspace(0,1,21):operator.append(len(gs.intersection_pairs(crop((v['Pedal'+str(k)]-pivot)@rot_y(-12*t).T+pivot))))
 static=[len(gs.intersection_pairs(crop(v[k])))for k in ('Mounts','DeadRest')]
 # Explicit exact arm choices from the same six-candidate score using source grip.
 H=np.array([-22.,-35.,42.85]);B=rot_y(-15.);C=np.array([16.,-35.,77.]);wp=rf/'exact-glove-v17-zr1-lower-clock-reach.json';proof=json.loads(wp.read_text());rest=m.rest;arms=[]
 for roll in (-30.,0.,30.):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll)
  for s in ('R','L'):
   local=proof['hands'][s]['wheel_local_joints']['hand_'+s];wr=Q@np.array(local['rotation_from_reference']);w=C+Q@np.array(local['position_cm']);choices=[]
   for pro in (0.,5.):
    for pole in(-.45,-.20,.12):
     x=arm_pose(rest,s,H,B,w,wr,pro,pole,-.42)
     if x is not None:choices.append((x[1],pro,pole,x[2],x[3],x[4],x[5]))
   best=min(choices,key=lambda x:x[0]);native=min(choices,key=lambda x:x[0]+100.*x[5]);arms.append(dict(wheel_roll_deg=roll,side=s,pro=best[1],pole_y=best[2],elbow=best[3],wrist=best[4],root_err=best[5],twist=best[6],native_score_same=best==native))
 # Emit exact two rows only, isolated from live source.
 import hashlib
 sha=hashlib.sha256(wp.read_bytes()).hexdigest();lines=[f'    // Zr1: {wp.name} SHA256 {sha}']
 for s in ('R','L'):
  d=proof['hands'][s];assert not d['wheel_crossings'] and not any(d['self'].values())
  assert all(d['contacts'][k]['min_gap_cm']<=.3 and d['contacts'][k]['near_le_0_3']>0 for k in GROUPS)
  lines.append(f'    {{RoadSportRoster::Zr1,{int(s=="L")},{{')
  bones=[f'hand_{s}']+[f'finger_{f}_{j}_{s}'for f in range(4)for j in range(1,4)]+[f'thumb_{j}_{s}'for j in range(1,4)]
  for n in bones:
   z=d['wheel_local_joints'][n];mat=np.asarray(z['rotation_from_reference']);assert np.max(np.abs(mat.T@mat-np.eye(3)))<1e-5
   lines.append('        {FVector('+','.join(map(fmt,z['position_cm']))+'), FQuat('+','.join(map(fmt,Rotation.from_matrix(mat).as_quat()))+')},')
  lines.append('    }},')
 (p/'RoadZR1CompactGripRowsCandidate.inl').write_text('\n'.join(lines)+'\n')
 result=dict(changed_faces=int(changed.sum()),matched_loft_faces=int(match.sum()),changed_ids=ids.tolist(),source_formula_error=float(abs(pred-new).max()),outside_faces=int(outside.sum()),positive_exact=bool(np.array_equal(old[old[:,:,1]>=0],new[old[:,:,1]>=0])),XZ_exact=bool(np.array_equal(old[:,:,[0,2]],new[:,:,[0,2]])),old_delta_against_new_lower=rows,old_delta_against_unchanged_upper=us,old_delta_against_seat=sr,old_delta_against_operator=operator,old_delta_against_static=static,original_trim_pass=not any(rows+us+sr+operator+static),grip_sha=sha,arms=arms,note='Only changed faces; all other triangles exactly equal. Static upper score uses arm_pose valid root<.3, elbow15..150, wrist<=60; native picks same score among that set when native_score_same=true. Full runtime body load and dynamic remain unverified.')
 (p/'zr1-compact-trim-necessity-proof.json').write_text(json.dumps(result,indent=2));print(json.dumps({k:v for k,v in result.items()if k not in ('changed_ids','old_delta_against_new_lower','old_delta_against_unchanged_upper','old_delta_against_operator')},indent=2))
if __name__=='__main__':main()
