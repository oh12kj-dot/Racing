"""Conservative localized HP7 outline-based helmet shell correction, same topology/UV/rig."""
import json,hashlib,sys
from pathlib import Path
from collections import defaultdict
import numpy as np
from scipy.interpolate import PchipInterpolator
from scipy.spatial import ConvexHull
from road_v2_geometry import TriangleHash,load_export
D=Path('target/driver-redesign-20261229/official-base-human-cc0')
src=D/'helmet-studio-realstyle-v6-gear.npz';a=np.load(src)
assert hashlib.sha256(src.read_bytes()).hexdigest()=='5901bb352dadf032f35bef799ff3ac7054299ec0917eec6ae9e4dc5d92e8df21'
b=np.load(D/'official-male-178-calibrated-v3.npz')
P=a['vertices'];T=a['triangles'];M=a['materials'];J=a['joints'];W=a['weights'];U=a['uv']
head=list(a['names']).index('head');hm=np.all((J[T]==head)|(W[T]<1e-8),axis=(1,2));hv=np.unique(T[hm]);old=P[T[hm]]
lo=old.min((0,1));hi=old.max((0,1));H=hi[2]-lo[2];ctr=np.array([-7.524441,0,74.74703253])+[8.114664537,0,.4670070548]
h=(P[:,2]-lo[2])/H
# Conservative mid of front/rear photo interval; no lower jaw X or Z change.
scale=PchipInterpolator([0,.05,.10,.15,.25,.35,.37],[.88,.85,.872,.904,.949,.988,1.])
low=hv[(h[hv]<.37)]
new=P.copy()
# Protect measured near-neck posterior-lateral lip from the v6 baseline.
# Keep the original posterior-lateral surface to h=.045 and blend into taper
# above .10, while lateral apex/front can taper at the bottom.
c0=ctr[0]+2.4
xw=np.clip((P[low,0]-(c0-2.0))/4.0,0,1);xw=xw*xw*(3-2*xw)
zw=np.clip((h[low]-.045)/.065,0,1);zw=zw*zw*(3-2*zw)
w0=xw+(1-xw)*zw
new[low,1]*=1-(1-scale(np.clip(h[low],0,.37)))*w0
# Restore exact original lower lip physical thickness, not merely scaled thickness.
rim_faces=hm&(M==2)&(P[T,2].max(1)<lo[2]+1e-5)
rim_ids=np.unique(T[rim_faces]);groups=defaultdict(list)
for i in rim_ids:groups[tuple(np.round(U[i],8))].append(i)
thickness=[]
center=ctr.copy();center[0]+=2.4
for ids in groups.values():
    coords=np.unique(np.round(P[ids],8),axis=0)
    if len(coords)!=2:continue
    rr=np.linalg.norm(coords[:,:2]-center[:2],axis=1);o=coords[rr.argmax()];inn=coords[rr.argmin()]
    oi=[i for i in ids if np.linalg.norm(P[i]-o)<1e-6];ii=[i for i in ids if np.linalg.norm(P[i]-inn)<1e-6]
    if not oi or not ii:continue
    delta0=P[ii[0]]-P[oi[0]];delta1=new[ii[0]]-new[oi[0]];size=np.linalg.norm(delta0)
    if size<1e-5 or np.linalg.norm(delta1)<1e-5:continue
    target=new[oi[0]]+delta1/np.linalg.norm(delta1)*size
    new[ii]=target;thickness.append([size,float(np.linalg.norm(target-new[oi[0]]))])
# Rear crown only. Smooth z-varying rear half compression; no movement forward
# of the actual radial center, or near the optical opening. Clamp to old V6 hull.
ratio=PchipInterpolator([.73,.75,.80,.85,.90,.95,.985,1.],[0,.06,.16,.25,.32,.36,.36,.36])
cs=PchipInterpolator([-12.5,-10.1,-6.9,-2.7,1.8,5.9,9.6,12.5,14.05],[2.4,2.6,1.6,.4,-.2,-.2,-.8,-1.8,-3.])
eq=ConvexHull(P[hv]).equations
rear=hv[h[hv]>.73]
for i in rear:
    z=P[i,2]-ctr[2];c=ctr[0]+float(cs(np.clip(z,-12.5,14.05)))
    if P[i,0]>=c:continue
    # Positive derivative in each ring: no per-vertex hull-clamp inversion.
    new[i,0]=c+(P[i,0]-c)*(1-float(ratio(np.clip(h[i],.73,1.))))
