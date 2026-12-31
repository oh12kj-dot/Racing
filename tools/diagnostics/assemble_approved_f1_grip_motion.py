"""Connect KJ-approved F1 grip to the shared CC0 adult and recorded steering.
Replace old glove shells and finger bind coordinates (not another avatar).
Use true two-link arm lengths and fixed wheel-local hand poses.
Offline source/pose candidate, no UE/performance or product claim."""
from pathlib import Path
import numpy as np,json,sys,hashlib
from scipy.spatial.transform import Rotation
P=Path('target/driver-redesign-20261229');D=P/'official-base-human-cc0';Q=P/'hand-posing-axis-corrected/real-grip-reference'
sys.path.insert(0,str(P));sys.path.insert(0,str(Path('tools/diagnostics')))
from road_exact_glove_fit import unit,align,angle
from formula_ax26_turn33_interpolation import rot_y,axis_rot
from road_v2_geometry import SkinModel,deform_skin
src=np.load(D/'single-178-clothed-official-v9-formula-raised-neutral-diagnostic.npz')
hand=np.load(D/'cc0-connected-R-hand-neutral-shell-bind-candidate.npz')
accepted=json.loads((Q/'approved-visual-grip-wheel-local.json').read_text())
approved=np.load(Q/'little-photo-final-adjustment.npz')['vertices']
assert accepted['source_pose_sha256']==hashlib.sha256((Q/'little-photo-final-adjustment.npz').read_bytes()).hexdigest()
names=list(src['names']);r=src['rest_positions'].copy();r2=r.copy();axes=src['canonical_component_axes'].copy();M=np.diag([1.,-1.,1.])
index={n:i for i,n in enumerate(names)}
assert np.array_equal(src['names'],hand['names'])
right_ids=[index[n] for n in accepted['bone_names']];left_ids=[index[n.replace('_R','_L')]for n in accepted['bone_names']]
for i,k in zip(right_ids,left_ids):
 r2[i]=hand['rest_positions'][i];r2[k]=M@r2[i]
 axes[i]=hand['canonical_component_axes'][i];axes[k]=M@axes[i]@M
# Replace only disconnected old glove material, keep every used non-glove
# vertex and all non-glove topology/UV/material/weights exactly.
F=src['triangles'];m=src['materials'];keepf=m!=3;keepv=np.unique(F[keepf]);remap=np.full(len(src['vertices']),-1);remap[keepv]=np.arange(len(keepv))
V0=src['vertices'][keepv];F0=remap[F[keepf]];j0=src['joints'][keepv];w0=src['weights'][keepv]
fingerids=[i for i in right_ids+left_ids if names[i].startswith(('finger_','thumb_'))]
assert not np.any((w0>1e-8)&np.isin(j0,fingerids)), 'finger joints affect non-glove source'
VR=hand['vertices'];FR=hand['triangles'];jR=hand['joints'];wR=hand['weights'];jL=jR.copy()
for a,b in zip(right_ids,left_ids):jL[jR==a]=b
VL=VR@M.T;FL=FR[:,[0,2,1]]
nv=len(V0);nh=len(VR)
V=np.concatenate([V0,VR,VL]);Fnew=np.concatenate([F0,FR+nv,FL+nv+nh])
j=np.concatenate([j0,jR,jL]);w=np.concatenate([w0,wR,wR])
mat=np.r_[m[keepf],hand['materials'],hand['materials']]
UV=np.concatenate([src['triangle_uv'][keepf],hand['triangle_uv'],hand['triangle_uv'][:,[0,2,1]]])
outsrc=Q/'single-178-approved-grip-v2-source.npz'
# Morph positions in this exporter are DELTAS, not absolute positions.
# Native skin readback showed the previous absolute-hand fill displaced
# the glove shells by tens of cm despite exact bone positions.
# Old glove rows have zero deltas in every existing target; retain that.
assert np.max(np.abs(src['morph_positions'][:,np.unique(F[~keepf])]))<1e-9
morph=np.concatenate([src['morph_positions'][:,keepv],np.zeros((len(src['morph_names']),2*nh,3))],axis=1)
assert np.array_equal(V[:nv],V0) and np.array_equal(w[:nv],w0) and np.array_equal(UV[:len(F0)],src['triangle_uv'][keepf])
if "--range-candidate" not in sys.argv:
 np.savez_compressed(outsrc,vertices=V,triangles=Fnew,joints=j,weights=w,materials=mat,triangle_uv=UV,names=src['names'],parent_names=src['parent_names'],rest_positions=r2,canonical_component_axes=axes,morph_positions=morph,morph_names=src['morph_names'],original_non_glove_vertex_ids=keepv,hand_vertex_start=nv,hand_vertex_count=nh)
