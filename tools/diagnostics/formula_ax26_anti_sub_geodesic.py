"""Offline visual Formula anti-sub strap feasibility on the actual adult and seat.
No claim re real-world restraint installation, crash loads, or legal approval.
"""
from formula_ax26_turn33_interpolation import *
from formula_ax26_lap_geodesic import closest
from formula_ax26_wheel44_harness import strip
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json')
 _,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin')
 v=deform_skin(m,s[0]);tri=v[m.triangles];body=TriangleHash(tri);seat=TriangleHash(a[4]);hard=TriangleHash(a[1]);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text());hub=np.array(rest['hub_center_cm'])
 out={}
 for sg in (-1,1):
  # Constrain to own medial pelvis/thigh; no path around the outside hip.
  region=np.isin(dom,['pelvis','spine_lower','thigh_R' if sg<0 else 'thigh_L'])
  valid=region&(v[:,0]>=27)&(v[:,0]<=70)&(v[:,1]*sg>=.3)&(v[:,1]*sg<=19)&(v[:,2]>=14)&(v[:,2]<=46)
  ids=np.flatnonzero(valid);tab=np.full(len(v),-1,int);tab[ids]=np.arange(len(ids));V=v[ids];faces=tab[m.triangles[np.all(valid[m.triangles],axis=1)]]
  edges=np.concatenate([faces[:,[0,1]],faces[:,[1,2]],faces[:,[2,0]]]);edges=np.unique(np.sort(edges,axis=1),axis=0)
  near=cKDTree(V).query_pairs(.30,output_type='ndarray');edges=np.unique(np.concatenate([edges,near]),axis=0);i,j=edges.T;w=np.linalg.norm(V[i]-V[j],axis=1)
  # Prefer direct downward/under-body path, penalty for lateral wandering.
  Y=(V[i,1]+V[j,1])*.5*sg
  # Real parallel straps route to the medial side of each thigh, not
  # the common centreline shortcut. Preserve a 2cm edge separation.
  w*=1+.03*Y
  G=coo_matrix((np.r_[w,w],(np.r_[i,j],np.r_[j,i])),shape=(len(V),len(V))).tocsr()
  start=hub+np.array([.2,sg*1.65,-1.4]);end=np.array([29.,sg*5.,18.])
  # Match the actual Formula diagram's separate thigh loops, routed
  # anteriorly across each upper leg then outward/down/back under the buttock.
  points=[start,[54.,sg*8.,42.],[60.,sg*16.,31.],[56.,sg*8.,23.],end]
  nodes=[int(np.argmin(np.linalg.norm(V-q,axis=1))) for q in points]
  keys=[];length=0.
  for i,j in zip(nodes,nodes[1:]):
   dist,pred=dijkstra(G,indices=i,return_predecessors=True)
   if not np.isfinite(dist[j]):break
   idx=[j]
   while idx[-1]!=i:idx.append(pred[idx[-1]])
   keys.extend(idx[::-1] if not keys else idx[::-1][1:]);length+=dist[j]
  else:
   i=None
  if i is not None:print(sg,'waypoint graph disconnected',flush=True);continue
  path=V[keys];ar=np.r_[0,np.cumsum(np.linalg.norm(np.diff(path,axis=0),axis=1))];ss=np.linspace(0,ar[-1],max(2,int(ar[-1]/.25)+1));P=np.column_stack([np.interp(ss,ar,path[:,k])for k in range(3)])
  skin=TriangleHash(tri[np.any(valid[m.triangles],axis=1)]);rows=[];norm=[]
  for k,C in enumerate(P):
   tangent=unit(P[min(k+1,len(P)-1)]-P[max(0,k-1)]);local=skin.query(C-2,C+2);pt,N=closest(C,skin.triangles[local]);N=N if N@(C-s[0]['pelvis'][1])>0 else -N;side=unit(np.cross(N,tangent));row=[];nr=[]
   half=float(np.interp(ar[-1]*k/(len(P)-1),[0,3,7],[.45,1.4,1.8]));
   for w in np.linspace(-half,half,9):
    q=pt+w*side;ix=skin.query(q-3,q+3);A,F=closest(q,skin.triangles[ix]);F=F if F@N>=0 else -F
    # Beneath supported body use actual measured body-seat gap, not arbitrary lift.
    sh=seat.vertical_hits(A[0],A[1]);offset=.28
    if F[2]<-.35 and len(sh):
     offset=max(.025,min(.10,(A[2]-float(max(sh)))*.5))
    row.append(A+offset*F);nr.append(F)
   rows.append(row);norm.append(nr)
  R=np.array(rows);out[str(sg)]=dict(path_cm=float(length),path=P.tolist(),rows=R.tolist(),body_pairs=len(body.intersection_pairs(strip(R))),seat_pairs=len(seat.intersection_pairs(strip(R))),hard_pairs=len(hard.intersection_pairs(strip(R))),start_gap_cm=float(np.linalg.norm(R[0,4]-start)),end=R[-1,4].tolist())
  print(sg,{k:v for k,v in out[str(sg)].items()if k not in ('path','rows')},flush=True)
 if len(out)==2:
  t0=strip(np.asarray(out['-1']['rows']));t1=strip(np.asarray(out['1']['rows']));print('own',len(TriangleHash(t0).intersection_pairs(t1)),flush=True)
 (p/'formula-ax26-anti-sub-geodesic-thigh-loop.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()
