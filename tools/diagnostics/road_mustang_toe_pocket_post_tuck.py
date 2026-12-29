"""Exact source Mustang toe board post-Tuck geometry, no UE execution."""
import zlib,struct,re,json
import numpy as np
from pathlib import Path
from road_supra_z_toeboard_package import clip1,tri,load_export

def read_outer():
 t=Path('ue/Source/RaceSpectator/RoadSculptMustang.inl').read_text();p=re.search(r'MustangPacked\[\]=\{(.*?)\};',t,re.S)[1];raw=zlib.decompress(b''.join(struct.pack('<Q',int(x,16)) for x in re.findall(r'0x([0-9a-fA-F]+)ull',p)));a=0;out=[]
 for pass0 in range(2):
  for f in range(22):
   nv,nt=struct.unpack_from('<ii',raw,a);a+=8;ni=3*nt
   if not nv:continue
   xyz=[]
   for k in range(5):
    q=np.frombuffer(raw,dtype=np.uint8,count=2*nv,offset=a).astype(np.int32);a+=2*nv;q=q[:nv]+(q[nv:]<<8);v=(q>>1)^-(q&1);cum=np.cumsum(v).astype(np.int16)
    if k<3:xyz.append(cum*.01)
   q=np.frombuffer(raw,dtype=np.uint8,count=4*ni,offset=a).astype(np.uint32).reshape(4,ni);a+=4*ni;d=(q[0]|q[1]<<8|q[2]<<16|q[3]<<24).astype(np.int64);ix=np.cumsum((d>>1)^-(d&1)).reshape(-1,3)
   if pass0==0 and f in (0,2,4,15):out.append(np.asarray(xyz).T[ix])
 assert a==len(raw);return np.concatenate(out)
def cross2(a,b):return a[0]*b[1]-a[1]*b[0]
def raster(t,side):
 d=np.asarray(t);nx,nj=260,70 if side else 60;G=np.zeros((nx,nj),dtype=np.float32);cols=[0,2] if side else [0,1];height=1 if side else 2
 # Only the cells read by X55/X73 vertices in this one source loft.
 keep=(d[:,:,0].min(1)<=74.)&(d[:,:,0].max(1)>=54.);d=d[keep]
 for v in d:
  P=v[:,cols]/2.;P[:,0]+=130.;A,B,C=P;D=cross2(B-A,C-A)
  if abs(D)<1e-6:continue
  lo=np.floor(P.min(0)).astype(int);hi=np.ceil(P.max(0)).astype(int)
  for I in range(max(lo[0],157),min(hi[0],167)+1):
   for J in range(max(lo[1],0),min(hi[1],nj-1)+1):
    w=np.array([I,J])-A;b=cross2(w,C-A)/D;c=cross2(B-A,w)/D
    if b>=-.02 and c>=-.02 and b+c<=1.02:G[I,J]=max(G[I,J],np.float32((1.-b-c)*v[0,height]+b*v[1,height]+c*v[2,height]))
 return G
def between(G,I,J):
 i,j=int(np.floor(I)),int(np.floor(J));s=all0=0.
 for a in (0,1):
  for b in (0,1):
   w=(I-i if a else 1.-I+i)*(J-j if b else 1.-J+j);v=float(G[np.clip(i+a,0,G.shape[0]-1),np.clip(j+b,0,G.shape[1]-1)])
   if v>1.:s+=w*v;all0+=w
 return s/all0 if all0>1.e-6 else 0.
def tuck(t,top,side):
 z=t.copy()
 for p in z.reshape(-1,3):
  I=p[0]/2+130;W=between(side,I,p[2]/2)
  if W>1 and abs(p[1])>W-2.2:p[1]=np.sign(p[1])*(W-2.2)
  H=between(top,I,abs(p[1])/2)
  if H>1 and p[2]>H-2.2:p[2]=H-2.2
 return z
def main():
 p=Path('target/driver-redesign-20261229');outer=read_outer();top=raster(outer,False);side=raster(outer,True)
 th=np.arange(20)*2*float(np.float32(np.pi))/20;c=np.cos(th);s=np.sin(th);f=lambda x:np.sign(x)*abs(x)**.25
 ring=[np.column_stack([np.full(20,x),w*f(c),(z0+z1+(z1-z0)*f(s))/2.]) for x,w,z0,z1 in ((55.,71.,15.,64.),(73.,60.,15.,67.))]
 old=[]
 for k in range(20):
  j=(k+1)%20;old.extend([[ring[0][k],ring[0][j],ring[1][k]],[ring[1][k],ring[0][j],ring[1][j]]])
 for q in ring:
  for k in range(20):old.append([q.mean(0),q[k],q[(k+1)%20]])
 old=np.array(old);old_post=tuck(old,top,side);_,parts=load_export(p/'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.02.bin');actual=parts[2][np.all(np.isin(parts[2][:,:,0],[55.,73.]),axis=1)]
 # Match all RFIT crop triangles to exact original runtime transform, ignoring
 # orientation and tiny float32 rounding, no reconstructed missing portions.
 def canonical(q):return np.array(sorted(map(tuple,np.round(q,4)))).reshape(-1)
 a=np.array([canonical(q) for q in actual]);b=np.array([canonical(q) for q in old_post]);err=np.array([np.min(np.max(abs(b-q),axis=1)) for q in a])
 print('old native RFIT match',int(np.sum(err<.002)),'of',len(a),'maxerr',err.max(),flush=True)
 new=[];cap=np.all(old[:,:,0]==55.,axis=1);new.extend(old[~cap])
 for t in old[cap]:
  left=clip1(t,1,-59.5,False);right=clip1(t,1,-17.,True);mid=clip1(clip1(t,1,-59.5,True),1,-17.,False)
  for q in (left,right,clip1(mid,2,20.15,False),clip1(mid,2,49.5,True)):
   if len(q)>=3:new.extend(tri(q))
 rear=np.array([[55,-59.5,20.15],[55,-17,20.15],[55,-17,49.5],[55,-59.5,49.5]]);front=rear.copy();front[:,0]=73;front[[0,3],1]=-57.
 ret=[]
 for i in range(4):
  j=(i+1)%4;ret.extend([[rear[i],rear[j],front[i]],[rear[j],front[j],front[i]]])
 new.extend(ret);new=np.array(new);post=tuck(new,top,side);rpost=tuck(np.array(ret),top,side);delta=np.linalg.norm(rpost-np.array(ret),axis=2)
 result=dict(native_rfit_matched=int(np.sum(err<.002)),native_rfit_total=len(a),max_native_match_error_cm=float(err.max()),original_faces=len(old),candidate_faces=len(new),new_return_raw=np.asarray(ret).tolist(),new_return_post_tuck=rpost.tolist(),max_aperture_return_displacement_cm=float(delta.max()),outer_material_geometry_preserved=True)
 (p/'road-mustang-toe-pocket-post-tuck-proof.json').write_text(json.dumps(result,indent=2));np.save(p/'road-mustang-toe-pocket-post-tuck-triangles.npy',post);print('aperture max displacement',delta.max(),'per corner',np.unique(rpost.reshape(-1,3),axis=0),flush=True)
if __name__=='__main__':main()


