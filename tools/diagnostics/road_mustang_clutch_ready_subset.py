"""Retain already proved Mustang supported poised clutch approach subset."""
from road_mustang_clutch_park import *
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;proof=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());prior=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());old=json.loads((p/'road-mustang-clutch-park-approach-proof.json').read_text());H=np.asarray(prior['pelvis']);poles={k:np.asarray(v) for k,v in prior['poles'].items()}
 approved=[q for q in old['poses'] if q['u']>=.6-1e-7];assert len(approved)==3 and approved[0]['clutch_gap']>.3 and all(not (q['hard']+q['fixed']+sum(q['wheel'])+q['upper']+q['other_leg_union']+sum(q['pedals'])+sum(q['seat'].values())) for q in approved)
 names=np.array(m.names)[m.joints];lower=['pelvis']+[a+'_'+s for s in ('R','L') for a in ('thigh','shin','foot')];mask=np.any(np.any((m.weights>0)&np.isin(names,lower),axis=1)[m.triangles],axis=1);ids,ix=np.unique(m.triangles[mask],return_inverse=True);ix=ix.reshape(-1,3);ps0={k:(np.eye(3),H+r[k]) for k in ('pelvis','spine_lower','spine_upper','chest','neck','head')}
 def leg(s,A):
  a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,angle0=chain(hip,A,poles[s],43.5,43.);return {a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],A-k),k),c:(np.eye(3),A)}
 ps0.update(leg('L',np.asarray(proof['samples']['1'][0]['ankle'])));skins=[]
 for q in approved:
  ps=dict(ps0);ps.update(leg('R',np.asarray(q['ankle'])));skins.append(skin_subset(m,ids,ps)[ix].astype(np.float32))
 np.save(p/'road-mustang-clutch-ready-mixed-skins.npy',np.asarray(skins))
 result=dict(park=approved[0]['ankle'],contact=approved[-1]['ankle'],park_face_gap_cm=approved[0]['clutch_gap'],heel_gap_cm=approved[0]['heel_gap'],poses=approved,source='Verified subset u=.6/.8/1 of road-mustang-clutch-park-approach-proof.json',runtime='visual clutch phase 0–.2 smoothstep translation from parked pose to released pedal contact; phase .2–1 remaps physical travel pressure. Return by inverse continuous path. Near-plate ready position not separate dead pedal; native continuous path not yet proved.')
 (p/'road-mustang-clutch-ready-proof.json').write_text(json.dumps(result,indent=2));(p/'RoadMustangClutchReadyCandidate.inl').write_text('// Verified supported clutch-ready fallback, positive released toe face gap.\nstatic const FVector MustangClutchParkAnkle=FVector('+','.join(f'{v:.9f}' for v in approved[0]['ankle'])+');\nstatic constexpr double MustangClutchApproachFraction=.2;\n')
 print('saved exactly already proved skin subset',np.shape(skins),flush=True)
if __name__=='__main__':main()
