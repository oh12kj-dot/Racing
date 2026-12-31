"""Build opt-in GT3 profile data from measured native per-style hand fits.
Source body/arm rest and actual wheel fixture are unchanged. Output is a visual
fit, not every continuous contact/cloth configuration or safety approval.
"""
from pathlib import Path
import numpy as np,json,hashlib
from scipy.spatial.transform import Rotation
p=Path('target/driver-redesign-20261229');d=p/'official-base-human-cc0';x=json.loads((p/'gt3-connected-beam-fit-measured.json').read_text());b=json.loads((d/'cc0-crest-connected-hand-replay.json').read_text())['samples']['neutral']['pose'];X=lambda n:np.array(b[n]['position_cm']);W=np.array([-.6614020855206522,-28.494998931884766,87.4316486673666]);axis=np.array([1.,0.,-.32]);axis/=np.linalg.norm(axis);rows=[]
for st in x:
 pose={};proof=[]
 for h in st['hands']:
  assert h['whole_cross']==0 and h['contacts']>=5 and h['nonadjacent_self_pairs']<=11
  pose.update(h['pose']);side=h['side'];C,S,E,H=[X(n+'_'+side)for n in ('clavicle','upperarm','forearm','hand')];r=np.linalg.norm(S-C);A=np.linalg.norm(E-S);B=np.linalg.norm(H-E);new=np.array(h['pose']['hand_'+side]['position_cm']);need=[]
  for angle in range(-53,54):
   P=W+Rotation.from_rotvec(-np.radians(angle)*axis).apply(new-W);D=np.linalg.norm(P-C);limit=A+B-1.2;theta=np.arccos(np.clip((S-C)@(P-C)/(r*D),-1,1));alpha=np.arccos(np.clip((r*r+D*D-limit*limit)/(2*r*D),-1,1));need.append(max(0,float(np.degrees(theta-alpha))));assert need[-1]<=18.
  proof.append({'side':side,'contacts':h['contacts'],'whole_wheel_crossings':h['whole_cross'],'nonadjacent_glove_self_pairs':h['nonadjacent_self_pairs'],'max_required_clavicle_deg':max(need),'true_arm_cm':[A,B]})
 rows.append({'style':st['style'],'pose':pose,'proof':proof})
body={'schema':'gt3-actual-5-style-connected-hand-v1','asset_sha256':'d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82','styles':rows};digest=hashlib.sha256(json.dumps(rows,sort_keys=True,separators=(',',':')).encode()).hexdigest();body['source_pose_sha256']=digest;f=d/'gt3-connected-hand-style-profiles.json';f.write_text(json.dumps(body,separators=(',',':')),encoding='utf8');print('hash',digest,'max clavicle',max(p['max_required_clavicle_deg']for row in rows for p in row['proof']),'bytes',f.stat().st_size)