# Source pose from the existing supported raised F1 driver.
replay=json.loads((D/'formula-raised-native-exact-replay.json').read_text(encoding='utf-8-sig'))
P0={n:(np.asarray(v['rotation_from_reference']),np.asarray(v['position_cm']))for n,v in replay['samples']['raised-neutral']['pose'].items()}
oldM=SkinModel(src['vertices'],F,src['joints'],src['weights'],tuple(names),r,tuple(src['parent_names']),m)
baseS=deform_skin(oldM,P0)
baseActual=np.load(D/'cc0-ax26-photo-rearshift-lower-cloth-corrected-candidate.npz')['vertices']
assert baseS.shape==baseActual.shape
# Preserve lower body, helmet, and non-arm baked clothing correction from
# the preceding actual supported sample, only move arms by skin delta.
wristR=accepted['right']['hand_R'];WHEEL=np.array([46.,0.,54.8]);BASE=rot_y(-9.)
def circ(G,W,a,b):
 U=unit(W-G);d=np.linalg.norm(W-G);c=(a*a-b*b+d*d)/(2*d);h2=a*a-c*c
 if h2<0:raise ValueError(('arm unreachable',d,a,b))
 return G+c*U,np.sqrt(h2),U
def world_pose(deg,pole_deg=0.):
 q=BASE@axis_rot([1.,0.,0.],deg);P1={n:(v[0].copy(),v[1].copy())for n,v in P0.items()}
 for n,v in accepted['right'].items():
  rot=np.array(v['rotation_from_reference']);pos=np.array(v['position_cm'])
  P1[n]=(q@rot,WHEEL+q@pos);ln=n.replace('_R','_L');P1[ln]=(q@M@rot@M,WHEEL+q@M@pos)
 rows={}
 for side in ('R','L'):
  u,f,h=(n+'_'+side for n in ('upperarm','forearm','hand'));G,E0,W0=[P0[n][1]for n in (u,f,h)];W=P1[h][1]
  a=np.linalg.norm(r[index[f]]-r[index[u]]);b=np.linalg.norm(r[index[h]]-r[index[f]])
  c0,_,u0=circ(G,W0,a,b);pole=unit(E0-c0)
  c,h0,U=circ(G,W,a,b);pv=align(u0,U)@pole;pv=unit(pv-U*(pv@U));pv=axis_rot(U,pole_deg*(1 if side=="R" else -1))@pv;E=c+h0*pv
  for n,X,Y in ((u,G,E),(f,E,W)):
   A0=P0[n][0]@src['canonical_component_axes'][index[n]]
   B0=align(A0[:,0],unit(Y-X))@A0
   P1[n]=(B0@src['canonical_component_axes'][index[n]].T,X.copy())
  rows[side]={'arm_length_cm':[float(np.linalg.norm(E-G)),float(np.linalg.norm(W-E))],
    'elbow_deg':float(angle(G-E,W-E)),'wrist_delta_from_previous_cm':float(np.linalg.norm(W-W0)),'wrist_cm':W.tolist()}
 return P1,q,rows
