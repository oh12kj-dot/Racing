"""Single coherent V20 pelvis/trousers construction: structured pair-of-pants
topology, measured source section radii, no voxel fusion, no body rescale.
Offline diagnostic only. Source lower core circumference not individually
measured; no cloth compression assumed."""
from gt3_style1_4_grounded_package import *
from collections import defaultdict
from road_v2_geometry import SkinModel
z=np.load(p/'gt3-v19-neutral-garment-candidate.npz')
V=list(z['vertices']);VN=list(z['neutral_vertices'])
F=[];tags=[];W=[]
for j,w in zip(z['joints'],z['weights']):
 x=np.zeros(len(m.names));np.add.at(x,j,w);W.append(x)
start=5*48
for q,k in zip(z['triangles'],z['tags']):
 if np.all(q>=start):F.append(list(q));tags.append(str(k))
def smooth(x):
 x=np.clip(x,0.,1.);return x*x*(3-2*x)
def weights(**kw):
 x=np.zeros(len(m.names))
 for k,v in kw.items():x[m.names.index(k)]=v
 return x
def add(a,b,w):
 i=len(V);V.append(a);VN.append(b);W.append(w);return i
def face(a,b,c,k):F.append([a,b,c]);tags.append(k)
def link(q,u,k):
 assert len(q)==len(u)
 for j in range(len(q)):
  i=(j+1)%len(q);face(q[j],q[i],u[i],k);face(q[j],u[i],u[j],k)
N=36
# Retained source waist (.12 of torso). Split at actual sagittal plane.
waist=np.array(V[start:start+48]);ends=sorted(np.argsort(abs(waist[:,1]))[:2].tolist());assert ends[1]-ends[0]==24
# Longitudinal curved crotch seam; root to seated thigh transition, without a
# buried tube or nearest-bone blending across the opposite limb.
a,b=[waist[k]for k in ends];arc=[]
for i in range(1,12):
 t=i/12.;pt=(1-t)*a+t*b;pt=pt.copy();pt[2]-=13.0*np.sin(np.pi*t);arc.append(add(pt,pt,weights(pelvis=1.)))
T=[(.25,9.1,9.7,.022),(.36,8.7,9.2,.025),(.57,7.7,8.5,.03),(.76,6.7,7.5,.04),(.92,5.8,6.5,.09),(1.,5.3,5.8,.04)]
L=[(.06,5.4,6.,.045),(.20,6.1,6.3,.03),(.36,6.3,6.5,.02),(.58,5.1,5.4,.015),(.78,4.,4.1,.02),(.94,3.4,3.3,.03),(1.04,3.4,3.1,0.)]
def rings(A,B,C):
 data=[(A+(B-A)*t,aa,bb,f)for t,aa,bb,f in T]+[(B+(C-B)*t,aa,bb,f)for t,aa,bb,f in L];out=[]
 for i,(o,aa,bb,f) in enumerate(data):
  tangent=unit(data[min(i+1,len(data)-1)][0]-data[max(i-1,0)][0]);u=unit(np.array([0.,1.,0.])-tangent*tangent[1]);w=unit(np.cross(tangent,u));row=[]
  for j in range(N):
   th=2*np.pi*j/N;wave=1+f*(.62*np.sin(3*th+i*.83)+.25*np.sin(7*th-i*.27));row.append(o+u*aa*np.cos(th)*wave+w*bb*np.sin(th))
  out.append(row)
 return np.array(out)
