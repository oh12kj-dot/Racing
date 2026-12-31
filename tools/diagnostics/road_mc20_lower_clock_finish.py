"""Final MC20 right reach-compatible grip from nearby verified 296 lower station.
Same source anatomical hand; exact actual MC20 section alignment, bounded local
contact finish; prefer physically moderate lower clock stations.
"""
from road_lower_clock_reach_fit import *
from road_final_contact_constraints import make_digit_contact

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-mc20-pad.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);H=np.array([-9.,-37.,40.35]);centre=[21,-37,77];peak=.14686*255;_,parts=load_export(wp/'cockpit.txt.fit-export.12.bin');wheel=(parts[7]-fits[12]['wheel'])@Q;S=Solver(m,wheel);_,parts0=load_export(wp/'cockpit.txt.fit-export.13.bin');source=(parts0[7]-fits[13]['wheel'])@Q;old=json.loads((wp/'exact-road-lower-clock-reach-v17.json').read_text())['results'][0];hands=dict(old['hands']);s='R';seed=unpack(hands[s]);best=(S.score(hands[s]),seed,hands[s],{'source':'MC20 +50'});refs=unpack(json.loads((wp/'exact-glove-v17-296gtb-lower-clock-reach.json').read_text())['hands'][s]);details=[];pool=[];start=time.monotonic()
 for offset in (0.,-5.,-10.,5.):
  x,delta=clock_map(refs,source,wheel,s,offset);arm=arm_screen(m,x,s,H,centre,peak)
  if not arm['pass_bounds']:continue
  rec=S.stats(x,s);sc=S.score(rec);row=dict(source='296 lower-clock',clock_delta_deg=offset,section_delta_cm=delta.tolist(),arm=arm,score=sc);pool.append((sc,x,rec,row));details.append(row);print('candidate',offset,sc,arm['worst_elbow_deg'],flush=True)
  if sc==(0,0,0):best=sc,x,rec,row;break
 if best[0]!=(0,0,0):
  pool.sort(key=lambda x:(x[0][0]+3*x[0][1],x[0][2]));
  for sc,x,rec,row in pool[:2]:
   trial,adj=tune(S,x,min(start+35,time.monotonic()+12));x=trial[1];rec=S.stats(x,s);score=S.score(rec);arm=arm_screen(m,x,s,H,centre,peak);row=dict(row,final_arm=arm,adjustments=adj,final_score=score);details.append(row);print('after tune',row['clock_delta_deg'],score,flush=True)
   if arm['pass_bounds'] and score<best[0]:best=score,x,rec,row
   if best[0]==(0,0,0):break
 if best[0]!=(0,0,0):
  # Exact contact target for any remaining missing digit on chosen station.
  for lab in ('little','index','middle','ring','thumb'):
   if best[2]['contacts'][lab]['near_le_0_3'] or time.monotonic()>start+40:continue
   x,meta=make_digit_contact(S,best[1],s,lab,start+40);rec=S.stats(x,s);score=S.score(rec);details.append(dict(contact_directed=meta,score=score));print('contact finish',lab,score,flush=True)
   if score<best[0]:best=score,x,rec,best[3]
 hands[s]=best[2];arm=arm_screen(m,best[1],s,H,centre,peak);ok=all(S.score(h)==(0,0,0) for h in hands.values()) and arm['pass_bounds'];row=dict(family='MC20',family_id=12,geometric_pass=ok,hands=hands,details={'R':dict(best=best[3],arm=arm,attempts=details),'L':old['details']['L']},asset='driver-crest-v17-mc20-pad.glb',seconds=time.monotonic()-start,limitations='Static exact whole wheel hand skin only + source bounded arm; no forearm/body/runtime proof.')
 with (wp/'exact-mc20-lower-clock-finish-v17.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
 if ok:
  with (wp/'exact-glove-v17-mc20-lower-clock-reach.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
 print('FINAL',ok,best[0],arm['worst_elbow_deg'],arm['worst_wrist_deg'],row['seconds'],flush=True)
if __name__=='__main__':main()