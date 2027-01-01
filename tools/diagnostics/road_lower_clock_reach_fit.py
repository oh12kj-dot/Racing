"""MC20/296GTB alternate fixed grip station under actual peak steering.
Reproduce neutral source arm scoring, check both peak signs and bounded body
lean. Only anatomically feasible exact hand grip candidates are refined.
No steering cap, wheel shape, body size or joint-length change.
"""
from road_adjacent_clock_grip import *
from road_knee_clearance import parse_pose

def arm_screen(m,p,s,H,centre,peak):
 rest=m.rest;sign=-1 if s=='R' else 1;seat=rot_y(-25.);pivot=seat@rest['spine_lower'];U=unit(rest['finger_2_1_'+s]-rest['hand_'+s]);D,V=p['hand_'+s];cases=[]
 for roll in (0.,-peak*.5,peak*.5,-peak,peak):
  WQ=rot_y(14.)@axis_rot([1.,0.,0.],-roll);W=np.array(centre)+WQ@V;PD=WQ@D;axis=PD@U
  # Neutral and the full authored ±1.8° load pitch/roll bounds. Peak signs
  # checked independently because fallback log omits actual wheel quaternion.
  for pp,rr in ((0.,0.),(-1.8,-1.8),(-1.8,1.8),(1.8,-1.8),(1.8,1.8)):
   body=(rot_y(-pp)@axis_rot([1.,0.,0.],-rr))@seat;upper=lambda P:H+pivot+body@(P-rest['spine_lower']);cl=upper(rest['clavicle_'+s]);sh=upper(rest['upperarm_'+s]);best=None
   for pro in (0.,5.):
    shoulder=cl+axis_rot(body@np.array([0.,0.,1.]),-sign*pro)@(sh-cl)
    for pole in (-.45,-.20,.12):
     sol=bounded_chain(shoulder,W,np.array([-.42,sign*pole,-1.]),33.9,27.2)
     if sol is None:continue
     root,el,err=sol[1:];wr=angle(W-root,axis);score=wr+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6
     if best is None or score<best[0]:best=(score,el,wr,err,pro,pole)
   if best is None:continue
   cases.append(dict(wheel_roll_deg=roll,body_pitch_deg=pp,body_roll_deg=rr,elbow_deg=best[1],wrist_deg=best[2],root_error_cm=best[3],pro_deg=best[4],pole=best[5]))
 exact=[r for r in cases if r['body_pitch_deg']==r['body_roll_deg']==0.];maximum=lambda rows,k:max(r[k] for r in rows)
 worst=(maximum(cases,'elbow_deg'),maximum(cases,'wrist_deg'),maximum(cases,'root_error_cm'));nominal=(maximum(exact,'elbow_deg'),maximum(exact,'wrist_deg'),maximum(exact,'root_error_cm'));ok=worst[0]<=150 and worst[1]<=60 and worst[2]<=2 and all(r['elbow_deg']>=15 for r in cases);return dict(pass_bounds=ok,worst_elbow_deg=worst[0],worst_wrist_deg=worst[1],worst_root_error_cm=worst[2],nominal_elbow_deg=nominal[0],nominal_wrist_deg=nominal[1],cases=cases)

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--seconds',type=float,default=150);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');H=np.array([-9.,-37.,40.35]);Q=rot_y(14.);start=time.monotonic();out=[]
 for id,fn,asset,centre,peak,log in [(12,'exact-glove-v17-mc20-pad.json','driver-crest-v17-mc20-pad.glb',[21,-37,77],.14686*255,'runtime-road-mc20-gr86-final-samples/cockpit.txt.mc20-neutral'),(13,'exact-glove-v17-296gtb-clock-grip.json','driver-crest-v17-anatomical.glb',[22,-37,72.5],.11875*255,'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral')]:
  m=load_v15(p/asset,None);_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheel=(parts[7]-fits[id]['wheel'])@Q;S=Solver(m,wheel);src=json.loads((wp/fn).read_text());hands={};details={}
  for side in ('R','L'):
   seed=unpack(src['hands'][side]);base=arm_screen(m,seed,side,H,centre,peak);print(NAMES[id],side,'current nominal/worst',base['nominal_elbow_deg'],base['worst_elbow_deg'],flush=True);options=[];feasible=[];sign=1 if side=='R' else -1
   for offset in [0.,sign*10,sign*20,sign*30,sign*40,sign*50,sign*-10,sign*-20]:
    x,delta=clock_map(seed,wheel,wheel,side,offset);arm=arm_screen(m,x,side,H,centre,peak);options.append(dict(clock_offset_deg=offset,section_delta_cm=delta.tolist(),arm=arm));
    if arm['pass_bounds']:
     rec=S.stats(x,side);score=S.score(rec);info=dict(clock_offset_deg=offset,section_delta_cm=delta.tolist(),arm=arm,score=score);feasible.append((score,x,rec,info));print(NAMES[id],side,offset,'arm',arm['worst_elbow_deg'],arm['worst_wrist_deg'],'geometry',score,flush=True)
   if not feasible:
    hands[side]=S.stats(seed,side);details[side]=dict(status='NO ARM-FEASIBLE STATION',base=base,options=options);continue
   feasible.sort(key=lambda x:(x[0][0]+3*x[0][1],x[0][2],x[3]['arm']['worst_elbow_deg']));best=feasible[0];SS=S if side=='R' else Solver(m,wheel@M);deadline=min(start+a.seconds,time.monotonic()+30);refinements=[]
   for score,x,rec,info in feasible[:2]:
    if best[0]==(0,0,0) or time.monotonic()>deadline:break
    trial,adjust=tune(SS,reflect(x) if side=='L' else x,min(deadline,time.monotonic()+15));x=reflect(trial[1]) if side=='L' else trial[1];rec=S.stats(x,side);score=S.score(rec);arm=arm_screen(m,x,side,H,centre,peak);info=dict(info,final_score=score,adjustments=adjust,final_arm=arm);refinements.append(info)
    if arm['pass_bounds'] and score<best[0]:best=score,x,rec,info
   hands[side]=best[2];details[side]=dict(status='PASS' if best[0]==(0,0,0) else 'no exact grip',base=base,options=options,best=best[3],refinements=refinements);print(NAMES[id],side,'FINAL',best[0],details[side]['status'],flush=True)
  ok=all(details[s]['status']=='PASS' and S.score(hands[s])==(0,0,0) for s in ('R','L'));row=dict(family=NAMES[id],family_id=id,geometric_pass=ok,hands=hands,details=details,asset=asset,peak_roll_deg=peak,actual_neutral_report=log,limitations='Exact static hand only and source arm solve at neutral and both signed peak/half-peak, body lean bounds. No forearm/cabin/visual/regrip transition runtime claim.');out.append(row)
  if ok:
   with (wp/f'exact-glove-v17-{NAMES[id].lower()}-lower-clock-reach.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start),f,indent=2)
if __name__=='__main__':main()