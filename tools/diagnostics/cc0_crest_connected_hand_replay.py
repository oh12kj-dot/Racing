"""Reuse the same approved connected F1 gloves on the actual GT3 palm stations.
Keep all non-hand bone poses/physical lengths and coefficients exact."""
from pathlib import Path
import numpy as np,json,hashlib,copy
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference';d=p/'official-base-human-cc0';old=np.load(d/'single-178-clothed-official-revised-v9.npz');new=np.load(q/'single-178-approved-grip-v2-source.npz');ids=new['original_non_glove_vertex_ids'];nv=int(new['hand_vertex_start']);assert np.array_equal(old['vertices'][ids],new['vertices'][:nv]);assert np.array_equal(old['weights'][ids],new['weights'][:nv]);assert np.array_equal(old['morph_positions'][:,ids],new['morph_positions'][:3,:nv]);names=list(new['names']);rest=dict(zip(names,new['rest_positions']));a=json.loads((q/'approved-visual-grip-wheel-local.json').read_text());b=json.loads((d/'cc0-crest-native-diagnostic-replay.json').read_text(encoding='utf-8-sig'));mirror=np.diag([1.,-1.,1.]);mx=0.
for s in b['samples'].values():
 pose=s['pose'];before=copy.deepcopy(pose)
 for side in ('R','L'):
  h='hand_'+side;H=np.array(pose[h]['position_cm']);R0=np.array(pose[h]['rotation_from_reference']);ap=a['right']['hand_R'];P=np.array(ap['position_cm']);R=np.array(ap['rotation_from_reference']);M=np.eye(3) if side=='R' else mirror;Q=R0@(M@R@M).T
  for n,v in a['right'].items():
   if n=='hand_R':continue
   name=n.replace('_R','_'+side);p0=H+Q@M@(np.array(v['position_cm'])-P);rot=Q@M@np.array(v['rotation_from_reference'])@M;pose[name]={'position_cm':np.round(p0,9).tolist(),'rotation_from_reference':np.round(rot,9).tolist()}
 for n,par in zip(names,new['parent_names']):
  if ('finger' in n or 'thumb' in n) and par:
   oldlen=np.linalg.norm(rest[n]-rest[par]);newlen=np.linalg.norm(np.array(pose[n]['position_cm'])-np.array(pose[par]['position_cm']));mx=max(mx,abs(oldlen-newlen))
 for n in names:
  if not ('finger' in n or 'thumb' in n):assert pose[n]==before[n]
assert mx<1e-4,mx # source photo pose sub-micrometre rounding only
b['rest_positions_cm']=[rest[n].tolist() for n in b['bone_names']];b['asset_sha256']='d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82';b['source_pose_sha256']=hashlib.sha256(json.dumps(b['samples'],sort_keys=True,separators=(',',':')).encode()).hexdigest();b['schema']='cc0-crest-connected-hand-replay-v1';out=d/'cc0-crest-connected-hand-replay.json';out.write_text(json.dumps(b,separators=(',',':')),encoding='utf8');print('GT3 connected pose',b['source_pose_sha256'],'bytes',out.stat().st_size,'max bone-length deviation',mx)
