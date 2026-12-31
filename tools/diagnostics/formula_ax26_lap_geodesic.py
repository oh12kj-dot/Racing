"""Visual lap restraint geodesic on actual adult mesh (not safety engineering).
No runtime or body/physics changes. Avoid radial ray hopping across thighs.
"""
from formula_ax26_adult_candidate import *
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree

def closest(p,tri):
 a,b,c=tri[:,0],tri[:,1],tri[:,2];ab=b-a;ac=c-a;N=np.cross(ab,ac);nn=np.sum(N*N,axis=1);d=np.sum((p-a)*N,axis=1)/np.maximum(nn,1e-12);q=p-d[:,None]*N;v=q-a;aa=np.sum(ab*ab,1);bb=np.sum(ab*ac,1);cc=np.sum(ac*ac,1);u=np.sum(v*ab,1);w=np.sum(v*ac,1);den=aa*cc-bb*bb;f=(cc*u-bb*w)/np.maximum(den,1e-12);g=(aa*w-bb*u)/np.maximum(den,1e-12);valid=(f>=0)&(g>=0)&(f+g<=1)&(nn>1e-12)
 choices=[np.where(valid[:,None],q,a)]
 for x,y in ((a,b),(b,c),(c,a)):
  e=y-x;f=np.clip(np.sum((p-x)*e,1)/np.maximum(np.sum(e*e,1),1e-12),0,1);choices.append(x+e*f[:,None])
 choices=np.array(choices);dist=np.sum((choices-p)**2,axis=2);i,j=np.unravel_index(np.argmin(dist),dist.shape);return choices[i,j],unit(N[j])

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);pr=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];data=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text());H,ps,_=pose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,));v=deform_skin(m,ps);tri=v[m.triangles];body=TriangleHash(tri);p33={n:(np.array(a['rotation']),np.array(a['position_cm']))for n,a in data['33']['pose'].items()};turn=TriangleHash(deform_skin(m,p33)[m.triangles]);hard=TriangleHash(np.load(p/'formula-ax26-parametric-turn33-final-shell.npz')['hard']);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];out={}
 for sign in (-1,1):
  # Anatomically local hip/waist surface only. Exclude farther thigh/knee,
  # all arm meshes and the opposite side; retain real mixed-weight seams.
  region=np.isin(dom,['pelvis','spine_lower','thigh_R' if sign<0 else 'thigh_L']);valid=region&(v[:,0]>=27)&(v[:,0]<=55)&(v[:,1]*sign>=-.5)&(abs(v[:,1])<=20)&(v[:,2]>=19)&(v[:,2]<=43);ids=np.flatnonzero(valid);tab=np.full(len(v),-1,int);tab[ids]=np.arange(len(ids));V=v[ids];faces=tab[m.triangles[np.all(valid[m.triangles],axis=1)]];edges=np.concatenate([faces[:,[0,1]],faces[:,[1,2]],faces[:,[2,0]]]);edges=np.unique(np.sort(edges,axis=1),axis=0)
  near=cKDTree(V).query_pairs(.35,output_type='ndarray');edges=np.unique(np.concatenate([edges,near]),axis=0);a,b=edges.T;w=np.linalg.norm(V[a]-V[b],axis=1);w*=1+.06*np.maximum(0,(V[a,0]+V[b,0])*.5-(H[0]+10));G=coo_matrix((np.r_[w,w],(np.r_[a,b],np.r_[b,a])),shape=(len(V),len(V))).tocsr();start=np.array([H[0]+8,0,H[2]+12]);end=np.array([H[0]-4,sign*16.5,H[2]+.5]);i=int(np.argmin(np.linalg.norm(V-start,axis=1)));j=int(np.argmin(np.linalg.norm(V-end,axis=1)));dist,pred=dijkstra(G,indices=i,return_predecessors=True);print(sign,'path length',dist[j],'start',V[i],'end',V[j],flush=True)
  if not np.isfinite(dist[j]):out[str(sign)]=dict(status='surface disconnected');continue
  idx=[j]
  while idx[-1]!=i:idx.append(pred[idx[-1]])
  path=V[idx[::-1]];ar=np.r_[0,np.cumsum(np.linalg.norm(np.diff(path,axis=0),axis=1))];ss=np.linspace(0,ar[-1],max(2,int(ar[-1]/.35)+1));P=np.column_stack([np.interp(ss,ar,path[:,k])for k in range(3)]);g=TriangleHash(tri[np.any(valid[m.triangles],axis=1)]);rows=[];normals=[]
  for k,C in enumerate(P):
   tangent=unit(P[min(k+1,len(P)-1)]-P[max(0,k-1)]);local=g.query(C-2,C+2);point,N=closest(C,g.triangles[local]);N=N if N@ (C-H)>0 else -N;side=unit(np.cross(N,tangent));row=[];nr=[]
   for w in np.linspace(-1.8,1.8,9):
    q=point+w*side;idx0=g.query(q-3,q+3);A,F=closest(q,g.triangles[idx0]);F=F if F@N>=0 else -F;row.append(A+.4*F);nr.append(F)
   rows.append(row);normals.append(nr)
  P=np.array(rows);nr=np.array(normals).reshape(-1,3);Q=P.reshape(-1,3);I=np.array([r for k in range(len(P)-1) for j in range(8) for r in ((k*9+j,k*9+j+1,(k+1)*9+j),((k+1)*9+j,k*9+j+1,(k+1)*9+j+1))]);off=np.zeros(len(Q))
  for _ in range(8):
   A=Q+nr*off[:,None];t=A[I];hits=np.concatenate([body.intersection_pairs(t),turn.intersection_pairs(t)]);
   if not len(hits):break
   off[np.unique(I[hits[:,0]])]+=.12
  end=A[-9:].mean(0);near=hard.query(end-3,end+3);d=point_surface_dist(end[None],hard.triangles[near])[0] if len(near) else None;res=dict(body=len(body.intersection_pairs(t)),turn33=len(turn.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),max_relief_cm=float(off.max()),anchor=end.tolist(),anchor_gap_cm=d,triangles=t.tolist(),centreline=P[:,4].tolist());print(sign,{k:v for k,v in res.items() if k not in ('triangles','centreline')},flush=True);out[str(sign)]=res
 (p/'formula-ax26-lap-geodesic.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if __name__=='__main__':main()
