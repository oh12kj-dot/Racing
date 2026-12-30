"""Cayman real-source ergonomic steering station, one analytic tilt/rake
root. Fixed 178cm V21, actual shaft root, existing rim shape and actual H
needed for head. No wheel geometry alteration except rigid center/tilt."""
from gt3_v21_absolute_seat_lower_screen import *
from scipy.optimize import brentq
from road_cross_section_transfer import unpack
def station():
 name='cayman';P,geo,meta,Q,W,local,log=read_road_neutral(name);rec=next(x for x in json.loads((p/'v21-absolute-seat-lower-source-root-proof.json').read_text())if x['name']==name);H=np.asarray(rec['H']);N,B=base_angles(P,25.,H);root=np.array([33.,-37.,72.]);a=unit(root-W);top=section(local,np.pi/2.)[0]
 profile=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];localj={s:unpack(profile[s])for s in 'RL'};u0={s:localj[s]['hand_'+s][1]for s in 'RL'}
 def inter(delta):
  A=rot_y(delta)@Q;cons=[]
  for s in 'RL':
   d=W+A@u0[s]-N['upperarm_'+s][1];v=W+A@top-N['upperarm_'+s][1];rng=joint_shift_interval(d,a,dist_elbow(95.),dist_elbow(120.));topt=shift_to_distance(v,a,60.5);cons.append((rng,topt))
  lo=max(k[0][0]for k in cons);hi=min(min(k[0][1],k[1])for k in cons);return lo,hi,A
 base=inter(0.);ends={d:inter(d)[1]-inter(d)[0]for d in (-5.,5.)};print('tilt bracket',base[:2],ends,flush=True)
 roots=[]
 for d,f in ends.items():
  if f>=0:
   z=brentq(lambda q:inter(q)[1]-inter(q)[0],min(0.,d),max(0.,d));roots.append(z)
 if not roots:raise ValueError('No physical small independent wheel rake solution')
 # Choose closest adjustment with 0.1° margin toward feasible side.
 delta=min(roots,key=abs)+np.sign(min(roots,key=abs))*.1;lo,hi,A=inter(delta);assert lo<=hi
 dx=lo+.2*(hi-lo);newW=W+dx*a
 proof=dict(H=H.tolist(),absolute_torso_deg=25.,source_W=W.tolist(),root=root.tolist(),source_column_axis=a.tolist(),source_shaft_length_cm=float(np.linalg.norm(root-W)),delta_axial_cm=dx,delta_rake_deg=float(delta),new_W=newW.tolist(),new_Q=A.tolist(),new_shaft_length_cm=float(np.linalg.norm(root-newW)),reachable_shift_interval=[lo,hi],upper_rim_criterion=60.5,neutral_elbow_criterion=[95,120],limitation='Analytic actual geometry, no OEM numerical adjustment claim. Independent tilt/reach supported by 982 manual. Shaft attachment/clearance/body/seat not yet tested.')
 (p/'v21-cayman-real-station-analytic-proof.json').write_text(json.dumps(proof,indent=2));print(proof,flush=True);return proof
if __name__=='__main__':station()