# Livery UV and equipment must be exact; visor and the eye-opening shell ring unchanged.
assert np.array_equal(new[T[~hm]],P[T[~hm]])
assert np.array_equal(new[T[M==7]],P[T[M==7]])
changed=np.linalg.norm(new-P,axis=1)>1e-10
ct=hm&changed[T].any(1)
assert not np.any(changed & ~np.isin(np.arange(len(P)),hv))
# Exact anatomy surface intersection and changed region clearance.
body=b['vertices'][b['triangles'][b['body_triangle_mask']]];body=body[body[:,:,2].max(1)>56]
BH=TriangleHash(body,cell=2)
oldhits=len(BH.intersection_pairs(P[T[hm]]));newhits=len(BH.intersection_pairs(new[T[hm]]))
# Triangle-pair distance exact if within search radius: point-face, edge-edge.
def point_seg(p,a,b):
    d=b-a;den=np.einsum('ij,ij->i',d,d);f=np.clip(np.divide(np.einsum('ij,ij->i',p-a,d),den,out=np.zeros_like(den),where=den>1e-20),0,1)
    return np.linalg.norm(p-a-f[:,None]*d,axis=1)
def point_tri(p,B):
    a,b,c=B[:,0],B[:,1],B[:,2];u=b-a;v=c-a;n=np.cross(u,v);nn=np.einsum('ij,ij->i',n,n);x=p-a
    signed=np.divide(np.einsum('ij,ij->i',x,n),nn,out=np.zeros_like(nn),where=nn>1e-20)
    pr=x-signed[:,None]*n
    d00=np.einsum('ij,ij->i',u,u);d01=np.einsum('ij,ij->i',u,v);d11=np.einsum('ij,ij->i',v,v)
    d20=np.einsum('ij,ij->i',pr,u);d21=np.einsum('ij,ij->i',pr,v);den=d00*d11-d01*d01
    a1=np.divide(d11*d20-d01*d21,den,out=np.zeros_like(den),where=den>1e-20)
    b1=np.divide(d00*d21-d01*d20,den,out=np.zeros_like(den),where=den>1e-20)
    inside=(a1>=0)&(b1>=0)&(a1+b1<=1)&(den>1e-20)
    d=np.minimum.reduce([point_seg(p,a,b),point_seg(p,b,c),point_seg(p,c,a)])
    d[inside]=np.abs(signed[inside])*np.sqrt(nn[inside]);return d
def edge_edge(a,b,c,d):
    u=b-a;v=d-c;w=a-c
    A=np.einsum('ij,ij->i',u,u);B=np.einsum('ij,ij->i',u,v);C=np.einsum('ij,ij->i',v,v);D=np.einsum('ij,ij->i',u,w);E=np.einsum('ij,ij->i',v,w);den=A*C-B*B
    s=np.divide(B*E-C*D,den,out=np.zeros_like(den),where=den>1e-20)
    t=np.divide(A*E-B*D,den,out=np.zeros_like(den),where=den>1e-20)
    ok=(den>1e-20)&(s>=0)&(s<=1)&(t>=0)&(t<=1)
    out=np.full(len(a),np.inf);out[ok]=np.linalg.norm(w[ok]+s[ok,None]*u[ok]-t[ok,None]*v[ok],axis=1)
    return np.minimum.reduce([out,point_seg(a,c,d),point_seg(b,c,d),point_seg(c,a,b),point_seg(d,a,b)])
def pair_dist(A,B):
    ret=np.full(len(A),np.inf)
    for i in range(3):
        ret=np.minimum(ret,point_tri(A[:,i],B));ret=np.minimum(ret,point_tri(B[:,i],A))
        for j in range(3):ret=np.minimum(ret,edge_edge(A[:,i],A[:,(i+1)%3],B[:,j],B[:,(j+1)%3]))
    return ret
