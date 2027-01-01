from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from road_gr86_lower_package_root import read_actual
from scipy.spatial import cKDTree
import re
from road_knee_clearance import parse_pose
z=np.load(p/'gt3-v19-transplant-garment-candidate.npz');M=SkinModel(z['vertices'],z['triangles'],z['joints'],z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(z['triangles']),int));tag=z['tags']
D=p/'runtime-road-approx-eight-focused-physical';f=D/'cockpit.txt.skin-export-car-13-600';log=f.read_text();Q,P,err=parse_pose(log,r);B=P['clavicle_R'][0];C=P['clavicle_R'][1];base=r['clavicle_R'];H=(P['thigh_R'][1]+P['thigh_L'][1])/2.;P['pelvis']=(np.eye(3),H+r['pelvis'])
for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
known=np.sum(np.isin(np.array(m.names)[m.joints],list(P))*m.weights,axis=1)>.999999;mask=np.all(known[m.triangles],axis=1)&(np.arange(len(m.triangles))<25000)
old=deform_skin(m,P)[m.triangles[mask]];r0=m.vertices[m.triangles[mask]];new=deform_skin(M,P)[M.triangles];r1=M.vertices[M.triangles];e=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2)
aa=e(r0);bb=e(old);cc=e(r1);dd=e(new);R=np.divide(bb,aa,out=np.zeros_like(bb),where=aa>.3);S=np.divide(dd,cc,out=np.zeros_like(dd),where=cc>.3);upper=~np.isin(tag,['lower','stitch']);idx=np.flatnonzero(mask);worst=int(np.argmax(R.max(1)));native=read_actual(Path(str(f)+'.bin'))[20];tree=cKDTree(native.mean(1));near=tree.query(old[worst].mean(0),k=8)[1];best=None
for j in near:
 d=np.linalg.norm(old[worst][:,None]-native[j][None],axis=2);perm=np.argmin(d,axis=1)
 if len(set(perm))!=3:continue
 er=float(d[np.arange(3),perm].max())
 if best is None or er<best[0]:best=(er,int(j),float(e(native[j:j+1]).max()))
out=dict(frame=600,source_worst_face=int(idx[worst]),source_rest_edges=aa[worst].tolist(),reconstructed_edges=bb[worst].tolist(),actual_match=best,old_max_ratio=float(R.max()),old_edges_over4=int(np.sum(R>4.)),new_upper_max_ratio=float(S[upper].max()),new_upper_edges_over4=int(np.sum(S[upper]>4.)),new_full_max_ratio=float(S.max()),new_full_edges_over4=int(np.sum(S>4.)),limitation='Actual Cayman raw skin validates old source; V19 same physical pose offline, new model not native rendered.')
(p/'cayman-v19-frame600-strain-proof.json').write_text(json.dumps(out,indent=2));print(out,flush=True)
