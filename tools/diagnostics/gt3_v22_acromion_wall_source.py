"""Read-only posterior-wall/acromion geometry diagnosis on frozen V22."""
from road_v22_cayman_true_neutral import *
from scipy.spatial import ConvexHull
v=V;F=G;t=v[F];hh=json.loads((p/'v22-single-adult-whole-neutral-proof.json').read_text());zA=hh['acromial_height']-hh['hip_center_height']
def section(z):
 d=t[:,:,2]-z;pts=[]
 for k in range(3):
  j=(k+1)%3;ok=d[:,k]*d[:,j]<0;a=t[ok,k];b=t[ok,j];u=(z-a[:,2])/(b[:,2]-a[:,2]);pts.extend((a+u[:,None]*(b-a))[:,:2])
 return np.asarray(pts)
out={}
for z in [float(hh['crotch_height']-hh['hip_center_height']),-1.67597,0.,15.503,30.,35.,39.1,44.,48.,50.8589,zA,54.0718,60.]:
 q=section(z);central=q[abs(q[:,1])<=15.] if len(q) else q
 out[str(z)]=dict(posterior=float(central[:,0].min()),anterior=float(central[:,0].max()),lateral=float(abs(q[:,1]).max()))if len(central)else None
print(out,flush=True)
# Actual lateral outer skin around canonical external acromion point at X0.
for s in [-1,1]:
 A=np.array([0.,s*21.085,zA]);tri=t;d0=np.array([0.,s,0.]);a,b=tri[:,1]-tri[:,0],tri[:,2]-tri[:,0];h=np.cross(d0,b);det=np.einsum('ij,ij->i',a,h);valid=abs(det)>1.e-9;iv=np.divide(1.,det,out=np.zeros_like(det),where=valid);q=A-tri[:,0];u=iv*np.einsum('ij,ij->i',q,h);r=np.cross(q,a);vv=iv*(r@d0);tau=iv*np.einsum('ij,ij->i',b,r);hits=tau[valid&(u>=0)&(vv>=0)&(u+vv<=1)];print('A actual y ray',s,sorted(hits.tolist())[-8:],flush=True)
(p/'v22-acromion-wall-source-geometry.json').write_text(json.dumps(out,indent=2))
