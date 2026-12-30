"""Classify only inherited strict raw source contacts and calibration edges."""
from pathlib import Path
import numpy as np,json
from collections import Counter
from road_v2_geometry import TriangleHash
from gt3_v20_simultaneous_solver import measure
p=Path('target/driver-redesign-20261229/official-base-human-cc0');Z=np.load(p/'official-male-178-calibrated-v3.npz');V=Z['vertices'];T=Z['triangles'];F=T[Z['body_triangle_mask']];R=Z['raw_vertices_blender_m'][:,[1,0,2]]*[-100,100,100];H=91.75296823658269
def strict(q):
 a=q[F];pairs=TriangleHash(a,3.).intersection_pairs(a)
 return [(i,j)for i,j in pairs if i<j and not np.intersect1d(F[i],F[j]).size]
pa=strict(R);pb=strict(V);assert set(pa)==set(pb)
t=V[F];vol=float(np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.);sg=1. if vol>0 else -1.
a=[]
for i,j in pb:
 q=t[[i,j]].reshape(-1,3);d1,x=measure(t[i],t[j],sg);d2,y=measure(t[j],t[i],sg)
 a.append(dict(region='head'if q[:,2].min()+H>145. else 'hand'if abs(q[:,1]).max()>32. else 'other',bounds=[q.min(0).tolist(),q.max(0).tolist()],depth=max(d1,d2),pair=[int(np.flatnonzero(Z['body_triangle_mask'])[i]),int(np.flatnonzero(Z['body_triangle_mask'])[j])]))
E=Z['edges'];dr=np.linalg.norm(R[E[:,1]]-R[E[:,0]],axis=1);dv=np.linalg.norm(V[E[:,1]]-V[E[:,0]],axis=1);ratio=np.divide(dv,dr,out=np.ones_like(dr),where=dr>.05);ids=np.flatnonzero(ratio>2.)
edge=[]
for i in ids:
 q=V[E[i]];edge.append(dict(source_edge_id=int(i),source_vertex_ids=E[i].tolist(),raw_cm=float(dr[i]),calibrated_cm=float(dv[i]),ratio=float(ratio[i]),bounds=[q.min(0).tolist(),q.max(0).tolist()]))
q=dict(inherited_source_pair_count=len(a),inherited_pair_regions=dict(Counter(x['region']for x in a)),max_signed_depth_by_region={r:max(x['depth']for x in a if x['region']==r)for r in set(x['region']for x in a)},all_pairs=a,unique_edges_over2=len(edge),edges=edge)
(p/'official-male-v3-inherited-contact-edge-audit.json').write_text(json.dumps(q,indent=2))
print({k:v for k,v in q.items()if k not in ('all_pairs','edges')},flush=True);print('edge bounds',edge,flush=True)
