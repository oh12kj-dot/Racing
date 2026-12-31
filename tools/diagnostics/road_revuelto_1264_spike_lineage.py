from gt3_style1_4_grounded_package import *
from road_knee_clearance import parse_pose
from road_gr86_lower_package_root import read_actual
from scipy.spatial import cKDTree
root=p/'runtime-road-approx-seven-focused-physical';out=[]
for frame in (1264,1266):
 name=f'cockpit.txt.car-23-{frame}'if frame==1264 else f'cockpit.txt.skin-export-car-23-{frame}';log=(root/name).read_text();Q,P,err=parse_pose(log,r);H=np.array([-9.,-37.,38.35])
 B=P['clavicle_L'][0];C=P['clavicle_L'][1];base=r['clavicle_L'];P['pelvis']=(np.eye(3),H+r['pelvis'])
 for b in ('spine_lower','spine_upper','chest'):P[b]=(B,C+B@(r[b]-base))
 known=np.sum(np.isin(np.array(m.names)[m.joints],list(P))*m.weights,axis=1)>.999999;valid=np.all(known[m.triangles],axis=1);idx=np.flatnonzero(valid);v=deform_skin(m,P);T=v[m.triangles[idx]];rest=m.vertices[m.triangles[idx]]
 e0=np.linalg.norm(rest-np.roll(rest,1,axis=1),axis=2);e1=np.linalg.norm(T-np.roll(T,1,axis=1),axis=2);ratio=np.divide(e1,e0,out=np.zeros_like(e1),where=e0>.3);take=np.argsort(ratio.max(1))[-20:][::-1];report=[]
 if frame==1266:
  actual=read_actual(root/(name+'.bin'))[20];tree=cKDTree(actual.mean(1))
 for k in take:
  i=idx[k];t=T[k];source=rest[k];rr=dict(face=int(i),ratio=float(ratio[k].max()),rest_edges=e0[k].tolist(),posed_edges=e1[k].tolist(),rest_bounds=[source.min(0).tolist(),source.max(0).tolist()],posed_bounds=[t.min(0).tolist(),t.max(0).tolist()],weights=[[[m.names[j],round(float(w),4)]for j,w in zip(m.joints[a],m.weights[a])if w>1e-6]for a in m.triangles[i]])
  if frame==1266:
   dist,j=tree.query(t.mean(0),k=8);best=None
   for k2 in np.atleast_1d(j):
    d=np.linalg.norm(t[:,None]-actual[k2][None],axis=2);perm=np.argmin(d,axis=1)
    if len(set(perm))!=3:continue
    e=float(d[np.arange(3),perm].max())
    if best is None or e<best[0]:best=(e,int(k2),float(np.linalg.norm(actual[k2]-np.roll(actual[k2],1,axis=0),axis=1).max()))
   rr['actual_adjacent_skin_match']=best
  report.append(rr)
 rec=dict(frame=frame,reference_error=err,valid_source_faces=len(idx),maximum_ratio=float(ratio.max()),edges_over_4x=int(np.sum(ratio>4.)),spikes=report,limitation='1264 screenshot pose reconstructed from logged precise arm/torso transform, 1266 adjacent complete native exact skin used to verify source geometry mapping. Not exact 1264 triangle dump.')
 out.append(rec);print(frame,'max ratio',rec['maximum_ratio'],'edges over4',rec['edges_over_4x'],'top',report[:3],flush=True)
(p/'revuelto-frame1264-chest-spike-lineage.json').write_text(json.dumps(out,indent=2))
