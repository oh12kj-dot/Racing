"""Native AX26 moving blades vs reconstructed source; exact contact and mount classification."""
from formula_ax26_adult_candidate import loft,rod
from formula_ax26_turn33_interpolation import *
from road_rim_batch_fit import Solver
import road_v2_geometry as geom
from scipy.spatial import cKDTree
import hashlib
def match(a,b):
 # Triangles may differ by winding and order; match centroids then vertices.
 ix=cKDTree(b.mean(1)).query(a.mean(1))[1];sel=b[ix]
 d=np.linalg.norm(a[:,:,None,:]-sel[:,None,:,:],axis=-1);return d.min(2).max(1),ix
def main():
 geom.PARTS.update(paddle_R=12,paddle_L=13)
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');sample=samples_from(p/'formula-ax26-turn33-pose-samples.json');W=np.array([44,0,56.8]);Q=rot_y(-9.);root=p/'runtime-formula-paddle-native';files=[root/f'formula-paddle-fit-export.{j}.bin'for j in(22,23)];_,parts=load_export(files[0]);_,other=load_export(files[1]);wheel=(parts[7]-W)@Q;S=Solver(m,wheel);prev=geom.load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin')[1];result=dict(native_sha256={f.name:hashlib.sha256(f.read_bytes()).hexdigest()for f in files},slots_wheel_blades_equal={str(k):bool(np.array_equal(parts[k],other[k]))for k in(7,12,13)},wheel_same_prior=bool(np.array_equal(parts[7],prev[7])),sides={})
 for s,sg,k in [('R',-1,12),('L',1,13)]:
  P=np.array([2.5,7*sg,2.09]);blade=(parts[k]-W)@Q;plate=loft([(-.28,1.84,-1.6,1.55,2.83*sg),(-.09,2.34,-1.97,2.06,3.04*sg),(.28,2.28,-1.81,2.01,3.04*sg)],.45,14);stem=rod([0,0,0],[0,2.69*sg,0],.79,12,.75);recon=np.concatenate([plate,stem])+P;d,ix=match(blade,recon);d2,_=match(recon,blade)
  pivot=rod([1.51,5.8*sg,1.5],[2.45,7*sg,2.05],.96,13,1.);delta,_=match(wheel,pivot);pid=np.flatnonzero(delta<1e-4);row=dict(native_faces=len(blade),recon_faces=len(recon),max_native_recon_delta_cm=float(d.max()),max_recon_native_delta_cm=float(d2.max()),matched_within_1e_4cm=int(sum(d<1e-4)),canonical_native_local_sha256=hashlib.sha256(np.asarray(blade,dtype='<f4').tobytes()).hexdigest(),wheel_pivot_faces=len(pid),arc=[],hand=[])
  for phase in(0,.25,.5,.75,1.):
   r=axis_rot([0,0,1],sg*10.6*phase);b=(blade-P)@r.T+P;pairs=S.hash.intersection_pairs(b);m0=np.isin(pairs[:,1],pid);stem0=ix[pairs[:,0]]>=len(plate);rec=dict(phase=phase,wheel_total=len(pairs),exact_authored_pivot_rod=int(sum(m0)),other_wheel=int(sum(~m0)),blade_plate=int(sum(~stem0)),blade_stem=int(sum(stem0)),plate_to_nonpivot=int(sum(~stem0&~m0)),stem_to_nonpivot=int(sum(stem0&~m0)),nonpivot_wheel_face_ids=np.unique(pairs[~m0,1]).tolist())
   if any(~m0):rec['other_wheel_intersected_face_bounds_cm']=[wheel[pairs[~m0,1]].min((0,1)).tolist(),wheel[pairs[~m0,1]].max((0,1)).tolist()]
   rec['main_wheel_body_loft_pairs']=int(sum((pairs[:,1]<256)&~m0));rec['unclassified_nonpivot_pairs']=int(sum((pairs[:,1]>=256)&~m0));row['arc'].append(rec)
  for angle in(-33,0,33):
   r=Q@axis_rot([1,0,0],angle);pose={n:(r.T@R,r.T@(v-W))for n,(R,v)in sample[angle].items()if n in sum(S.groups[s].values(),[])};ids,ii=S.full[s];tri=skin_subset(m,ids,pose)[ii]
   for phase in(0,1):
    b=(blade-P)@axis_rot([0,0,1],sg*10.6*phase).T+P;bg=TriangleHash(b,2.);p0=bg.intersection_pairs(tri);row['hand'].append(dict(angle=angle,phase=phase,blade_hand=len(p0),blade_plate=int(sum(ix[p0[:,1]]<len(plate))),blade_stem=int(sum(ix[p0[:,1]]>=len(plate))),digits={lab:len(bg.intersection_pairs(S.mesh(pose,s,lab)))for lab in('palm','thumb','index','middle','ring','little')}))
  row['main_wheel_body_loft_source']='FormulaAx26Body.h SteeringWheel first FMesh Loft: four sections, 32 sides, 2*32*3+2*32=256 triangles';result['sides'][s]=row;print(s,'matched',row['matched_within_1e_4cm'],row['max_native_recon_delta_cm'],'pivot faces',row['wheel_pivot_faces'],'arc',[(q['phase'],q['wheel_total'],q['exact_authored_pivot_rod'],q['plate_to_nonpivot'],q['stem_to_nonpivot'])for q in row['arc']],'hand',[(q['angle'],q['phase'],q['blade_hand'])for q in row['hand']],flush=True)
 (p/'formula-ax26-native-paddle-exact-audit.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()