# Separate optional full-range candidate; preserve prior binding sample,
# shared body asset, approved grip and existing paddle pose. The 20deg
# mirrored elbow-plane shift is a bounded candidate from the source screen.
if "--range-candidate" in sys.argv:
 prior=Q/'approved-grip-native-replay-paddle.json'
 doc=json.loads(prior.read_text(encoding='utf8'))
 assert doc['asset_sha256'] and len(doc['samples'])==21
 angles={'approved-grip-885':float(doc['samples']['approved-grip-885']['degrees'])}
 angles.update({f'range-{deg:+03d}':float(deg) for deg in range(-66,67,3)})
 candidate={};elbows=[];errors=[]
 for key,deg in angles.items():
  pose,q,arms=world_pose(deg,20.)
  candidate[key]={'degrees':deg,'pose':{n:dict(rotation_from_reference=np.round(a,9).tolist(),position_cm=np.round(b,9).tolist()) for n,(a,b) in pose.items()}}
  elbows.extend(v['elbow_deg'] for v in arms.values())
  errors.extend(abs(v['arm_length_cm'][0]-np.linalg.norm(r[index['forearm_'+side]]-r[index['upperarm_'+side]])) for side,v in arms.items())
 doc['samples']=candidate
 doc['source_pose_sha256']=hashlib.sha256(json.dumps(candidate,sort_keys=True,separators=(',',':')).encode()).hexdigest()
 payload=json.dumps(doc,separators=(',',':')).encode('utf8');assert len(payload)<512*1024, len(payload)
 out=Q/'approved-grip-native-replay-full-range.json';out.write_bytes(payload)
 h=0xcbf29ce484222325
 for byte in payload:h=((h^byte)*0x100000001b3)&0xffffffffffffffff
 print('full range candidate',len(candidate),'samples bytes',len(payload),'FNV',f'{h:016x}','poseSHA',doc['source_pose_sha256'],'elbows',min(elbows),max(elbows),'arm max diff',max(errors))
 sys.exit(0)

# 21 actual racing frames from the existing wheel test, no synthetic gear
# change inserted at the separate static 0 frame.
manifest=D/'runtime-cc0-formula-photo-wheel-panel-closure/wheel-panel-actual-source-manifest.json'
raw=json.loads(manifest.read_text());assert raw['actual_recorded_not_synthetic'];frames=[x for x in raw['frames'] if x['frame']>0]
allv=[];rows=[];allposes=[]
for rec in frames:
 deg=float(rec['raw_wheel_deg']);P1,q,ar=world_pose(deg)
 # Only arm delta on existing validated body, rest of clothing unchanged.
 B=baseActual+deform_skin(oldM,P1)-baseS
 HR=WHEEL+approved@q.T;HL=WHEEL+(approved@M.T)@q.T
 X=np.concatenate([B[keepv],HR,HL]);allv.append(X)
 rootR=P1['hand_R'][1];rootL=P1['hand_L'][1]
 localR=(HR-WHEEL)@q;err=float(np.max(np.linalg.norm(localR-approved,axis=1)))
 rows.append({'frame':rec['frame'],'gear':rec['gear'],'steering_deg':deg,'arm':ar,'grip_local_error_cm':err})
 allposes.append({n:dict(rotation_from_reference=a.tolist(),position_cm=b.tolist())for n,(a,b) in P1.items()})
wheel=np.load(Q/'little-photo-final-adjustment.npz')['wheel']
np.savez_compressed(Q/'approved-grip-recorded-steering-v2.npz',vertices=np.array(allv),triangles=Fnew,materials=mat,wheel=wheel,raw_wheel_deg=np.array([r['steering_deg']for r in rows]),wheel_center=WHEEL,base_rotation=BASE,hand_vertex_start=nv,hand_vertex_count=nh)
out={'scope':'CPU source and recorded steering candidate only; no UE or shipping binding. Corrected hand bind coordinates and mirrored left from same adult. Existing body/clothes/helmet retained, arm IK true dimensions.',
 'source_file':str(outsrc),'source_sha256':hashlib.sha256(outsrc.read_bytes()).hexdigest(),'manifest_sha256':hashlib.sha256(manifest.read_bytes()).hexdigest(),
 'non_glove_vertices':len(V0),'hand_vertices_per_side':nh,'triangles':len(Fnew),'frame_count':len(rows),'max_grip_local_error_cm':max(r['grip_local_error_cm']for r in rows),'rows':rows,'poses':allposes,'shift_claim':False}
(Q/'approved-grip-recorded-steering-v2.json').write_text(json.dumps(out,indent=2),encoding='utf8')
print('assembled',len(V),len(Fnew),'frames',len(rows),'max grip local error',out['max_grip_local_error_cm'])
print('arms length min max',[(s,min(r['arm'][s]['arm_length_cm'][0]for r in rows),max(r['arm'][s]['arm_length_cm'][0]for r in rows),min(r['arm'][s]['elbow_deg']for r in rows),max(r['arm'][s]['elbow_deg']for r in rows))for s in ('R','L')])
