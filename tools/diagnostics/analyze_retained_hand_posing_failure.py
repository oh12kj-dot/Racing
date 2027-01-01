"""Causal read-only analysis of the retained failed Hand Posing rig.
Separate rigid bone pose, skin interpolation, exact wheel surface, and edge distortion.
No new authoring or grip candidate; compare LBS and DQ with identical saved transforms only.
"""
from pathlib import Path
import json,time,sys,numpy as np
from scipy.spatial.transform import Rotation
start=time.monotonic();P=Path('target/driver-redesign-20261229');D=P/'official-base-human-cc0';R=D/'real-f1-wheel-reference';t=P/(sys.argv[1] if len(sys.argv)>1 else 'hand-posing-isolated');sys.path[:0]=[str(P),str(Path('tools/diagnostics'))]
from road_v2_geometry import TriangleHash
from road_exact_glove_fit import point_surface_dist
from gt3_v17pairpose_actual_analysis import vector_exact_pairs
TriangleHash.intersection_pairs=vector_exact_pairs
A=np.load(t/'trial-result.npz');z=np.load(D/'cc0-connected-R-hand-neutral-shell-bind-candidate.npz');old=json.loads((R/'photo-metrology-wheel-connected-right-transfer-proof.json').read_text());B=json.loads((t/'retained-rig-analysis.json').read_text())['bones']; f=z['triangles']; v=z['vertices']; j=z['joints']; weights=z['weights']; names=list(z['names']); r=z['rest_positions']; C=np.diag([1.,-1.,1.]); wrist=names.index('hand_R'); P0=old['pose']['hand_R']; H=np.array(P0['rotation_from_reference']); W=np.array(P0['position_cm']); wheel=A['wheel']; rubber=wheel[A['wheel_groups']=='rubber_grip_R']; X=A['vertices']; X0=A['initial_vertices']; dom=np.array(names)[j[np.arange(len(v)),weights.argmax(1)]]
labels=('little','ring','middle','index','thumb'); s_labels=('finger_0','finger_1','finger_2','finger_3','thumb'); b_labels=('f_pinky','f_ring','f_middle','f_index','thumb'); mapping={wrist:('hand_ik.R','DEF-hand.R')}
for s,b in zip(s_labels,b_labels):
 for k in (1,2,3):mapping[names.index(f'{s}_{k}_R')]=(f'{b}.{k:02}.R',f'DEF-{b}.{k:02}.R')
trans=np.zeros((50,3));rot=np.tile(np.eye(3),(50,1,1));rig=[]
for i,(ctrl,deform) in mapping.items():
 data=B[deform];rest=np.array(data['rest']); pose=np.array(data['pose']); m=pose@np.linalg.inv(rest);rot[i]=C@m[:3,:3]@C;trans[i]=C@m[:3,3]*100
 ctrl_data=B[ctrl]; par=ctrl_data['parent']; b_rest=np.array(ctrl_data['rest']); b_pose=np.array(ctrl_data['pose']); pa_rest=np.array(B[par]['rest']);pa_pose=np.array(B[par]['pose']); joint_pose=np.linalg.inv(pa_pose)@b_pose; joint_rest=np.linalg.inv(pa_rest)@b_rest; local_shift=np.linalg.norm(joint_pose[:3,3]-joint_rest[:3,3])*100; scales=np.linalg.svd(m[:3,:3],compute_uv=False)
 rig.append({'name':names[i],'pose_scale_min':float(scales.min()),'pose_scale_max':float(scales.max()),'local_joint_translation_error_cm':float(local_shift),'relative_delta_deg':Rotation.from_matrix(joint_pose[:3,:3]@joint_rest[:3,:3].T).as_euler('xyz',degrees=True).tolist()})
# Reconstruct exact saved surface from the evaluated bone transforms before using them as evidence.
lbs=np.einsum('nk,nki->ni',weights,np.einsum('nkij,nj->nki',rot[j],v)+trans[j]);error=float(np.max(np.linalg.norm(lbs-X,axis=1)));assert error<.0001,error
# Same joints, alternative interpolation only (read-only diagnostic counterfactual).
def mul(a,b):
 av,aw=a[...,:3],a[...,3:4];bv,bw=b[...,:3],b[...,3:4];return np.concatenate([aw*bv+bw*av+np.cross(av,bv),aw*bw-np.sum(av*bv,axis=-1,keepdims=True)],axis=-1)
def conj(a):return a*np.array([-1.,-1.,-1.,1.])
q=Rotation.from_matrix(rot).as_quat();dual=.5*mul(np.c_[trans,np.zeros(len(trans))],q);qr=q[j];qd=dual[j];refq=qr[np.arange(len(v)),weights.argmax(1)];sg=np.where(np.einsum('nki,ni->nk',qr,refq)<0,-1.,1.);qr=np.sum(weights[...,None]*sg[...,None]*qr,axis=1);qd=np.sum(weights[...,None]*sg[...,None]*qd,axis=1);norm=np.linalg.norm(qr,axis=1)[:,None];qr/=norm;qd/=norm;qd-=qr*np.sum(qr*qd,axis=1)[:,None];DQ=Rotation.from_quat(qr).apply(v)+2*mul(qd,conj(qr))[:,:3]
# True nearest point on all rubber triangles, not a vertex proxy or cylinder approximation.
def nearest(p):
 a,b,c=rubber.transpose(1,0,2);ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=np.sum(n*n,axis=1);pp=p-a;proj=p-(np.sum(pp*n,axis=1)/np.maximum(nn,1e-15))[:,None]*n;d=proj-a;r00=np.sum(ab*ab,axis=1);r01=np.sum(ab*ac,axis=1);r11=np.sum(ac*ac,axis=1);den=r00*r11-r01*r01;u=(r11*np.sum(d*ab,axis=1)-r01*np.sum(d*ac,axis=1))/np.maximum(den,1e-15);w=(r00*np.sum(d*ac,axis=1)-r01*np.sum(d*ab,axis=1))/np.maximum(den,1e-15);dd=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),np.sum((proj-p)**2,axis=1),np.inf)
 for x,y in ((a,b),(b,c),(c,a)):
  e=y-x;k=np.clip(np.sum((p-x)*e,axis=1)/np.maximum(np.sum(e*e,axis=1),1e-15),0,1);g=x+k[:,None]*e;new=np.sum((p-g)**2,axis=1);m=new<dd;dd[m]=new[m];proj[m]=g[m]
 i=int(dd.argmin());return proj[i],float(np.sqrt(dd[i]))
