"""Exact stored neutral head transforms, actual native hard triangles and latest candidates."""
from pathlib import Path
import numpy as np,json,hashlib,sys
from road_v2_geometry import TriangleHash,load_export
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
sys.path.insert(0,str(D.parent.resolve()))
from gt3_allfit_rest_screen import read_gt3
def headmesh(name):
 a=np.load(D/name);t=a['triangles'];head=list(a['names']).index('head')
 mask=np.all((a['joints'][t]==head)|(a['weights'][t]<1e-8),axis=(1,2))
 return a['vertices'][t[mask]],a['rest_positions'][head]
old,hr=headmesh('helmet-corrected-gear-v3.npz');new,hr2=headmesh('helmet-studio-realstyle-v6-gear.npz');assert np.array_equal(hr,hr2)
def xform(q,ps):
 x=ps['pose']['head'];return (q-hr)@np.asarray(x['rotation_from_reference']).T+np.asarray(x['position_cm'])
def hit(A,B):
 lo=A.min((0,1));hi=A.max((0,1));B=B[(B.max(1)>=lo).all(1)&(B.min(1)<=hi).all(1)]
 if len(B)==0:return 0
 return int(len(TriangleHash(B,cell=3).intersection_pairs(A)))
_,_,_,_,_,gt=read_gt3(D.parent/'runtime-gt3-allfit-export/cockpit.allfit.0.bin')
cg=np.load(D/'cc0-crest-final-operator-package-candidate.npz')
crest={k:gt[k]for k in ['body','glass','roll_cage','cockpit_floor','cabin_sill_join']}
crest['latest_corrected_cabin_and_bucket']=np.concatenate([cg[k]for k in cg.files if cg[k].ndim==3])
_,fo=load_export(D.parent/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin')
_,fc=load_export(D.parent/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin')
formula={'old_native_cabin_all_includes_obsolete_liner':fo[1],'previous_candidate_native_all_includes_obsolete_liner':fc[1],'latest_continuous_section_candidate':np.load(D/'cc0-ax26-clothed-v3-continuous-inner-section-candidate.npz')['hard']}
res={}
for label,ps,parts in [('crest','cc0-crest-continuous-final-absolute-pose.json',crest),('ax26','cc0-ax26-continuous-cervical-one-proof.json',formula)]:
 p=json.loads((D/ps).read_text());a=xform(old,p);b=xform(new,p)
 res[label]=dict(pose_source=ps,head=p['pose']['head'],counts={k:[hit(a,v),hit(b,v)]for k,v in parts.items()})
print(json.dumps(res,indent=2))
(D/'helmet-studio-realstyle-v6-actual-neutral-hard-proof.json').write_text(json.dumps(res,indent=2))
