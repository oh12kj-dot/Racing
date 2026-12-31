"""Revuelto minimal higher L hold within source arm reach, exact independent geometry."""
from road_revuelto_higher_clock_reach_fit import *
from road_palm_pivot_constraints import palm_pivot,Rotation
from road_final_contact_constraints import make_digit_contact
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[15];_,parts=load_export(fresh/'cockpit.txt.fit-export.15.bin');wheel=(parts[7]-f['wheel'])@rot_y(14.);S=Solver(m,wheel);old=json.loads((rf/'exact-glove-v17-revuelto-contact-resolved.json').read_text());H=np.array([-9.,-37.,38.35]);C=np.array([18.,-37.,75.]);s='L';seed=unpack(old['hands'][s]);tries=[];best=None;start=time.monotonic()
 for off in (5.,7.5):
  x,d=clock_map(seed,wheel,wheel,s,off);arm=arm_screen(m,x,s,H,C,30.);info=dict(offset=off,arm=arm)
  if not arm['pass_bounds']:tries.append(info);print(off,'arm reject',arm['worst_elbow_deg'],flush=True);continue
  r=S.stats(x,s);sc=S.score(r);print(off,'start',sc,arm['worst_elbow_deg'],flush=True)
  if sc!=(0,0,0):
   SL=Solver(m,wheel@M);trial,adj=tune(SL,reflect(x),min(start+40,time.monotonic()+12));x=reflect(trial[1]);r=S.stats(x,s);arm=arm_screen(m,x,s,H,C,30.);sc=S.score(r);info.update(tuning=adj)
  if sc[0]==0 and arm['pass_bounds'] and sc[1]:
   # Contact-directed actual nearest target for only the missing digits.
   for lab in ('little','middle'):
    if r['contacts'][lab]['near_le_0_3']:continue
    a,meta=make_digit_contact(S,x,s,lab,min(start+55,time.monotonic()+12));rr=S.stats(a,s);ss=S.score(rr);aa=arm_screen(m,a,s,H,C,30.)
    info.setdefault('digit_finish',[]).append(dict(digit=lab,score=ss,meta=meta,arm=aa['pass_bounds']))
    if ss<sc and aa['pass_bounds']:x,r,sc,arm=a,rr,ss,aa
  info.update(score=sc,final_arm=arm,contacts=r['contacts']);tries.append(info);print(off,'final',sc,arm['worst_elbow_deg'],flush=True)
  if arm['pass_bounds'] and sc==(0,0,0):best=x,r,info;break
 row=dict(family='Revuelto',family_id=15,geometric_pass=bool(best),hands=dict(old['hands']),attempts=tries,limitations='L exact regrip and arm bounds at signed ±30/body corner only, R original source neutral unchanged; whole-body signed cross proof required.')
 if best:row['hands']['L']=best[1];(rf/'exact-glove-v17-revuelto-minimal-higher-left.json').write_text(json.dumps(row,indent=2))
 (rf/'exact-revuelto-minimal-higher-left-screen.json').write_text(json.dumps(row,indent=2))
if __name__=='__main__':main()