wh=TriangleHash(wheel,2.);rh=TriangleHash(rubber,2.);unit=lambda a:a/max(np.linalg.norm(a),1e-12)
def gap_of(Y,idx):
 near=rh.query(Y[idx].min(0)-8,Y[idx].max(0)+8);return float(point_surface_dist(Y[idx],rubber[near]).min())
groups={}
for lab,src in zip(labels,s_labels):
 ids=[names.index(f'{src}_{k}_R')for k in (1,2,3)]; ix=np.flatnonzero(np.char.startswith(dom,src+'_')); root=rot[ids[0]]@r[ids[0]]+trans[ids[0]]; head2=rot[ids[1]]@r[ids[1]]+trans[ids[1]]; near,rootgap=nearest(root); initialroot=W+H@(r[ids[0]]-r[wrist]); initial2=W+H@(r[ids[1]]-r[wrist]); near0,g0=nearest(initialroot)
 initial_z=H@C@np.array(B[mapping[ids[0]][0]]['rest'])[:3,2];
 groups[lab]={'initial_positive_flexion_toward_grip_dot':float(unit(near0-initialroot)@unit(initial_z)),'initial_min_grip_gap_cm':gap_of(X0,ix),'posed_lbs_min_grip_gap_cm':gap_of(X,ix),'same_joints_dq_min_grip_gap_cm':gap_of(DQ,ix),'mcp_gap_cm':rootgap,'initial_mcp_gap_cm':g0,'initial_proximal_toward_nearest_surface_dot':float(unit(initial2-initialroot)@unit(near0-initialroot)),'posed_proximal_toward_nearest_surface_dot':float(unit(head2-root)@unit(near-root)),'initial_mcp_cm':initialroot.tolist(),'posed_mcp_cm':root.tolist(),'posed_pip_cm':head2.tolist()}
# Self crossings: label triangles by their majority dominant source bone family.
def groupof(name):
 if name.startswith('finger_'):return labels[int(name.split('_')[1])]
 return 'thumb' if name.startswith('thumb_') else 'palm'
from collections import Counter
face_labels=[Counter(groupof(dom[i]) for i in face).most_common(1)[0][0]for face in f]
def measure(Y):
 T=Y[f]; pairs=wh.intersection_pairs(T); selfp=[(i,k)for i,k in TriangleHash(T,1.).intersection_pairs(T)if i<k and not np.intersect1d(f[i],f[k]).size];counts=Counter('/'.join(sorted([face_labels[i],face_labels[k]]))for i,k in selfp);ed=np.unique(np.sort(np.column_stack([f.ravel(),np.roll(f,-1,axis=1).ravel()]),axis=1),axis=0); l0=np.linalg.norm(v[ed[:,1]]-v[ed[:,0]],axis=1); l1=np.linalg.norm(Y[ed[:,1]]-Y[ed[:,0]],axis=1);rat=l1/l0; delta=l1-l0; worst=int(np.argmax(rat)); return {'wheel_pairs':len(pairs),'self_pairs':len(selfp),'self_pairs_by_digit':dict(counts),'edge_ratio_percentiles':np.percentile(rat,[0,5,50,95,100]).tolist(),'edge_absolute_delta_cm_p95':float(np.percentile(np.abs(delta),95)),'max_ratio_edge_cm_before_after':[float(l0[worst]),float(l1[worst])],'max_ratio_edge_bones':[str(dom[i]) for i in ed[worst]],'max_length_increase_cm':float(delta.max())}
H0=measure(X0);H1=measure(X);H2=measure(DQ); out={'scope':'Retained failure only; no new pose or candidate. Exact original wheel, exact weights, exact saved bone transforms; diagnostic interpolation counterfactual at the identical joints. Proximal-vector dot compares only nearest surface direction, not complete valid wrapping trajectory.','lbs_reconstruction_error_cm':error,'rig':rig,'finger_gaps_and_directions':groups,'initial':H0,'saved_lbs':H1,'fixed_pose_dq_counterfactual':H2,'seconds':round(time.monotonic()-start,3)};(t/'retained-failure-causality.json').write_text(json.dumps(out,indent=2),encoding='utf8');print(json.dumps({k:v for k,v in out.items() if k!='rig'},indent=1)); print('rig max deform scale deviation',max(max(abs(a['pose_scale_min']-1),abs(a['pose_scale_max']-1))for a in rig),'max finger local joint shift cm',max(a['local_joint_translation_error_cm']for a in rig if a['name']!='hand_R'))
