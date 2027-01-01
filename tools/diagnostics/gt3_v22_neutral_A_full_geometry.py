from gt3_v20_simultaneous_solver import *
from collections import Counter
Z=np.load(p/'v22-single-adult-whole-neutral-diagnostic.npz');V=Z['vertices'];F=Z['garment_triangles'];T=Z['triangles'];tag=Z['garment_tags'];M=Z['materials'];J=Z['joints'];W=Z['weights'];nn=Z['names'];R=Z['rest_positions']
# Full garment nonadjacent strict triangle crossing, incl intra-region.
tt=V[F];pairs=TriangleHash(tt,4.).intersection_pairs(tt)
pairs=np.asarray([(a,b)for a,b in pairs if a<b and not np.intersect1d(F[a],F[b]).size]);print('full garment',len(pairs),Counter(tuple(sorted((tag[a],tag[b])))for a,b in pairs),flush=True)
# Equipment shell and apparel physical adjacency -> separate intended areas.
p2={}
for a in [2,3,4,5,6,7]:
 i=np.flatnonzero(M==a);p2[a]={}
 for b in [0,2,3,4,5,6,7]:
  if b>=a:continue
  j=np.flatnonzero(M==b);z=TriangleHash(V[T[j]],3.).intersection_pairs(V[T[i]])
  if len(z):
   box=V[T[i][z[:,0]]].reshape(-1,3);p2[a][b]={'pairs':len(z),'query_bbox':[box.min(0).tolist(),box.max(0).tolist()]}
 print(a,p2[a],flush=True)
# Actual outer hip slice of connected mesh in standard upright A-pose;
# horizontal section intersects triangles, use true tape convex envelope.
from scipy.spatial import ConvexHull
def cut(v,h,key):
 ff=F[tag=='T'] if key in ('chestheight','waistheightomphalion')else F
 tt=v[ff];d=tt[:,:,2]-h;pts=[]
 for k in range(3):
  q=(k+1)%3;good=(d[:,k]*d[:,q]<0)
  a=tt[good,k];b=tt[good,q];u=(h-a[:,2])/(b[:,2]-a[:,2]);pts.extend((a+u[:,None]*(b-a))[:,:2])
 return np.asarray(pts)
out={};a=json.loads((p/'v21-anatomical-landmark-source-audit.json').read_text());h=json.loads((p/'v22-single-adult-whole-neutral-proof.json').read_text())['hip_center_height']
for key in ['buttockheight','chestheight','waistheightomphalion','crotchheight']:
 c=cut(V,a['stats_cm'][key]['mean']-h,key);q=ConvexHull(c);out[key]={'breadth':float(np.ptp(c[:,1])),'depth':float(np.ptp(c[:,0])),'girth':float(q.area)}
print('outer slices whole',out,flush=True)
# Internal center-in-mesh parity, use 3 oblique rays via Moller Trumbore.
def parity(t,o,d):
 u=t[:,1]-t[:,0];v=t[:,2]-t[:,0];q=np.cross(d,v);a=(u*q).sum(1);ok=abs(a)>1e-10;q0=o-t[:,0];f=np.divide(1.,a,out=np.zeros_like(a),where=ok);s=f*(q0*q).sum(1);q2=np.cross(q0,u);r=f*np.einsum('ij,j->i',q2,d);dist=f*(v*q2).sum(1);return int(np.sum(ok&(s>1e-8)&(r>1e-8)&(s+r<1.-1e-8)&(dist>1e-8)))%2
cent={}
for key in ['pelvis','spine_lower','spine_upper','chest','neck']+[x+'_'+s for s in 'RL' for x in ['upperarm','forearm','thigh','shin']]:
 o=R[list(nn).index(key)];cent[key]=[parity(tt,o,unit(d))for d in [[1,.21,.17],[-.3,1,.19],[.3,.41,1]]]
print('internal centers inside',cent,flush=True)
result=dict(full_garment_nonadjacent_pairs=len(pairs),full_pairs_by_region={str(x):int(y)for x,y in Counter(tuple(sorted((tag[a],tag[b])))for a,b in pairs).items()},equipment_contacts=p2,whole_outer_sections=out,internal_joint_parity=cent)
(p/'v22-neutral-A-full-geometry-proof.json').write_text(json.dumps(result,indent=2))

