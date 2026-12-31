"""Frozen actual native seat signed-distance audit; no UE rerun. Independent proof method."""
from pathlib import Path
import json,struct,numpy as np
p=Path('target/driver-redesign-20261229/official-base-human-cc0');b=(p/'runtime-cc0-formula-raised-actual-neutral/formula-cc0-raised-qa.raised-neutral.geometry.bin').read_bytes();o=16;geo={}
for _ in range(struct.unpack_from('<IIii',b)[3]):
 k,n=struct.unpack_from('<ii',b,o);o+=8;geo[k]=np.frombuffer(b,'<f4',count=n*9,offset=o).reshape(-1,3,3).astype(float);o+=n*36
for k in (107,110,115):
 t=geo[k];u,ids=np.unique(np.round(t.reshape(-1,3),5),axis=0,return_inverse=True);f=ids.reshape(-1,3);e=np.sort(np.c_[f.ravel(),np.roll(f,-1,axis=1).ravel()],axis=1);ed,co=np.unique(e,axis=0,return_counts=True)
 print(k,'V/F',len(u),len(f),'edge multiplicity',np.unique(co,return_counts=True),'volume',np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6,'bbox',t.min((0,1)),t.max((0,1)))
from scipy.spatial import cKDTree
from road_v2_geometry import TriangleHash
from gt3_v17pairpose_actual_analysis import vector_exact_pairs
from road_exact_glove_fit import unit
TriangleHash.intersection_pairs=vector_exact_pairs
sf=p/'runtime-cc0-formula-raised-actual-neutral/formula-cc0-raised-qa.raised-neutral.skin.bin';s=sf.read_bytes();_,_,nv,ni=struct.unpack_from('<4I',s);V=np.frombuffer(s,'<f4',count=nv*3,offset=16).reshape(-1,3).astype(float);F=np.frombuffer(s,'<u4',count=ni,offset=16+12*nv).reshape(-1,3);T=V[F]
Z=np.load(p/'cc0-ax26-raised-neutral-visible-target.npz');S=np.load(p/'cc0-ax26-photo-higher-seat-tapered-diagnostic.npz')
# Source vs native foam real physical xyz, no orientation/winding assumption.
print('foam vertices nearest source',cKDTree(S['foam'].reshape(-1,3)).query(geo[107].reshape(-1,3))[0].max(),flush=True)
def nearest_finite(q,t):
 a,b,c=t[:,0],t[:,1],t[:,2];ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(1);d=((q-a)*n).sum(1)/np.maximum(nn,1e-15);pr=q-d[:,None]*n;v=pr-a;d00=(ab*ab).sum(1);d01=(ab*ac).sum(1);d11=(ac*ac).sum(1);d20=(v*ab).sum(1);d21=(v*ac).sum(1);den=d00*d11-d01*d01;u=(d11*d20-d01*d21)/np.maximum(den,1e-15);w=(d00*d21-d01*d20)/np.maximum(den,1e-15)
 best=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),d*d*nn,np.inf)
 for x,y in ((a,b),(b,c),(c,a)):
  e=y-x;zz=np.clip(((q-x)*e).sum(1)/np.maximum((e*e).sum(1),1e-15),0,1);best=np.minimum(best,((q-x-zz[:,None]*e)**2).sum(1))
 return best
class ClosedSurface:
 def __init__(self,t):
  self.t=t;self.ct=t.mean(1);self.rad=np.linalg.norm(t-self.ct[:,None],axis=2).max(1);self.tree=cKDTree(self.ct);self.vtree=cKDTree(t.reshape(-1,3));self.maxr=self.rad.max()
  self.U=unit(np.array([1.,.13679,.2671]));self.A=unit(np.cross(self.U,[0,0,1.]));self.B=np.cross(self.U,self.A);self.R=np.column_stack([self.U,self.A,self.B]);self.qt=t@self.R;self.c2=self.qt[:,:,1:].mean(1);self.r2=np.linalg.norm(self.qt[:,:,1:]-self.c2[:,None],axis=2).max(1);self.tree2=cKDTree(self.c2);self.maxr2=self.r2.max()
 def evaluate(self,P):
  # exact finite nearest: nearest-vertex upper bound plus all circumscribing
  # triangle radii guarantees no omitted closer triangle.
  out=[]
  for st in range(0,len(P),256):
   X=P[st:st+256];bound=self.vtree.query(X)[0];ls=self.tree.query_ball_point(X,bound+self.maxr+1e-9);cnt=np.array(list(map(len,ls)));ri=np.repeat(np.arange(len(X)),cnt);ti=np.concatenate(ls).astype(int);ok=np.linalg.norm(X[ri]-self.ct[ti],axis=1)<=bound[ri]+self.rad[ti]+1e-9;ri=ri[ok];ti=ti[ok]
   sq=nearest_finite(X[ri],self.t[ti]);d=np.full(len(X),np.inf);np.minimum.at(d,ri,sq);dist=np.sqrt(d)
   # Non-axis-aligned ray parity for watertight actual foam. Exact XY
   # barycentric hit; dedup coplanar/shared-face identical intersections.
   Q=X@self.R;ls=self.tree2.query_ball_point(Q[:,1:],self.maxr2+1e-9);cnt=np.array(list(map(len,ls)));ri=np.repeat(np.arange(len(X)),cnt);ti=np.concatenate(ls).astype(int);ok=np.linalg.norm(Q[ri,1:]-self.c2[ti],axis=1)<=self.r2[ti]+1e-9;ri=ri[ok];ti=ti[ok]
   a,b,c=self.qt[ti,0],self.qt[ti,1],self.qt[ti,2];e=b-a;f=c-a;v=Q[ri]-a;den=e[:,1]*f[:,2]-e[:,2]*f[:,1];non=abs(den)>1e-12;dv=np.where(non,den,1.);u=(v[:,1]*f[:,2]-v[:,2]*f[:,1])/dv;w=(e[:,1]*v[:,2]-e[:,2]*v[:,1])/dv;hitx=a[:,0]+u*e[:,0]+w*f[:,0];ok=non&(u>=-1e-9)&(w>=-1e-9)&(u+w<=1+1e-9)&(hitx>Q[ri,0]+1e-9)
   inside=np.zeros(len(X),bool)
   if np.any(ok):
    vals=np.column_stack([ri[ok],np.round(hitx[ok],7)]);vals=np.unique(vals,axis=0);inside[np.asarray(vals[:,0],int)]=False;inside=np.bincount(np.asarray(vals[:,0],int),minlength=len(X))%2==1
   out.extend(np.where(inside,dist,-dist))
  return np.asarray(out)
