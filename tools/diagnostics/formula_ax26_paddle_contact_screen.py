"""AX26 separate authored paddle proof, native RFIT wheel & V17 actual turn table.
Verify original moving blade, then one thin upper-index offset plate mounted
on the existing pivot. No runtime or source geometry change.
"""
from formula_ax26_adult_candidate import loft,rod
from formula_ax26_turn33_interpolation import *
from road_rim_batch_fit import Solver
from road_final_contact_constraints import digit_pose,closest_surface
from scipy.optimize import least_squares

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');a=samples_from(p/'formula-ax26-turn33-pose-samples.json');W=np.array([44,0,56.8]);Q=rot_y(-9);_,parts=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin');wheel=(parts[7]-W)@Q;S=Solver(m,wheel);out={}
 for s,sg in [('R',-1),('L',1)]:
  P=np.array([2.5,7*sg,2.09]);old=np.concatenate([loft([(-.28,1.84,-1.6,1.55,2.83*sg),(-.09,2.34,-1.97,2.06,3.04*sg),(.28,2.28,-1.81,2.01,3.04*sg)],.45,14),rod([0,0,0],[0,2.69*sg,0],.79,12,.75)])
  # Source pivot stays fixed. An offset mounting arm would be required;
  # only plate tested until a contact-correct finger solution exists.
  x=1.6;z=.65;plate=loft([(x-.22,1.1,z-.7,z+.7,3.5*sg),(x,1.3,z-.85,z+.85,3.5*sg),(x+.22,1.1,z-.7,z+.7,3.5*sg)],.45,14)
  rows=[];i,j=S.full[s]
  for angle in (0,-33,33):
   r=Q@axis_rot([1,0,0],angle);pose={n:(r.T@R,r.T@(v-W))for n,(R,v)in a[angle].items() if n in sum(S.groups[s].values(),[])};mesh=skin_subset(m,i,pose)[j];old0=old+P;b0=plate+P;oldh=TriangleHash(old0,2.);bh=TriangleHash(b0,2.);row=dict(angle=angle,original_blade_hand=len(oldh.intersection_pairs(mesh)),original_blade_wheel=len(S.hash.intersection_pairs(old0)),original_index=len(oldh.intersection_pairs(S.mesh(pose,s,'index'))),original_middle=len(oldh.intersection_pairs(S.mesh(pose,s,'middle'))),original_wheel_intersection_ids=np.unique(S.hash.intersection_pairs(old0)[:,1]).tolist(),candidate_rest_hand=len(bh.intersection_pairs(mesh)),candidate_rest_wheel=len(S.hash.intersection_pairs(b0)),candidate_index_rest_gap=float(point_surface_dist(skin_subset(m,S.vid[s,'index'],pose),b0).min()))
   # End state must be on forward (+X) face to apply physical rearward pull.
   bf=plate@axis_rot([0,0,1],sg*10.6).T+P;normal=axis_rot([0,0,1],sg*10.6)@np.array([1.,0.,0.]);face=bf[np.all(np.abs((bf-P)@normal-(x+.22))<1e-5,axis=1)];goal=face.mean((0,1))+.15*normal;ids=S.vid[s,'index'];vv=skin_subset(m,ids,pose);rank=np.argsort(np.linalg.norm(vv-goal,axis=1));attempt=[];best=None
   for index in rank[:3]:
    vid=int(ids[index])
    def err(q):return np.r_[skin_subset(m,[vid],digit_pose(S,pose,s,'index',q))[0]-goal,.005*q]
    fit=least_squares(err,np.zeros(4),bounds=([-15,-28,-35,-30],[15,28,35,30]),max_nfev=32)
    pp=digit_pose(S,pose,s,'index',fit.x);m2=skin_subset(m,i,pp)[j];g=TriangleHash(bf,2.);stats=S.stats(pp,s);v=skin_subset(m,[vid],pp)[0];gap=float(point_surface_dist(v[None,:],face)[0]);forward=float((v-face.mean((0,1)))@normal);a0=dict(angles_deg=fit.x.tolist(),vertex=vid,full_blade_hand=len(g.intersection_pairs(m2)),full_blade_wheel=len(S.hash.intersection_pairs(bf)),full_hand_wheel=stats['wheel_crossings'],full_hand_self=sum(x['triangle_pairs']for x in stats['self'].values()),forward_face_gap=gap,forward_signed=forward,remaining_groups={lab:stats['contacts'][lab]['min_gap_cm']for lab in ('palm','little','ring','middle','thumb')})
    score=(a0['full_blade_hand']+a0['full_blade_wheel']+a0['full_hand_wheel']+a0['full_hand_self'],max(0,gap-.3)+max(0,-forward),sum(max(0,t-.3)for t in a0['remaining_groups'].values()));attempt.append(a0)
    if best is None or score<best[0]:best=score,a0
   row['attempts']=attempt;row['best_end']=best[1];row['end_score']=best[0];rows.append(row);print(s,angle,row['original_blade_hand'],row['candidate_rest_hand'],best[0],flush=True)
  out[s]=rows
 (p/'formula-ax26-paddle-contact-screen.json').write_text(json.dumps(dict(results=out,limitations='Source PaddleBlade Loft and Rod reconstructed exact vertex geometry. Native RFIT omits separate moving blades; candidate offset plate has no proven mount yet. End state only, no transition or runtime proof; no activation.'),indent=2))
if __name__=='__main__':main()