"""Contact-directed ZR1 alternate grip palm/FK closure, independent each side."""
from road_palm_pivot_constraints import *
from road_zr1_lower_clock_reach_fit import arm_screen
from road_palm_constrained_fit import correct_palm
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');S=Solver(m,(parts[7]-f['wheel'])@rot_y(14.));old=json.loads((rf/'exact-zr1-lower-clock-reach-v17.json').read_text())['results'][0];H=np.array([-22.,-35.,42.85]);hands={};details={};start=time.monotonic()
 for s in ('R','L'):
  seed=unpack(old['hands'][s]);best=(S.score(old['hands'][s]),seed,old['hands'][s],None);attempt=[];pool=[];deadline=min(start+110,time.monotonic()+52)
  pivot=np.mean([seed[S.groups[s][g][0]][1] for g in GROUPS[1:5]],axis=0);idx,gap,target=closest_vertex(S,seed,s,'palm');v=skin_subset(m,[idx],seed)[0];dir=unit(target-v)
  for wanted in (.20,.26):
   desired=target-dir*wanted
   def residual(q):return np.r_[pivot+Rotation.from_rotvec(q[3:]).apply(v-pivot)+q[:3]-desired,.15*q[:3],.3*q[3:]]
   fit=least_squares(residual,np.zeros(6),bounds=([-0.6]*3+[-np.radians(15)]*3,[0.6]*3+[np.radians(15)]*3),max_nfev=40);q=fit.x
   for retain in (1.,.75,.5):
    x,met=palm_pivot(S,seed,s,pivot,Rotation.from_rotvec(q[3:]).as_matrix(),q[:3],retain)
    if x is None:continue
    rec=S.stats(x,s);arm=arm_screen(m,x,s,H,f['wheel'],30.);sc=S.score(rec);info=dict(wanted=wanted,retain=retain,delta=q.tolist(),metrics=met,score=sc,arm_pass=arm['pass_bounds'],palm=rec['contacts']['palm']['min_gap_cm']);attempt.append(info);print(s,'pivot',sc,info['palm'],arm['pass_bounds'],flush=True)
    if arm['pass_bounds']:
     if rec['contacts']['palm']['near_le_0_3']:pool.append((sc,x,rec,info))
     if sc<best[0]:best=sc,x,rec,info
    if best[0]==(0,0,0):break
   if best[0]==(0,0,0):break
  if best[0]!=(0,0,0):
   for wanted in (.20,.26):
    for retain in (1.,.75,.5):
     x,met,d=correct_palm(S,seed,s,wanted,retain)
     if x is None:continue
     rec=S.stats(x,s);sc=S.score(rec);arm=arm_screen(m,x,s,H,f['wheel'],30.);info=dict(translation=d.tolist(),wanted=wanted,retain=retain,score=sc,metrics=met,arm_pass=arm['pass_bounds'],palm=rec['contacts']['palm']['min_gap_cm']);attempt.append(info);print(s,'translation',sc,info['palm'],arm['pass_bounds'],flush=True)
     if arm['pass_bounds']:
      if rec['contacts']['palm']['near_le_0_3']:pool.append((sc,x,rec,info))
      if sc<best[0]:best=sc,x,rec,info
     if best[0]==(0,0,0):break
    if best[0]==(0,0,0):break
  if best[0]!=(0,0,0):
   pool.sort(key=lambda r:(r[0][0]+3*r[0][1],r[0][2]))
   for sc,x,rec,info in pool[:2]:
    if time.monotonic()>deadline:break
    # Refine only the verified missing digit, preserving corrected palm.
    for lab in ('middle','index','ring','little','thumb'):
     if rec['contacts'][lab]['near_le_0_3']:continue
     x,meta=make_digit_contact(S,x,s,lab,min(deadline,time.monotonic()+10));rec=S.stats(x,s);arm=arm_screen(m,x,s,H,f['wheel'],30.);sc=S.score(rec);attempt.append(dict(digit=lab,score=sc,arm_pass=arm['pass_bounds'],details=meta))
     if arm['pass_bounds'] and sc<best[0]:best=sc,x,rec,info
     if sc==(0,0,0):break
    if best[0]==(0,0,0):break
  hands[s]=best[2];details[s]=dict(attempts=attempt,arm=arm_screen(m,best[1],s,H,f['wheel'],30.),choice=best[3]);print(s,'FINAL',best[0],flush=True)
 # Anatomically reflect only the proven R solution, then independently
 # evaluate against actual L geometry; no inferred mirror pass.
 if S.score(hands['R'])==(0,0,0) and S.score(hands['L'])!=(0,0,0):
  x=reflect(unpack(hands['R']));r=S.stats(x,'L');a=arm_screen(m,x,'L',H,f['wheel'],30.)
  details['L']['mirrored_verified_right']={'arm':a,'score':S.score(r)}
  if S.score(r)==(0,0,0) and a['pass_bounds']:hands['L']=r;details['L']['arm']=a
 ok=all(S.score(h)==(0,0,0) for h in hands.values()) and all(d['arm']['pass_bounds'] for d in details.values());r=dict(family='ZR1',family_id=9,geometric_pass=ok,hands=hands,details=details,seconds=time.monotonic()-start,limitations='Static actual wheel and anatomical hand only, source arm limits at signed30 and load corners; no whole-body/seat/runtime.')
 (rf/'exact-zr1-lower-clock-palm-finish-v17.json').write_text(json.dumps(r,indent=2))
 if ok:(rf/'exact-glove-v17-zr1-lower-clock-reach.json').write_text(json.dumps(r,indent=2))
 print('FINAL',ok,r['seconds'],flush=True)
if __name__=='__main__':main()