def pair_info(t):
 si=np.flatnonzero(np.all(T.max(1)>=t.min((0,1)),1)&np.all(T.min(1)<=t.max((0,1)),1));pair=TriangleHash(t,3.).intersection_pairs(T[si]);return si[pair[:,0]],pair[:,1]
def lattice(tris,step):
 # cover radius <= max edge/n: each subdivided triangle has this
 # diameter, all its vertices sampled.
 pts=[];owner=[];bounds=[]
 for i,tri in enumerate(tris):
  mx=max(np.linalg.norm(tri[1]-tri[0]),np.linalg.norm(tri[2]-tri[0]),np.linalg.norm(tri[2]-tri[1]));n=max(1,int(np.ceil(mx/step)));v=np.array([(a,b)for a in range(n+1)for b in range(n+1-a)],float)/n;pts.extend(tri[0]+v[:,0,None]*(tri[1]-tri[0])+v[:,1,None]*(tri[2]-tri[0]));owner.extend([i]*len(v));bounds.append(mx/n)
 return np.array(pts),np.asarray(owner),np.array(bounds)
def audit_foam():
 t=geo[107];a,b=pair_info(t);ids=np.unique(a);bodyv=np.unique(F[ids]);box=np.flatnonzero(np.all(V>=t.min((0,1)),1)&np.all(V<=t.max((0,1)),1));surf=ClosedSurface(t)
 # Every triangle intersecting solid boundary + every vertex in volume
 # bounding box. Additional triangles wholly enclosed are detected by
 # positive vertices, then densified too.
 vb=surf.evaluate(V[box]);inside=box[vb>0];enclosed=np.flatnonzero(np.any(np.isin(F,inside),axis=1));ids=np.union1d(ids,enclosed);pts,owner,cover=lattice(T[ids],.13);print('foam intersecting skin faces',len(np.unique(a)),'all candidate',len(ids),'samples',len(pts),'positive vertices',len(inside),flush=True)
 d=surf.evaluate(pts);mx=np.full(len(ids),-np.inf);np.maximum.at(mx,owner,d);upper=mx+cover;ii=int(np.argmax(d));worst=pts[ii];row=dict(raw_pairs=len(a),intersecting_faces=len(np.unique(a)),candidate_faces=len(ids),samples=len(pts),max_sample_signed_cm=float(d.max()),rigorous_lipschitz_upper_cm=float(upper.max()),over03_sample=int((d>.3).sum()),over03_unproven_faces=int((upper>.3).sum()),max_vertex_signed_cm=float(vb.max()),worst_xyz=worst.tolist(),worst_skin_face=int(ids[owner[ii]]),max_cover_cm=float(cover.max()),inside_watertight_method='non-axis ray parity; true finite triangle distance; subdivided cover upper on all crossing/enclosed faces')
 print('FOAM',row,flush=True);return row
out={'seat_foam':audit_foam()}
for k in (110,115):
 t=geo[k];a,b=pair_info(t);ids=np.unique(a);row=dict(raw_pairs=len(a),crossing_faces=len(ids),slab_z_cm=[float(t[:,:,2].min()),float(t[:,:,2].max())],thickness_cm=float(np.ptp(t[:,:,2])),skin_crossing_z=[float(T[ids,:,2].min()),float(T[ids,:,2].max())] if len(ids) else None,top_bottom_surface_xy_vertices=np.unique(t[np.all(abs(t[:,:,2]-t[:,:,2].max())<1e-5,axis=1),:,:2].reshape(-1,2),axis=0).shape[0])
 # Platform is a thin slab made of intersecting boxes, not a manifold.
 # Compute signed depth only for actual union in each slab by matching
 # top bottom projected identical triangle coverage; no parity claim on
 # coincident interior box walls.
 top=t[np.all(abs(t[:,:,2]-t[:,:,2].max())<1e-5,axis=1)];bottom=t[np.all(abs(t[:,:,2]-t[:,:,2].min())<1e-5,axis=1)]
 q=lambda x:np.unique(np.round(x[:,:,:2].reshape(-1,2),5),axis=0)
 row['top_bottom_vertex_set_identical']=bool(np.array_equal(q(top),q(bottom)));row['vertical_depth_upper_cm']=row['thickness_cm']/2 if row['top_bottom_vertex_set_identical'] else None
 print(k,row,flush=True);out[str(k)]=row
output=p/'cc0-ax26-raised-native-actual-seat-finite-signed-audit-reproduction.json';assert not output.exists();output.write_text(json.dumps(out,indent=2))

