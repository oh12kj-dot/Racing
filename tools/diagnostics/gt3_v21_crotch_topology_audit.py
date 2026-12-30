"""Verify neutral buttock slice topology from the two existing garments.
No pose calculation, mesh edit or fit test."""
from gt3_style1_4_grounded_package import *
from collections import defaultdict
p=Path('target/driver-redesign-20261229');a=json.loads((p/'v21-anatomical-landmark-source-audit.json').read_text());ax=unit(r['neck']-r['pelvis']);length=np.linalg.norm(r['neck']-r['pelvis']);z=a['landmark_levels']['buttockheight']['source_t']*length
def check(f):
 Z=np.load(p/f);I=Z['triangles'];v=Z['neutral_vertices'];tag=Z['tags'];d=v@ax-z;ad=defaultdict(list);ta=defaultdict(set)
 for k,t in enumerate(I):
  for i,j in zip(t,np.roll(t,-1)):
   e=tuple(sorted((int(i),int(j))));ad[e].append(k);ta[e].add(str(tag[k]))
 g=defaultdict(set);pts=[]
 for e,f0 in ad.items():
  if d[e[0]]*d[e[1]]<0:
   assert len(f0)==2;u,w=f0;g[u].add(w);g[w].add(u);pts.append(v[e[0]]+d[e[0]]/(d[e[0]]-d[e[1]])*(v[e[1]]-v[e[0]]))
 unseen=set(g);sizes=[]
 while unseen:
  n=unseen.pop();s={n};stack=[n]
  while stack:
   for j in g[stack.pop()]:
    if j in unseen:unseen.remove(j);s.add(j);stack.append(j)
  sizes.append(len(s))
 seam=np.unique([e for e,t in ta.items()if 'Rhip'in t and 'Lhip'in t])
 return dict(name=f,buttock_slice_axial_cm=z,components=sizes,crotch_seam_ids=seam.tolist(),crotch_seam_min_axis_cm=float(min(v[seam]@ax)),target_crotch_axis_cm=float(a['landmark_levels']['crotchheight']['source_t']*length),closed_source_edges=all(len(f)==2 for f in ad.values()))
q=[check(f)for f in ('v20-whole-garment-diagnostic.npz','v21-nonslimming-landmark-diagnostic.npz')];(p/'v21-crotch-landmark-topology-proof.json').write_text(json.dumps(q,indent=2));print(q)
