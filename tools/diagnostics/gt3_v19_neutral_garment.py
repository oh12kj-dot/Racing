"""Anatomically separated neutral-cutter garment, structured shoulder seams.
No voxel fusion; identical source adult dimensions and seated reference bones.
Only upper garment candidate (pants/boots/head/gloves remain immutable)."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from collections import defaultdict
N=48;M=32
# Real source profile as authored in build_driver.py; centimeters.
TR=[(-.155,.050,.042,0),(-.133,.101,.077,.008),(-.103,.133,.108,.010),(-.07,.157,.128,.015),(0,.174,.139,.025),(.12,.169,.128,.025),(.25,.153,.112,.028),(.34,.151,.112,.03),(.44,.158,.123,.02),(.56,.169,.133,.02),(.68,.178,.135,.016),(.80,.184,.123,.02),(.89,.190,.110,.02),(.96,.182,.101,.014),(1.015,.155,.088,.009),(1.065,.124,.077,.006),(1.105,.086,.063,0),(1.14,.060,.052,0)]
U=[(.08,.055,.061,.014),(.17,.054,.059,.017),(.30,.051,.056,.018),(.46,.048,.053,.018),(.62,.046,.050,.021),(.76,.043,.047,.028),(.88,.044,.048,.075),(.96,.041,.044,.05),(.99,.039,.042,.04)]
F=[(.025,.040,.042,.045),(.10,.043,.045,.065),(.19,.046,.047,.05),(.30,.045,.047,.035),(.45,.041,.043,.03),(.60,.036,.039,.025),(.75,.032,.034,.018),(.90,.030,.029,.04),(1.05,.030,.027,0)]
B=lambda x:np.asarray(x)*[1.,-1.,1.]
def smooth(x):
 x=np.clip(x,0.,1.);return x*x*(3.-2.*x)
def span(a,b,rows):return [(a+(b-a)*t,100*y,100*z,f)for t,y,z,f in rows]
def rings(rows,n,hint=np.array([0.,1.,0.])):
 out=[]
 for i,(c,a,b,fold) in enumerate(rows):
  tangent=unit(rows[min(i+1,len(rows)-1)][0]-rows[max(i-1,0)][0]);u=unit(hint-tangent*np.dot(hint,tangent));w=unit(np.cross(tangent,u))
  for k in range(n):
   th=2*np.pi*k/n;wave=1+fold*(.62*np.sin(3*th+i*.83)+.25*np.sin(7*th-i*.27));out.append(c+u*a*np.cos(th)*wave+w*b*np.sin(th))
 return B(np.asarray(out)).reshape(len(rows),n,3)
def wvec(a):
 z=np.zeros(len(m.names))
 for k,v in a.items():z[m.names.index(k)]=v
 return z
def torso_w(pos):
 ns=['pelvis','spine_lower','spine_upper','chest'];ax=unit(r['neck']-r['pelvis']);q=np.dot(pos-r['pelvis'],ax);s=np.array([np.dot(r[n]-r['pelvis'],ax)for n in ns]);i=np.clip(np.searchsorted(s,q)-1,0,len(s)-2);z=smooth((q-s[i])/(s[i+1]-s[i]));W=wvec({ns[i]:1-z,ns[i+1]:z})
 # Anatomical shoulder seam extends across chest to clavicle, not lower waist.
 cl=.60*smooth((abs(pos[1])-9.)/10.)*smooth((pos[2]-34.)/12.);W=(1-cl)*W;W[m.names.index('clavicle_'+('R'if pos[1]<0 else'L'))]+=cl
 return W
def arm_w(s,row):
 if row<len(U):
  t=U[row][0];cl=.50*(1-smooth((t-.08)/.25));fore=.5*smooth((t-.78)/.22);return wvec({'clavicle_'+s:cl,'upperarm_'+s:(1-cl)*(1-fore),'forearm_'+s:(1-cl)*fore})
 t=F[row-len(U)][0];fore=.5+.5*smooth(t/.23);return wvec({'upperarm_'+s:1-fore,'forearm_'+s:fore})
pel=B(r['pelvis']);sh=B(r['neck']);tor=rings(span(pel,sh,TR),N)
vN=list(tor.reshape(-1,3));vS=list(tor.reshape(-1,3));WW=[torso_w(x)for x in vS];faces=[];tags=[]
def tri(i,j,k,tag):faces.append([int(i),int(j),int(k)]);tags.append(tag)
def ringid(row,k):return row*N+k%N
holes={'R':0,'L':24} # B() reflects Blender +Y to UE -Y
for i in range(len(TR)-1):
 for k in range(N):
  if 11<=i<15 and any((k-c+6)%N<12 for c in holes.values()):continue
  a,b,c,d=ringid(i,k),ringid(i,k+1),ringid(i+1,k),ringid(i+1,k+1);tri(a,b,d,'T');tri(a,d,c,'T')
# Torso ends capped, lower cap diagnostic only (pants not replaced).
for k in range(1,N-1):tri(0,k+1,k,'T');tri(ringid(len(TR)-1,0),ringid(len(TR)-1,k),ringid(len(TR)-1,k+1),'T')
for s,c in holes.items():
 sg=-1 if s=='R'else 1;origA=B(r['upperarm_'+s]);origB=B(r['forearm_'+s]);origC=B(r['hand_'+s]);dir1=np.array([0.,-sg*.707106781,-.707106781]);dir2=unit(np.array([.25,-sg*.63,-.735]));neutralB=origA+dir1*33.9;neutralC=neutralB+dir2*27.2
 nrow=rings(span(origA+(sh-origA)*.035,neutralB,U)+span(neutralB,neutralC,F),M)
 srow=rings(span(origA+(sh-origA)*.035,origB,U)+span(origB,origC,F),M)
 # Rectangular source torso aperture, exactly 32 perimeter vertices.
 seq=[ringid(11,k)for k in range(c-6,c+7)]+[ringid(i,c+6)for i in range(12,16)]+[ringid(15,k)for k in range(c+5,c-7,-1)]+[ringid(i,c-6)for i in range(14,11,-1)]
 assert len(seq)==M and len(set(seq))==M
 A=np.array([vN[k]for k in seq]);cands=[]
 for rev in (False,True):
  ids=np.arange(M)[::-1]if rev else np.arange(M)
  for shift in range(M):
   perm=np.roll(ids,shift);cands.append((float(np.sum((A-nrow[0,perm])**2)),perm))
 _,perm=min(cands,key=lambda z:z[0]);nrow=nrow[:,perm];srow=srow[:,perm]
 # Retain one shared shoulder boundary, two smooth deltoid bridge rows.
 prev=seq
 for f in (1./3,2./3):
  arrN=(1-f)*A+f*nrow[0];arrS=(1-f)*np.array([vS[k]for k in seq])+f*srow[0];st=len(vN);vN.extend(arrN);vS.extend(arrS);WW.extend([(1-f)*WW[k]+f*arm_w(s,0)for k in seq]);cur=list(range(st,st+M))
  for k in range(M):j=(k+1)%M;tri(prev[k],prev[j],cur[j],s+'J');tri(prev[k],cur[j],cur[k],s+'J')
  prev=cur
 for i,(an,as0) in enumerate(zip(nrow,srow)):
  st=len(vN);vN.extend(an);vS.extend(as0);WW.extend([arm_w(s,i)]*M);cur=list(range(st,st+M))
  for k in range(M):
   j=(k+1)%M;tri(prev[k],prev[j],cur[j],s);tri(prev[k],cur[j],cur[k],s)
  prev=cur
 for k in range(1,M-1):tri(prev[0],prev[k],prev[k+1],s)
V=np.asarray(vS);VN=np.asarray(vN);I=np.asarray(faces);tags=np.array(tags);dense=np.asarray(WW)
# Orient connected manifold consistently, with all boundary edges shared.
edge=defaultdict(list)
for i,t in enumerate(I):
 for a,b in zip(t,np.roll(t,-1)):edge[tuple(sorted((a,b)))].append((i,a<b))
bad=[k for k,x in edge.items()if len(x)!=2];assert not bad,len(bad)
adj=defaultdict(list)
for a,b in edge.values():
 i,s=a;j,t=b;adj[i].append((j,s==t));adj[j].append((i,s==t))
flips={0:False};stack=[0]
while stack:
 i=stack.pop()
 for j,k in adj[i]:
  need=bool(flips[i]^k)
  if j in flips:
   assert flips[j]==need
  else:flips[j]=need;stack.append(j)
assert len(flips)==len(I)
flip=np.array([flips[i]for i in range(len(I))]);I[flip]=I[flip][:,[0,2,1]]
vol=lambda v:float(np.einsum('ij,ij->i',v[I[:,0]],np.cross(v[I[:,1]],v[I[:,2]])).sum()/6.)
if vol(VN)<0:I=I[:,[0,2,1]]
J=np.argsort(dense,axis=1)[:,-4:][:,::-1];WT=np.take_along_axis(dense,J,axis=1);WT/=WT.sum(1)[:,None]
print('manifold',len(V),len(I),'neutral/seated signed volume',vol(VN),vol(V),'neutral body bbox',VN.min(0),VN.max(0),flush=True)
data=dict(vertices=V,neutral_vertices=VN,triangles=I,joints=J,weights=WT,tags=tags);np.savez_compressed(p/'gt3-v19-neutral-garment-candidate.npz',**data)
proof=dict(vertices=len(V),faces=len(I),closed_manifold=True,neutral_signed_volume=vol(VN),seated_signed_volume=vol(V),skeleton_bones=len(m.names),source_upper_arm_cm=33.9,source_forearm_cm=27.2,limits='Upper garment only with explicit 32-vertex shoulder seams; pants/boots/head/gloves not yet integrated, no voxel fusion. Exact source adult torso/sleeve radii and lengths, source old fused garment excluded.')
(p/'gt3-v19-neutral-garment-topology-proof.json').write_text(json.dumps(proof,indent=2))
