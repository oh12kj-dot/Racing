from pathlib import Path
import numpy as np,json
from gt3_v20_simultaneous_solver import measure
p=Path('target/driver-redesign-20261229/official-base-human-cc0')
out={}
for suffix in ('v2','v3'):
 q=json.loads((p/f'official-male-178-neutral-geometry-proof-{suffix}.json').read_text());z=np.load(p/f'official-male-178-calibrated-{suffix}.npz');v=z['vertices'];t=z['triangles']
 body=v[t[z['body_triangle_mask']]];vol=float(np.einsum('ij,ij->i',body[:,0],np.cross(body[:,1],body[:,2])).sum()/6.);sg=1. if vol>0 else -1.;D=[]
 for a in q['new_pair_bounds']:
  i,j=a['source_face_ids'];d1,ar1=measure(v[t[i]],v[t[j]],sg);d2,ar2=measure(v[t[j]],v[t[i]],sg);D.append((max(d1,d2),ar1+ar2,i,j))
 out[suffix]=dict(new_pairs=len(D),max_signed_depth_cm=max((x[0] for x in D),default=0.),over_03=sum(x[0]>.3 for x in D),area=sum(x[1] for x in D),worst=max(D,default=None))
print(out,flush=True);(p/'official-male-medial-crotch-signed-comparison.json').write_text(json.dumps(out,indent=2))
