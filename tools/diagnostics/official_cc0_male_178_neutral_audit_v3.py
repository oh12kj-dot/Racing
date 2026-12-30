"""Exact source and calibrated official male anatomy geometry audit."""
from official_cc0_male_section_inspect import *
from scipy.spatial import ConvexHull
from road_v2_geometry import TriangleHash
import json,hashlib
D=p;Z=np.load(D/'official-male-178-calibrated-v3.npz');V=Z['vertices'];raw=v
proof=json.loads((D/'official-male-178-calibrated-v3.json').read_text());H=91.75296823658269;M=Z['body_triangle_mask'];FF=T[M]
def met2(x):
 y=x[:,:2];return dict(width=float(np.ptp(y[:,1])),depth=float(np.ptp(y[:,0])),girth=float(ConvexHull(y).area),perim=float(np.linalg.norm(y-np.roll(y,1,axis=0),axis=1).sum()),center=x.mean(0).tolist())
secs={}
for name,h in [('buttock',90.07699890470975),('waist',107.25553121577218),('chest',130.85443592552028),('neck_base',153.82946330777654)]:
 loops=slice_loops(V,FF,h-H+.017);loops=[x for x in loops if abs(x.mean(0)[1])<6.]
 secs[name]=met2(max(loops,key=lambda x:np.linalg.norm(np.roll(x,-1,axis=0)-x,axis=1).sum()))if loops else None
print('actual sections',secs,flush=True)
# Actual external anatomical marker checks and true internal containment.
# Three ray parities on full body main component (eyes separate ignored).
tt=V[FF]
def unit(q):return q/max(np.linalg.norm(q),1.e-12)
def parity(t,o,d):
 u=t[:,1]-t[:,0];w=t[:,2]-t[:,0];q=np.cross(d,w);a=(u*q).sum(1);ok=abs(a)>1e-10;v0=o-t[:,0];f=np.divide(1.,a,out=np.zeros_like(a),where=ok);s=f*(v0*q).sum(1);q2=np.cross(v0,u);r=f*np.einsum('ij,j->i',q2,d);dist=f*(w*q2).sum(1);return int(np.sum(ok&(s>1e-8)&(r>1e-8)&(s+r<1.-1e-8)&(dist>1e-8)))%2
J={str(n):q for n,q in zip(Z['names'],Z['rest_positions'])}
cent={}
for n in ['pelvis','spine_lower','spine_upper','chest','neck','head']+[k+'_'+s for k in ('upperarm','forearm','hand','thigh','shin','foot')for s in 'RL']:
 cent[n]=[parity(tt,J[n],unit(d))for d in [[1,.21,.17],[-.3,1,.19],[.3,.41,1]]]
print('joint parity',cent,flush=True)
def strict(q):
 t=q[FF];pairs=TriangleHash(t,3.).intersection_pairs(t);pairs=[(i,j)for i,j in pairs if i<j and not np.intersect1d(FF[i],FF[j]).size];return pairs
raw_pairs=strict(raw);pairs=strict(V);new=set(pairs)-set(raw_pairs)
print('actual body crossings raw/cal/new',len(raw_pairs),len(pairs),len(new),flush=True)
regions=[]
for i,j in list(new)[:100]:
 x=V[FF[[i,j]]].reshape(-1,3);regions.append(dict(source_face_ids=np.flatnonzero(M)[[i,j]].tolist(),bounds=[x.min(0).tolist(),x.max(0).tolist()]))
r0=raw[FF];r1=V[FF]
edge=lambda q:np.linalg.norm(q-np.roll(q,1,axis=1),axis=2)
e0=edge(r0);e1=edge(r1);ratio=np.divide(e1,e0,out=np.ones_like(e1),where=e0>.05)
area=lambda q:np.linalg.norm(np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0]),axis=1)/2.
axisrat=np.sort(ratio.ravel())
# Source external foot bounds by actual vertices below ankle.
feet={}
for s in 'RL':
 ids=np.flatnonzero(Z['leg_'+s+'_source_mask'] & (raw[:,2]<5.))
 q=V[ids];feet[s]=dict(length=float(np.ptp(q[:,0])),width=float(np.ptp(q[:,1])),ground=float(q[:,2].min()+H),ankle=J['foot_'+s].tolist())
result=dict(actual_sections=secs,joint_parity=cent,body_strict_raw_pairs=len(raw_pairs),body_strict_calibrated_pairs=len(pairs),body_new_pairs=len(new),new_pair_bounds=regions,edge_ratio_max=float(axisrat[-1]),edge_ratio_p95=float(np.percentile(ratio,95)),edges_over2=int((ratio>2).sum()),min_area=float(area(r1).min()),barefoot=feet,ground=float(V[Z['body_vertex_mask'],2].min()+H),height=float(V[Z['body_vertex_mask'],2].max()+H))
(D/'official-male-178-neutral-geometry-proof-v3.json').write_text(json.dumps(result,indent=2))
print({k:q for k,q in result.items()if k!='new_pair_bounds'},flush=True)