def clearance(points,faces,radius=3.0):
    Q=points[faces];aa=[];bb=[]
    for i,t in enumerate(Q):
        ids=BH.query(t.min(0)-radius,t.max(0)+radius)
        if len(ids):aa.extend([i]*len(ids));bb.extend(ids)
    if not aa:return dict(min_cm=None,lower_bound_cm=radius,pairs=0)
    aa=np.asarray(aa);bb=np.asarray(bb);best=np.inf;bestpair=None
    for j in range(0,len(aa),30000):
        ix=aa[j:j+30000];iy=bb[j:j+30000]
        ds=pair_dist(Q[ix],body[iy]);k=np.argmin(ds)
        if ds[k]<best:best=float(ds[k]);bestpair=[int(ix[k]),int(iy[k])]
    return dict(min_cm=best if best<=radius else None,lower_bound_cm=radius if best>radius else None,pairs=len(aa),pair=bestpair)
lower=ct&(P[T,2].max(1)<=lo[2]+.39*H);posterior=ct&~lower
dist={}
for label,mask in [('lower',lower),('posterior_crown',posterior)]:
    dist[label]={'before':clearance(P,T[mask]),'after':clearance(new,T[mask])}
oldn=np.cross(old[:,1]-old[:,0],old[:,2]-old[:,0]);newt=new[T[hm]];newn=np.cross(newt[:,1]-newt[:,0],newt[:,2]-newt[:,0])
area_old=np.linalg.norm(oldn,axis=1);area_new=np.linalg.norm(newn,axis=1)
dot=np.einsum('ij,ij->i',oldn,newn)
outward=float(np.max(new[hv]@eq[:,:3].T+eq[:,3]))
mask_rev=np.flatnonzero(dot<=0);print("REVERSED REGIONS",[(int(M[np.flatnonzero(hm)[i]]),np.round(old[i].mean(0),4).tolist())for i in mask_rev])
for label,ma in [("lower",lower),("posterior_crown",posterior)]:
 q=dist[label]["after"];i,j=q.get("pair",[0,0]);print("MIN PAIR",label,"shell",np.round(new[T[ma][i]],4),"body",np.round(body[j],4))
# The viewcone proof from v6 is unchanged analytically: optical panel and shell
# around it untouched; test actual rays again to rule out new lower/crown occlusion.
def ray(o,d,tt):
 e1=tt[:,1]-tt[:,0];e2=tt[:,2]-tt[:,0];h=np.cross(d,e2);det=np.einsum('ij,ij->i',e1,h);ok=abs(det)>1e-10
 inv=np.divide(1,det,out=np.zeros_like(det),where=ok);s=o-tt[:,0];u=np.einsum('ij,ij->i',s,h)*inv;q=np.cross(s,e1);v=q@d*inv;t=np.einsum('ij,ij->i',e2,q)*inv
 hit=t[ok&(u>=-1e-8)&(v>=-1e-8)&(u+v<=1+1e-8)&(t>1e-6)]
 return float(hit.min())if len(hit)else None
rays=[]
for eye in [1,2]:
 o=b['vertices'][b['connected_component_ids']==eye].mean(0)
 for yaw in [-30,-15,0,15,30]:
  for pitch in [-15,0,15]:
   y,z=np.radians([yaw,pitch]);d=np.array([np.cos(z)*np.cos(y),np.cos(z)*np.sin(y),np.sin(z)])
   vals={str(k):ray(o,d,new[T[hm&(M==k)]])for k in [2,6,7]};hit=sorted((v,k)for k,v in vals.items()if v is not None)
   rays.append(dict(eye=eye,yaw=yaw,pitch=pitch,first_visor=bool(hit and hit[0][1]=='7'),hits=vals))
