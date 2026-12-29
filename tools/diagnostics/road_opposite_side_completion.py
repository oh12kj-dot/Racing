"""Complete one-sided passes by testing the calibrated opposite-side grip on
actual asymmetric wheel geometry; independently repair exact offending digit.
The mirrored candidate is not accepted unless full actual side geometry passes.
"""
from road_cross_section_transfer import *
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);old=json.loads((wp/'exact-cross-section-transfer-v17.json').read_text())['results'];start=time.monotonic();out=[]
 for row in old:
  if row['geometric_pass']:continue
  id=row['family_id'];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheel=(parts[7]-fits[id]['wheel'])@Q;S=Solver(m,wheel);hands=dict(row['hands']);ok=[s for s,h in hands.items() if S.score(h)==(0,0,0)]
  if len(ok)!=1:continue
  src=ok[0];side='L' if src=='R' else 'R';pose=reflect(unpack(hands[src]));rec=S.stats(pose,side);print(row['family'],side,'opposite direct',S.score(rec),flush=True);details={'opposite_side_score':S.score(rec)}
  if S.score(rec)!=(0,0,0):
   t=Solver(m,wheel@M) if side=='L' else S;x=reflect(pose) if side=='L' else pose;best,adjust=tune(t,x,min(start+38,time.monotonic()+9.));pose=reflect(best[1]) if side=='L' else best[1];rec=S.stats(pose,side);details['adjustments']=adjust
  if S.score(rec)<S.score(hands[side]):hands[side]=rec
  good=all(S.score(h)==(0,0,0) for h in hands.values());new=dict(family=row['family'],family_id=id,geometric_pass=good,hands=hands,details=details);out.append(new);print(row['family'],'actual both',{s:S.score(h) for s,h in hands.items()},flush=True)
  if good:
   with (a.out.parent/f'exact-glove-v17-{row["family"].lower()}-section-transfer.json').open('x',encoding='utf8') as f:json.dump(new,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Exact neutral actual side hand skin only; no arm/cabin/runtime pass.'),f,indent=2)
if __name__=='__main__':main()