seqs=[list(range(start+ends[0],start+ends[1]+1))+arc[::-1],list(range(start+ends[1],start+48))+list(range(start,start+ends[0]+1))+arc]
for seq in seqs:
 s='R'if np.mean(np.array(V)[seq,1])<0 else 'L';sg=-1 if s=='R'else 1
 A=r['thigh_'+s];B=r['shin_'+s];C=r['foot_'+s]
 assert abs(np.linalg.norm(B-A)-43.5)<.1 and abs(np.linalg.norm(C-B)-43)<.1
 BN=A+unit(np.array([0.,sg*.14,-1.]))*43.5;CN=BN+unit(np.array([0.,sg*.04,-1.]))*43.
 sr=rings(A,B,C);nr=rings(A,BN,CN);q=seq
 best=min((float(np.sum((np.array(VN)[q]-nr[0,k])**2)),k)for rev in (False,True)for shift in range(N)for k in [tuple(np.roll(np.arange(N)[::-1] if rev else np.arange(N),shift))])
 perm=np.array(best[1]);sr=sr[:,perm];nr=nr[:,perm]
 # Two distinct interpolated groin sewing rows; pelvis to thigh weight
 # blend in each limb only. Never mix R and L skin palettes below crotch.
 prev=q
 for t in (1/3,2/3):
  P=(1-t)*np.array(V)[q]+t*sr[0];PN=(1-t)*np.array(VN)[q]+t*nr[0];cur=[]
  for j in range(N):cur.append(add(P[j],PN[j],(1-t)*W[q[j]]+t*weights(**{'pelvis':.12,'thigh_'+s:.88})))
  link(prev,cur,s+'hip');prev=cur
 for i,(P,PN) in enumerate(zip(sr,nr)):
  if i<len(T):
   t=T[i][0];pl=.12*(1-smooth((t-.25)/.32));sh=.5*smooth((t-.76)/.24);ww=weights(**{'pelvis':pl,'thigh_'+s:(1-pl)*(1-sh),'shin_'+s:(1-pl)*sh})
  else:
   t=L[i-len(T)][0];sh=.5+.5*smooth(t/.25);ww=weights(**{'thigh_'+s:1-sh,'shin_'+s:sh})
  cur=[add(P[j],PN[j],ww)for j in range(N)];link(prev,cur,s+'leg');prev=cur
 for j in range(1,N-1):face(prev[0],prev[j],prev[j+1],s+'leg')
V=np.asarray(V);VN=np.asarray(VN);I=np.array(F);tags=np.asarray(tags);dense=np.asarray(W);J=np.argsort(dense,axis=1)[:,-4:][:,::-1];WT=np.take_along_axis(dense,J,axis=1);WT/=WT.sum(1)[:,None]
edge=defaultdict(list)
for i,t in enumerate(I):
 for a,b in zip(t,np.roll(t,-1)):edge[tuple(sorted((a,b)))].append((i,a<b))
assert all(len(x)==2 for x in edge.values()),sum(len(x)!=2 for x in edge.values())
adj=defaultdict(list)
for a,b in edge.values():
 i,s=a;j,t=b;adj[i].append((j,s==t));adj[j].append((i,s==t))
flips={0:False};stack=[0]
while stack:
 i=stack.pop()
 for j,k in adj[i]:
  f=bool(flips[i]^k)
  if j in flips:assert flips[j]==f
  else:flips[j]=f;stack.append(j)
assert len(flips)==len(I)
flip=np.array([flips[i]for i in range(len(I))]);I[flip]=I[flip][:,[0,2,1]]
vol=lambda v:float(np.einsum('ij,ij->i',v[I[:,0]],np.cross(v[I[:,1]],v[I[:,2]])).sum()/6.)
if vol(VN)<0:I=I[:,[0,2,1]]
np.savez_compressed(p/'v20-whole-garment-diagnostic.npz',vertices=V,neutral_vertices=VN,triangles=I,joints=J,weights=WT,tags=tags)
out=dict(closed_manifold=True,faces=len(I),neutral_volume=vol(VN),seated_volume=vol(V),adult_lengths=[43.5,43.],source_lower_sections=T+L,limitations='Crotch seam constructed, no core tissue circumference measured. No compression assumed. No asset acceptance; seat contact exact proof required.')
(p/'v20-whole-garment-topology-proof.json').write_text(json.dumps(out,indent=2));print(out,flush=True)
