"""Formula vertical shaped handgrip calibration from exact adult Road grasps.
No GT3 reference transfer: rotate calibrated cylindrical contact station onto
actual Formula upright grip tangent and exact local ring centre. Refit only
measured missing groups; full authored RFIT wheel tested on actual both sides.
"""
from road_cross_section_transfer import *
from road_final_contact_constraints import make_digit_contact

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--seconds',type=float,default=160);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Qroad=rot_y(14.);D0=np.array([25.5,0,8]);w0=D0+np.array([34,0,56.8]);Q=rot_y(-9.);hip=D0+np.array([35.35,0,24.58]);R=rot_y(-45.);_,parts=load_export(p/'runtime-formula-fit-export-null/formula-fit-export.00.bin');wheel=(parts[7]-w0)@Q;S=Solver(m,wheel);files={0:'supra-refined-middle',1:'z-index-refined',2:'mustang-batch',3:'m2-batch',4:'cayman-batch',5:'r8-palm-constrained',6:'gt-r-palm-constrained',7:'civic-refined',8:'gr86-batch',9:'zr1-section-transfer',10:'camaro-palm-constrained',11:'db11-batch',13:'296gtb-clock-grip',14:'765lt-contact-resolved',15:'revuelto-contact-resolved',16:'charger-section-transfer'};refs={id:json.loads((wp/f'exact-glove-v17-{name}.json').read_text())['hands'] for id,name in files.items()};wheels={}
 for id in files:
  _,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheels[id]=(parts[7]-fits[id]['wheel'])@Qroad
 start=time.monotonic();hands={};details={}
 for side,sign in [('R',-1.),('L',1.)]:
  deadline=min(start+a.seconds,time.monotonic()+a.seconds/2);pool=[];trial_count=0;SS=S if side=='R' else Solver(m,wheel@M);hn='hand_'+side;refU=unit(m.rest['finger_2_1_'+side]-m.rest[hn]);cl=Q.T@(hip+R@m.rest['clavicle_'+side]-w0);sh=Q.T@(hip+R@m.rest['upperarm_'+side]-w0)
  def arm(pose):
   D,W=pose[hn];arms=[]
   for pro in (0,5):
    shoulder=cl+axis_rot([0,0,1],-sign*pro)@(sh-cl)
    for pole in (-.45,-.2,.12):
     sol=bounded_chain(shoulder,W,np.array([-.42,sign*pole,-1]),33.9,27.2)
     if sol and sol[2]<=145 and sol[3]<=.3:arms.append((angle(W-sol[1],D@refU),sol[2],sol[3]))
   return min(arms) if arms else None
  # Map station tangent to vertical, not a circular-wheel station guess.
  for id,ref in refs.items():
   seed=unpack(ref[side]);q=seed['finger_2_1_'+side][1];theta=np.arctan2(q[2],q[1]);source=section(wheels[id],theta)
   if source is None:continue
   C0,dim=source;target_angle=0 if sign>0 else np.pi;alpha=np.degrees(np.arctan2(np.sin(target_angle-theta),np.cos(target_angle-theta)));T=axis_rot([1.,0.,0.],alpha)
   for pitch,z in [(pitch,z) for pitch in (-30,-45,-20) for z in (0,-1.5,1.5)]:
    # Actual vertical side rods centered on x0,y±14,z between ±6.
    centre=np.array([0.,sign*14.,z]);P=rot_y(pitch)@T;x={n:(P@D,centre+P@(v-C0)) for n,(D,v) in seed.items()};ar=arm(x)
    if ar is None or ar[0]>45:continue
    rec=S.stats(x,side);score=S.score(rec);trial_count+=1;info=dict(source=NAMES[id],station_rotation_deg=alpha,palm_pitch_deg=pitch,centre_cm=centre.tolist(),source_section_cm=dim.tolist(),score=score,arm=ar);pool.append((score,x,rec,info));
    if score==(0,0,0):break
   if pool and pool[-1][0]==(0,0,0):break
   if time.monotonic()>deadline:break
  if not pool:raise RuntimeError('no feasible palm contact station')
  pool.sort(key=lambda v:(v[0][0]+3*v[0][1],v[0][2],v[0][0],v[3]['arm'][0]));print(side,'tested',trial_count,'top',[x[3] for x in pool[:4]],flush=True);best=min(pool,key=lambda x:x[0]);checks=[]
  for score,x,rec,info in pool[:3]:
   if best[0]==(0,0,0) or time.monotonic()>deadline:break
   q=reflect(x) if side=='L' else x;trial,adjust=tune(SS,q,min(deadline,time.monotonic()+15));x=reflect(trial[1]) if side=='L' else trial[1];rec=S.stats(x,side);score=S.score(rec);ar=arm(x);q=dict(info,adjustments=adjust,final_score=score,arm=ar);checks.append(q);print(side,'adjust',q,flush=True)
   if ar is not None and ar[0]<=45 and score<best[0]:best=score,x,rec,q
  hands[side]=best[2];details[side]=dict(tested=trial_count,best=best[3],checks=checks,top=[x[3] for x in pool[:4]]);print(side,'FINAL',best[0],best[3],flush=True)
 ok=all(S.score(h)==(0,0,0) for h in hands.values());out=dict(family='FormulaAX26',geometric_pass=ok,hands=hands,details=details,seconds=time.monotonic()-start,limitations='Exact neutral full authored wheel static hand skin only; approximate arm reach at source fit, no actual UE motion/cabin/seat proof.')
 with a.out.open('x',encoding='utf8') as f:json.dump(out,f,indent=2)
 print('FINAL',ok, 'seconds',out['seconds'],flush=True)
if __name__=='__main__':main()