"""V19 transplant: exact V17 pants/pelvis below anatomical seam, new structured
upper garment and sampled original rear torso contact contour."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from collections import defaultdict
N0=14941;F0=25000;v=m.vertices[:N0];t=m.triangles[:F0];ax=unit(r['neck']-r['pelvis']);cut=14.;proj=v@ax
V=list(v);J=list(m.joints[:N0]);WT=list(m.weights[:N0]);faces=[];tags=[];boundary=[];edgepoints={}
def tri(a,b,c,tag):faces.append([int(a),int(b),int(c)]);tags.append(tag)
def makepoint(i,j):
 key=tuple(sorted((i,j)))
 if key in edgepoints:return edgepoints[key]
 f=(cut-proj[i])/(proj[j]-proj[i]);pos=(1-f)*v[i]+f*v[j];ww=np.zeros(len(m.names));np.add.at(ww,m.joints[i],m.weights[i]*(1-f));np.add.at(ww,m.joints[j],m.weights[j]*f);ix=np.argsort(ww)[-4:][::-1];w=ww[ix];w/=w.sum();k=len(V);V.append(pos);J.append(ix);WT.append(w);edgepoints[key]=k;return k
for ids in t:
 s=proj[ids]-cut
 if s.max()<=0:tri(*ids,'lower');continue
 if s.min()>=0:continue
 poly=[];ed=[]
 for i,j in zip(ids,np.roll(ids,-1)):
  if proj[i]<=cut:poly.append(int(i))
  if (proj[i]<cut)!=(proj[j]<cut):
   z=makepoint(i,j);poly.append(z);ed.append(z)
 for j in range(1,len(poly)-1):tri(poly[0],poly[j],poly[j+1],'lower')
 if len(ed)==2:boundary.append(ed)
# Weld exact seam positions and recover topological contour.
mapping={};adj=defaultdict(list);edges=set()
for i,j in boundary:
 a=tuple(np.round(V[i],5));b=tuple(np.round(V[j],5));mapping[a]=i;mapping[b]=j;edges.add(tuple(sorted((a,b))))
for a,b in edges:adj[a].append(b);adj[b].append(a)
assert all(len(x)==2 for x in adj.values());st=next(iter(adj));seq=[st];prev=None;cur=st
while True:
 n=next(x for x in adj[cur]if x!=prev)
 if n==st:break
 seq.append(n);prev,cur=cur,n
assert len(seq)==len(adj),len(seq);lower=[mapping[i]for i in seq];print('exact lower seam',len(lower),'unchanged lower faces',len(faces),flush=True)
# Source garment: same topology, keep upper from actual .34 torso ring.
z=np.load(p/'gt3-v19-neutral-garment-candidate.npz');a=z['vertices'].copy();ja=z['joints'].copy();wa=z['weights'].copy();fa=z['triangles'];ta=z['tags'];ring0=7*48
keep=np.all(fa>=ring0,axis=1)
# Posterior and central torso original source surface projection. Use only
# source fully torso-weighted faces, never the fused sleeve/arm surface.
names0=np.array(m.names);tor_weight=np.sum(np.isin(names0[m.joints[:N0]],['pelvis','spine_lower','spine_upper','chest'])*m.weights[:N0],axis=1);ti=t[np.all(tor_weight[t]>.95,axis=1)];T=v[ti];th=TriangleHash(T,3.);count=0;delta=[]
def rayhit(origin,d,tri):
 e1=tri[:,1]-tri[:,0];e2=tri[:,2]-tri[:,0];h=np.cross(np.broadcast_to(d,e2.shape),e2);A=np.sum(e1*h,axis=1);ok=np.abs(A)>1e-8;f=np.divide(1.,A,out=np.zeros_like(A),where=ok);s=origin-tri[:,0];u=f*np.sum(s*h,axis=1);q=np.cross(s,e1);vv=f*np.sum(q*d,axis=1);tt=f*np.sum(e2*q,axis=1);mask=ok&(u>=-1e-5)&(vv>=-1e-5)&(u+vv<=1.+1e-5)&(tt>0);return tt,u,vv,mask
for idx in range(ring0,18*48):
 p0=a[idx];center=ax*np.dot(p0,ax);rad=p0-center;length=np.linalg.norm(rad)
 # Only posterior central torso: no change at actual sleeve shoulder
 # socket or front visible chest. Project to measured original surface.
 if rad[0]>-1. or abs(p0[1])>13.5:continue
 ids=th.query(p0-3.5,p0+3.5)
 if not len(ids):continue
 hit,u,w,ok=rayhit(center,unit(rad),T[ids]);opts=np.flatnonzero(ok&(abs(hit-length)<=2.0))
 if not len(opts):continue
 k=opts[np.argmin(abs(hit[opts]-length))];dst=center+hit[k]*unit(rad);d=float(np.linalg.norm(dst-p0));a[idx]=dst
 # Native source interpolation retains original torso weights at the
 # actual seat-contact silhouette rather than remapped axial approximation.
 ww=np.zeros(len(m.names));ids0=ti[ids[k]];bary=[1-u[k]-w[k],u[k],w[k]]
 for ii,f in zip(ids0,bary):np.add.at(ww,m.joints[ii],m.weights[ii]*f)
 jj=np.argsort(ww)[-4:][::-1];wt=ww[jj];wt/=wt.sum();ja[idx]=jj;wa[idx]=wt;count+=1;delta.append(d)
print('rear torso source-projected vertices',count,'max displacement',max(delta,default=0),flush=True)
off=len(V);V.extend(a);J.extend(ja);WT.extend(wa)
for q,k in zip(fa[keep],ta[keep]):tri(*(q+off),str(k))
upper=list(range(off+ring0,off+ring0+48));V=np.asarray(V)
# Consistent cyclic direction in the anatomical stitch plane.
ey=np.array([0.,1.,0.]);ez=np.cross(ax,ey)
def pc(seq):return V[seq]@np.column_stack([ey,ez])
def area(P):return float(np.dot(P[:,0],np.roll(P[:,1],-1))-np.dot(P[:,1],np.roll(P[:,0],-1)))
if area(pc(lower))*area(pc(upper))<0:upper=upper[::-1]
# Match closest angular seam start. Arc-length zipper preserves original
# complete lower edge contour and avoids arbitrary tessellation.
P0=pc(lower);P1=pc(upper);i,j=np.unravel_index(np.argmin(np.linalg.norm(unit(P0[:,None,:]) if False else P0[:,None,:]-P1[None,:,:],axis=2)),(len(lower),len(upper)));lower=lower[i:]+lower[:i];upper=upper[j:]+upper[:j]
def arc(seq):
 P=V[seq];d=np.linalg.norm(np.roll(P,-1,axis=0)-P,axis=1);return np.r_[0.,np.cumsum(d)/d.sum()]
al=arc(lower);au=arc(upper);i=j=0
while i<len(lower)or j<len(upper):
 a0=lower[i%len(lower)];b0=upper[j%len(upper)]
 if j==len(upper)or (i<len(lower)and al[i+1]<=au[j+1]):
  tri(a0,lower[(i+1)%len(lower)],b0,'stitch');i+=1
 else:
  tri(a0,upper[(j+1)%len(upper)],b0,'stitch');j+=1
I=np.asarray(faces);tags=np.array(tags)
# Exact retained geometry plus added topology must be closed geometrically.
_,iv=np.unique(np.round(V,5),axis=0,return_inverse=True);E=iv[I];edge=defaultdict(list)
for idx,q in enumerate(E):
 for a,b in zip(q,np.roll(q,-1)):edge[tuple(sorted((a,b)))].append((idx,a<b))
bad={k:v for k,v in edge.items()if len(v)!=2};print('mesh faces',len(I),'welded boundary_nonmanifold',len(bad),'tags',dict(zip(*np.unique(tags,return_counts=True))),flush=True)
# Winding repair across welded sewing edges; duplicate vertex weights
# unchanged lower. A failed manifold is not an accepted candidate.
if bad:raise RuntimeError('transplant seam not closed')
adj=defaultdict(list)
for a,b in edge.values():
 i,s=a;j,t=b;adj[i].append((j,s==t));adj[j].append((i,s==t))
flips={0:False};stack=[0]
while stack:
 i=stack.pop()
 for j,k in adj[i]:
  need=bool(flips[i]^k)
  if j in flips:assert flips[j]==need
  else:flips[j]=need;stack.append(j)
assert len(flips)==len(I);flip=np.array([flips[i]for i in range(len(I))]);I[flip]=I[flip][:,[0,2,1]]
v=V[I];vol=float(np.einsum('ij,ij->i',v[:,0],np.cross(v[:,1],v[:,2])).sum()/6.)
if vol<0:I=I[:,[0,2,1]]
np.savez_compressed(p/'gt3-v19-transplant-garment-candidate.npz',vertices=V,triangles=I,joints=np.asarray(J),weights=np.asarray(WT),tags=tags)
(p/'gt3-v19-transplant-topology-proof.json').write_text(json.dumps(dict(faces=len(I),vertices=len(V),lower_source_faces=int(np.sum(tags=='lower')),stitch_faces=int(np.sum(tags=='stitch')),rear_projected=count,max_rear_projection_cm=max(delta,default=0),closed=True,cut_projection_cm=cut,source_lower_unchanged=True),indent=2))