report=dict(source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),changed_vertices=int(sum(changed)),changed_faces=int(sum(ct)),max_lower_Y_delta_cm=float(abs(new[low,1]-P[low,1]).max()),max_crown_X_delta_cm=float(abs(new[rear,0]-P[rear,0]).max()),old_dims_cm=np.ptp(P[hv],axis=0).tolist(),new_dims_cm=np.ptp(new[hv],axis=0).tolist(),old_hull_max_outward_cm=outward,head_neck_crossings=[oldhits,newhits],min_clearance_cm=dist,lower_rim_thickness_pairs=len(thickness),lower_rim_max_thickness_delta_cm=float(np.max(np.abs(np.diff(thickness,axis=1))))if thickness else None,eye_rays=rays,eye_rays_first_visor=sum(r["first_visor"]for r in rays),face_normal_reversal_count=int(sum(dot<=0)),min_area_ratio=float(np.min(area_new/area_old)),unchanged_visor=True,unchanged_nonhead_gear=True,unchanged_UV_topology_skin_weights=True,limitation='Local visual shape approximation from manufacturer photos, actual anatomy/skin geometry proof, not OEM protective CAD/certification.')
print(json.dumps({k:v for k,v in report.items()if k!='eye_rays'},indent=2))
(D/'helmet-studio-realstyle-v8-shape-proof.json').write_text(json.dumps(report,indent=2))
if newhits or outward>1e-6 or sum(dot<=0) or not all(r["first_visor"]for r in rays) or (dist['lower']['after']['min_cm'] is not None and dist['lower']['after']['min_cm']<dist['lower']['before']['min_cm']-.03):raise SystemExit('REJECTED')
# Actual collision verification of affected geometry only in unchanged saved
# representative Crest and Formula head poses and latest hard source.
sys.path.insert(0,str(D.parent.resolve()))
from gt3_allfit_rest_screen import read_gt3
def hit(A,B):
 lo=A.min((0,1));hi=A.max((0,1));B=B[(B.max(1)>=lo).all(1)&(B.min(1)<=hi).all(1)]
 return int(len(TriangleHash(B,cell=3).intersection_pairs(A)))if len(B)else 0
_,_,_,_,_,gt=read_gt3(D.parent/'runtime-gt3-allfit-export/cockpit.allfit.0.bin')
cg=np.load(D/'cc0-crest-final-operator-package-candidate.npz')
crest={k:gt[k]for k in ['body','glass','roll_cage','cockpit_floor','cabin_sill_join']}
crest['latest_corrected_cabin_and_bucket']=np.concatenate([cg[k]for k in cg.files if cg[k].ndim==3])
_,fo=load_export(D.parent/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin')
formula={'original_native_cabin_halo':fo[1],'latest_continuous_section_candidate':np.load(D/'cc0-ax26-clothed-v3-continuous-inner-section-candidate.npz')['hard']}
proof={}
for label,ps,parts in [('crest','cc0-crest-continuous-final-absolute-pose.json',crest),('ax26','cc0-ax26-continuous-cervical-one-proof.json',formula)]:
 pose=json.loads((D/ps).read_text())['pose']['head'];R=np.asarray(pose['rotation_from_reference']);X=np.asarray(pose['position_cm'])
 rest=a['rest_positions'][head]
 oldp=(P[T[ct]]-rest)@R.T+X;newp=(new[T[ct]]-rest)@R.T+X
 proof[label]={k:[hit(oldp,v),hit(newp,v)]for k,v in parts.items()}
print('actual changed region hard',proof)
report['actual_changed_shape_hard']=proof
if any(v[1]for d in proof.values()for v in d.values()):
 (D/'helmet-studio-realstyle-v8-shape-proof.json').write_text(json.dumps(report,indent=2));raise SystemExit('HARD REJECTED')
out=D/'helmet-studio-realstyle-v8-gear.npz';np.savez_compressed(out,**{**{k:a[k]for k in a.files},'vertices':new})
report['output_sha256']=hashlib.sha256(out.read_bytes()).hexdigest();report['livery_sha256']=hashlib.sha256((D/'helmet-studio-crimson-carbon-livery-v7.png').read_bytes()).hexdigest()
(D/'helmet-studio-realstyle-v8-shape-proof.json').write_text(json.dumps(report,indent=2))
print('PASS',report['output_sha256'])
