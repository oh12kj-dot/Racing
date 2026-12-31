"""Actual-rim adjacent clock-position grasp retry (final MC20/296GTB).
Rigid anatomical pose is rotated 5/10/15 degrees about steering axle and
mapped to the measured target section. Independent actual side validation;
contact-directed local FK only for the selected neighbouring station.
"""
from road_palm_pivot_constraints import *

def clock_map(p,source,target,s,d):
    rot=axis_rot([1.,0.,0.],d);anchor=p['finger_2_1_'+s][1];theta=np.arctan2(anchor[2],anchor[1]);a0=section(source,theta);a1=section(target,theta+np.radians(d));delta=np.zeros(3) if a0 is None or a1 is None else a1[0]-rot@a0[0];
    return {n:(rot@R,rot@q+delta) for n,(R,q) in p.items()},delta

def run():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--seconds',type=float,default=110);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);old=json.loads((wp/'exact-palm-pivot-constraints-v17.json').read_text())['results'];start=time.monotonic();out=[]
 for row in old:
  if row['geometric_pass']:continue
  id=row['family_id'];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheel=(parts[7]-fits[id]['wheel'])@Q;S=Solver(m,wheel);hands=dict(row['hands']);s=next(s for s,h in hands.items() if S.score(h)!=(0,0,0));opp='R' if s=='L' else 'L';p0=unpack(hands[s]);other=reflect(unpack(hands[opp]));best=(S.score(hands[s]),p0,hands[s],{'source':'prior'});options=[];pool=[];deadline=min(start+a.seconds,time.monotonic()+a.seconds/2)
  for name,seed,source in [('same_side',p0,wheel),('opposite_calibrated',other,wheel@M)]:
   for offset in (-5,5,-10,10,-15,15):
    x,delta=clock_map(seed,source,wheel,s,offset);r=S.stats(x,s);sc=S.score(r);info=dict(source=name,clock_offset_deg=offset,section_delta_cm=delta.tolist(),score=sc);options.append(info);pool.append((sc,x,r,info));print(row['family'],s,info,flush=True)
    if sc<best[0]:best=sc,x,r,info
    if sc==(0,0,0):break
   if best[0]==(0,0,0):break
  # Select two closest actual geometric stations. A clock change must improve
  # the distinct palm constraint; don't continue at the old station.
  if best[0]!=(0,0,0):
   pool.sort(key=lambda v:(v[0][0]+3*v[0][1],v[0][2],v[0][0]));candidates=pool[:2]
   for sc,x,r,info in candidates:
    if time.monotonic()>deadline:break
    # Solve independent side on its actual reflected geometry when L.
    SS=Solver(m,wheel@M) if s=='L' else S;x=reflect(x) if s=='L' else x
    trial,adjust=tune(SS,x,min(deadline,time.monotonic()+17));x=reflect(trial[1]) if s=='L' else trial[1];rec=S.stats(x,s);score=S.score(rec);info=dict(info,adjustments=adjust,final_score=score);options.append(info)
    if score<best[0]:best=score,x,rec,info
    if score==(0,0,0):break
  hands[s]=best[2];ok=all(S.score(h)==(0,0,0) for h in hands.values());new=dict(family=row['family'],family_id=id,geometric_pass=ok,hands=hands,options=options,chosen=best[3]);out.append(new);print(row['family'],'FINAL',s,best[0],best[3],flush=True)
  if ok:
   with (a.out.parent/f'exact-glove-v17-{row["family"].lower()}-clock-grip.json').open('x',encoding='utf8') as f:json.dump(new,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Exact static hand skin only, no arm, cabin, wrist pose or runtime pass.'),f,indent=2)
if __name__=='__main__':run()