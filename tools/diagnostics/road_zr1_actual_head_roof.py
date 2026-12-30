"""ZR1 helmet/neck source gaze constraint from five actual recorded skin exports.
No car, roof, spine, limb, seat, driver mesh or input geometry altered.
"""
from road_knee_clearance import *
from road_molded_seat import load_skin
from road_camaro_lowseat import closed_grid
from scipy.spatial import cKDTree
from scipy.spatial.transform import Rotation
import struct

def chunks(path):
 data=Path(path).read_bytes();magic,ver,fam,count=struct.unpack_from('<IIii',data);off=16;out={}
 assert magic==0x54494652 and ver==1 and fam==9
 for k in range(count):
  kind,n=struct.unpack_from('<ii',data,off);off+=8;out[kind]=np.frombuffer(data,dtype='<f4',count=n*9,offset=off).reshape(-1,3,3).astype(float);off+=36*n
 assert off==len(data);return out

def main():
 p=Path('target/driver-redesign-20261229');rr=p/'runtime-road-zr1-mounted-actual';rf=p/'runtime-road-v2-fit-export-null';_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-22.,-35.,42.85]);S=rot_y(-15.);names=np.array(m.names);wn=np.sum(np.isin(names[m.joints],['neck','head'])*m.weights,axis=1);ids=np.where(wn>1e-6)[0];weight=wn[ids];ref=m.vertices[ids];pure=weight>.9999;pure_ref=ref[pure];fitmask=pure_ref[:,2]>60.;headfit=pure_ref[fitmask]-r['neck'];src=(p/'RoadZR1CompactMountedSeatCandidate.inl').read_text();seats=[]
 for key,d,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+key;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,ix=closed_grid(g,d,t);seats.append(v[ix])
 mounts=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',(p/'RoadZR1CompactMountedSeatMountCandidate.inl').read_text()),dtype=float).reshape(-1,3,3)
 hh={name:TriangleHash(mesh,4.)for name,mesh in [('shell',parts[1]),('trim',parts[2]),('glass',parts[3]),('back',seats[1]),('headrest',seats[2]),('posts',mounts[384:])]}
 records=[];poses=[];anchor_index=None;anchor_ref=None
 # Source gaze composed as Rz(yaw)*Ry(-pitch)*Rx(-roll), so cap only
 # additional downward pitch in the measured low roof; retain actual yaw/roll.
 for tag in ('brake','neutral','negative','positive','gas'):
  log=(rr/f'cockpit.txt.zr1-{tag}').read_text();d=chunks(rr/f'cockpit.txt.skin-export-zr1-{tag}.bin');raw=d[20];head=d[22];head_vertices=np.unique(head.reshape(-1,3),axis=0);world=np.unique(raw.reshape(-1,3),axis=0)
  pp=float(re.search('inertial_pitch_deg=('+NUM+r')',log)[1]);ly=float(re.search('load_y=('+NUM+r')',log)[1]);roll=float(np.clip(-ly*.12,-1.8,1.8));B=rot_y(-pp)@axis_rot([1.,0.,0.],-roll)@S;sp=H+S@r['spine_lower'];pivot=sp+B@(r['neck']-r['spine_lower'])
  # Exact brake landmarks from native pure-head hit logs provide independent
  # rotation; other gaze frames recovered by rigid registration of helmet.
  if tag=='brake':
   vp=r'X=('+NUM+r') Y=('+NUM+r') Z=('+NUM+r')';pa=np.array([list(map(float,x))for x in re.findall(r'actual='+vp+r' ref='+vp+r' weights=head:65535,',log)]);a,b=pa[:,:3],pa[:,3:];u,sv,vt=np.linalg.svd((b-b.mean(0)).T@(a-a.mean(0)));R=vt.T@u.T;shift=a.mean(0)-R@b.mean(0);assert np.linalg.norm(shift+R@r['neck']-pivot)<.005
  else:
   assert anchor_index is not None
   target=raw.reshape(-1,3)[anchor_index]-pivot
   u,sv,vt=np.linalg.svd(anchor_ref.T@target);R=vt.T@u.T
  tree=cKDTree(head_vertices)
  for j in range(25):
   err,ii=tree.query(headfit@R.T+pivot);target=head_vertices[ii]-pivot;u,sv,vt=np.linalg.svd(headfit.T@target);R1=vt.T@u.T
   if np.linalg.det(R1)<0:raise ValueError('improper rigid registration')
   if np.max(abs(R1-R))<1e-9:break
   R=R1
  err,ix=tree.query(headfit@R.T+pivot);assert np.max(err)<.015,(tag,'pure head registration',np.max(err))
  if tag=='brake':
   anchor_ref=headfit.copy();er0,anchor_index=cKDTree(raw.reshape(-1,3)).query(headfit@R.T+pivot);assert er0.max()<.015
  euler=Rotation.from_matrix(R).as_euler('ZYX',degrees=True);pitch=-euler[1];yaw=euler[0];gr=-euler[2]
  # Every source vertex with head/neck influence, including chest/neck
  # mixed collar, maps to exact actual rendered triangle soup.
  chest=sp+(ref-r['spine_lower'])@B.T;old=(pivot+(ref-r['neck'])@R.T)*weight[:,None]+chest*(1.-weight[:,None])
  wtree=cKDTree(world);er,wi=wtree.query(old);matched=er<.025
  # Reconstruct inverse mapping so every duplicate exact native coordinate
  # receives the same weighted motion. Prefer nearest predicted rest entry.
  src_tree=cKDTree(old);flat=raw.reshape(-1,3);dis,mi=src_tree.query(flat);change=dis<.025
  pure_actual=np.sum(matched[pure]);mixed_actual=np.sum(matched[~pure]);assert pure_actual==pure.sum() and mixed_actual>=.98*(~pure).sum(),(tag,pure_actual,mixed_actual)
  affected=np.any(change.reshape(-1,3),axis=1);orig=raw[affected];base={k:len(g.intersection_pairs(orig))for k,g in hh.items()};assert base['trim']==(11 if tag=='brake'else 0),(tag,base)
  rec=dict(tag=tag,actual_pitch_deg=float(pitch),yaw_deg=float(yaw),roll_deg=float(gr),neck_cm=pivot.tolist(),max_pure_registration_error_cm=float(err.max()),pure_mapped=int(pure_actual),mixed_mapped=int(mixed_actual),mixed_total=int((~pure).sum()),affected_actual_triangles=int(affected.sum()),before=base)
  records.append(rec);poses.append((raw,flat,mi,change,affected,old,weight,ref,pivot,R,yaw,pitch,gr))
  print('pose',rec,flush=True)
 # First measure brake safe ceiling directly, then one chosen common car-
 # specific cap across all recorded samples; no artificial head translation.
 def assess(item,cap):
  raw,flat,mi,change,aff,old,w,ref,pivot,R,yaw,pitch,gr=item
  new_pitch=max(pitch,cap);Q=Rotation.from_euler('ZYX',[yaw,-new_pitch,-gr],degrees=True).as_matrix()
  diff=((ref-r['neck'])@(Q-R).T)*w[:,None];new=flat.copy();new[change]+=diff[mi[change]];mesh=new.reshape(raw.shape)[aff]
  return dict(cap_pitch_deg=cap,new_pitch_deg=float(new_pitch),max_delta_cm=float(np.linalg.norm(diff,axis=1).max()),counts={k:len(g.intersection_pairs(mesh))for k,g in hh.items()})
 # Neutral gaze -3 is authored nominal; initially preserve it by restricting
 # extra look-down under fore load. If it fails, use measured -2.5 ceiling.
 caps=[assess(poses[0],c)for c in(-3.,-2.5,-2.)];print('brake candidates',caps,flush=True)
 best=next((z['cap_pitch_deg']for z in caps if not any(z['counts'].values())),None)
 if best is None:result=dict(records=records,brake_caps=caps,pass_all=False)
 else:
  for rec,item in zip(records,poses):rec['after']=assess(item,best);print('after',rec['tag'],rec['after'],flush=True)
  hard_pass=all(not any(x['after']['counts'][k]for k in ('shell','trim','glass'))for x in records);seat_nonregression=all(x['after']['counts'][k]<=x['before'][k]for x in records for k in ('back','headrest','posts'));passed=hard_pass and seat_nonregression;result=dict(records=records,brake_caps=caps,chosen_cap=best,pass_all=passed,hard_pass_all=hard_pass,seat_nonregression=seat_nonregression,full_seat_pass=False,note='Source-specific maximum downward UE Gaze.Pitch; preserve actual yaw/roll and neck pivot, same neck/head rigid delta weighted by exact head/neck influences, no torso/seat/roof/physics change. Static five actual frames only.')
 (p/'zr1-actual-head-roof-pitch-proof.json').write_text(json.dumps(result,indent=2));print('PASS',result['pass_all'],flush=True)
if __name__=='__main__':main()
