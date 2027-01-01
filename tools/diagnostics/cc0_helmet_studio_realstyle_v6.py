"""One original smooth racing helmet surface using real full-face reference proportions.
Design envelope is constrained inside previously proven fitted helmet convex hull.
Geometry visual only, not manufacturing or protective certification."""
from pathlib import Path
import json,math,hashlib,numpy as np
from scipy.interpolate import PchipInterpolator
from scipy.spatial import ConvexHull
from PIL import Image
from road_v2_geometry import TriangleHash
D=Path("target/driver-redesign-20261229/official-base-human-cc0")
old=np.load(D/"helmet-corrected-gear-v3.npz")
current=np.load(D/"official-male-gear-final-boot-entry-v3.npz")
b=np.load(D/"official-male-178-calibrated-v3.npz")
head=list(old["names"]).index("head")
ctr=np.array([-7.524441,0,74.74703253])+[8.114664537,0,.4670070548]
P=old["vertices"];T=old["triangles"];M=old["materials"]
old_mask=np.isin(M,[2,6,7]); hull=ConvexHull(P[np.unique(T[old_mask])])
eq=hull.equations
rows=np.array([[-12.5,10.1,12.4,2.4],[-10.1,11.6,14.5,2.6],[-6.9,12.2,14.7,1.6],[-2.7,12.4,14.3,.4],[1.8,12.3,14.3,-.2],[5.9,11.4,13.7,-.2],[9.6,9.3,11.5,-.8],[12.5,6.1,8.1,-1.8],[14.05,0,0,-3]])
S=PchipInterpolator(rows[:,0],rows[:,1:],axis=0)
def unit(q):return q/max(np.linalg.norm(q),1e-12)
def low(th):return -.9+.42*(1-np.cos(th))-.65*np.exp(-(th/.18)**2)
def high(th):return 5.5-.42*(1-np.cos(th))
A=1.22 # physical eye port half angle
def clamp(q,offset=0):
    # Preserve overall proven shell/visor/trim envelope; contract radially only if needed.
    c=np.array([ctr[0]+float(S(np.clip(q[2]-ctr[2],-12.5,14.05))[2]),0,q[2]])
    d=q-c;a=eq[:,:3]@d;k=eq[:,:3]@c+eq[:,3]+offset
    valid=a>1e-10
    s=min(1.,float(np.min(-k[valid]/a[valid]))) if np.any(valid) else 1.
    if s<0:raise RuntimeError("hull center outside at "+str(q))
    return c+max(0,s)*d
# Two recessed, unbranded chin channels and two small top channels.
def ventfield(th,z):
    k=abs(th)
    # recessed elliptical slots; smooth depression; dark center
    q=((k-.34)/.21)**2+((z+4.8)/.70)**2
    q2=((k-.44)/.17)**2+((z-9.5)/.80)**2
    rr=min(q,q2)
    return .12*max(0,1-rr)**2,rr
def surface(th,z,delta=0,vents=True):
    w,x,sh=S(z);c=np.cos(th);s=np.sin(th)
    if z>12.5:
        rr=np.sqrt(max(0.,1-((z-12.5)/(14.05-12.5))**2))
        w=6.1*rr;x=8.1*rr
    q=ctr+np.array([sh+x*c*(.985+.055*c),w*s,min(z,14.05-2e-6)])
    radial=unit(np.array([q[0]-ctr[0]-sh,q[1],0.]))
    depression,_=ventfield(th,z) if vents else (0.,2)
    q=q+(delta-depression)*radial
    return clamp(q,0)
PV=[];UV=[];FT=[];MT=[]
def vert(q,uv):
    PV.append(q);UV.append(uv);return len(PV)-1
def tri(i,j,k,m):
    q=np.asarray([PV[x] for x in [i,j,k]])
    if np.linalg.norm(np.cross(q[1]-q[0],q[2]-q[0]))>1e-8:
        FT.append([i,j,k]);MT.append(m)
def quad(i,j,k,l,m):
    tri(i,j,k,m);tri(i,k,l,m)
def uv(th,z):return [(th+np.pi)/(2*np.pi),(z+12.5)/26.9]
def V(th,z,delta=0,vents=True):return vert(surface(th,z,delta,vents),uv(th,z))
# Regular angular strips with exact aperture side vertices; continuous crown rows.
theta=np.unique(np.r_[np.linspace(-np.pi,np.pi,97),-A,A])
segments=[('chin',15),('port',9),('crown',21)]
grid=[]
for part,n in segments:
    gg=[]
    for i in range(n+1):
        t=i/n;rr=[]
        for th in theta:
            l,h=low(th),high(th)
            z=((-12.5)*(1-t)+l*t if part=='chin' else l*(1-t)+h*t if part=='port' else h*(1-t)+14.05*t)
            rr.append(V(th,z))
        gg.append(rr)
    gg=np.asarray(gg);grid.append(gg)
    for i in range(n):
        for j in range(len(theta)-1):
            th=(theta[j]+theta[j+1])/2
            if part=='port' and abs(th)<A:continue
            z=(np.asarray(PV[gg[i,j]])[2]+np.asarray(PV[gg[i+1,j]])[2])/2-ctr[2]
            _,vf=ventfield(th,z)
            mat=6
            # outward winding for canonical right-handed XYZ
            quad(gg[i,j],gg[i,j+1],gg[i+1,j+1],gg[i+1,j],mat)
# 4mm lower edge and eye aperture liner; true fit and 3mm optical shield.
def lip(path,delta=.35):
    for (th0,z0),(th1,z1) in zip(path,path[1:]):
        i,j=V(th0,z0),V(th1,z1)
        k,l=V(th1,z1,-delta),V(th0,z0,-delta)
        quad(i,j,k,l,2)
lip([(th,-12.5) for th in theta],.4)
aa=theta[(theta>=-A-1e-6)&(theta<=A+1e-6)]
lip([(th,low(th))for th in aa])
lip([(th,high(th))for th in aa][::-1])
lip([(-A,z)for z in np.linspace(low(-A),high(-A),10)])
lip([(A,z)for z in np.linspace(high(A),low(A),10)])
# Shield flush with aperture; extend 2.5mm in axial height for concealed gasket,
# use 3mm optical slab. Old convex hull limits any protrusion.
vs=np.linspace(-1.41,1.41,65)
shields=[]
for t in np.linspace(0,1,13):
    rr=[]
    for th in vs:
        q=np.clip((abs(th)-1.18)/.23,0,1);s=q*q*(3-2*q)
        z=((low(th)-.24)*(1-t)+(high(th)+.24)*t)*(1-s)+(2.5+1.0*(2*t-1))*s
        d0=.24+.20*s
        rr.append((V(th,z,d0,False),V(th,z,d0-.30,False)))
    shields.append(rr)
shields=np.asarray(shields)
for i in range(12):
    for j in range(len(vs)-1):
        a0,b0,c0,d0=shields[i,j],shields[i,j+1],shields[i+1,j+1],shields[i+1,j]
        quad(a0[0],b0[0],c0[0],d0[0],7)
        quad(d0[1],c0[1],b0[1],a0[1],7)
for seq in [shields[0],shields[-1][::-1],shields[:,0][::-1],shields[:,-1]]:
    for a0,b0 in zip(seq,seq[1:]):quad(a0[0],b0[0],b0[1],a0[1],7)
# Partition the original recessed exact shell facets by continuous oval material boundary.
# That preserves the physical surface exactly and removes the v5 overlay z-fighting.
def clip(poly,fn,sgn):
    if len(poly)==0:return poly
    o=[];last=poly[-1];vv=sgn*fn(last)
    for cur in poly:
        v=sgn*fn(cur)
        if (v>=-1e-10)!=(vv>=-1e-10):o.append(last+(cur-last)*vv/(vv-v))
        if v>=-1e-10:o.append(cur)
        last=cur;vv=v
    return np.asarray(o) if o else np.empty((0,5))
def append_poly(poly,face,mat):
    if len(poly)<3:return
    ii=[]
    for q in poly:
        w=q[2:];k=np.argmax(w)
        ii.append(face[k] if w[k]>1-1e-10 else vert(w@np.asarray([PV[x]for x in face]),w@np.asarray([UV[x]for x in face])))
    for k in range(1,len(ii)-1):tri(ii[0],ii[k],ii[k+1],mat)
origF,origM=FT.copy(),MT.copy();FT.clear();MT.clear()
vent_centers=[(side*.34,-4.8,.21,.70)for side in [-1,1]]+[(side*.44,9.5,.17,.80)for side in [-1,1]]
for face,mat in zip(origF,origM):
    if mat!=6:FT.append(face);MT.append(mat);continue
    vv=np.asarray([UV[i]for i in face]);th=vv[:,0]*2*np.pi-np.pi;z=vv[:,1]*26.9-12.5
    choices=[q for q in vent_centers if th.min()<q[0]+q[2] and th.max()>q[0]-q[2] and z.min()<q[1]+q[3] and z.max()>q[1]-q[3]]
    if not choices:FT.append(face);MT.append(mat);continue
    th0,z0,ar,zr=choices[0]
    poly=np.c_[(th-th0)/ar,(z-z0)/zr,np.eye(3)]
    boundary=np.c_[np.cos(np.linspace(0,2*np.pi,33)),np.sin(np.linspace(0,2*np.pi,33))]
    fn=[]
    for a0,b0 in zip(boundary,boundary[1:]):
        d=b0-a0
        fn.append(lambda q,a0=a0,d=d:d[0]*(q[1]-a0[1])-d[1]*(q[0]-a0[0]))
    inside=poly
    for fun in fn:inside=clip(inside,fun,1)
    if len(inside)<3:FT.append(face);MT.append(mat);continue
    for fun in fn:
        append_poly(clip(poly,fun,-1),face,6)
        poly=clip(poly,fun,1)
    append_poly(inside,face,2)
# Flush circular pivot pads based on the clear side shell, not floating spheres.
for side in [-1,1]:
    th0=side*1.37;z0=2.5
    rings=[]
    for rad,dlt in [(0,.55),(.32,.55),(.53,.50),(.63,.42)]:
        ring=[]
        for a0 in np.linspace(0,2*np.pi,25):
            th=th0+rad*np.cos(a0)/12.2;z=z0+rad*np.sin(a0)
            ring.append(V(th,z,dlt,False))
        rings.append(ring)
    for i in range(len(rings)-1):
        for j in range(24):quad(rings[i][j],rings[i][j+1],rings[i+1][j+1],rings[i+1][j],2)
# Retain non-head equipment verbatim from current gear, including recent boot lining.
cp,ct,cm=[current[k]for k in ['vertices','triangles','materials']]
head_faces=np.all((current['joints'][ct]==head)|(current['weights'][ct]<1e-8),axis=(1,2))
keep=~head_faces;oldids=np.unique(ct[keep]);imap=np.full(len(cp),-1);imap[oldids]=np.arange(len(oldids))
npv=np.asarray(PV);nft=np.asarray(FT,dtype=int);nmt=np.asarray(MT)
# Keep no unused source geometry, weld identical coords separately from UV.
used=np.unique(nft);rmap=np.full(len(npv),-1);rmap[used]=np.arange(len(used));nft=rmap[nft];npv=npv[used];nuv=np.asarray(UV)[used]
assert np.isfinite(npv).all()
new_head=npv[nft]
allbody=b['vertices'][b['triangles'][b['body_triangle_mask']]]
hb=allbody[allbody[:,:,2].max(1)>56]
H=TriangleHash(hb,cell=2)
body_hits={str(k):len(H.intersection_pairs(new_head[nmt==k]))for k in [2,6,7]}
for i,j in H.intersection_pairs(new_head[nmt==2]): print("TRIM CONTACT",i,j,np.round(new_head[nmt==2][i].mean(0),4),np.round(hb[j].mean(0),4))
def ray(o,d,tt):
 e1=tt[:,1]-tt[:,0];e2=tt[:,2]-tt[:,0];h=np.cross(d,e2);det=np.einsum("ij,ij->i",e1,h);ok=abs(det)>1e-10
 inv=np.divide(1,det,out=np.zeros_like(det),where=ok);s=o-tt[:,0];u=np.einsum("ij,ij->i",s,h)*inv;q=np.cross(s,e1);v=q@d*inv;t=np.einsum("ij,ij->i",e2,q)*inv
 hit=t[ok&(u>=-1e-8)&(v>=-1e-8)&(u+v<=1+1e-8)&(t>1e-6)]
 return float(hit.min())if len(hit)else None
rays=[]
for eye in [1,2]:
 o=b['vertices'][b['connected_component_ids']==eye].mean(0)
 for yaw in [-30,-15,0,15,30]:
  for pitch in [-15,0,15]:
   y,z=np.radians([yaw,pitch]);d=np.array([np.cos(z)*np.cos(y),np.cos(z)*np.sin(y),np.sin(z)])
   vals={str(k):ray(o,d,new_head[nmt==k])for k in [2,6,7]};hits=sorted((v,k)for k,v in vals.items()if v is not None)
   rays.append(dict(eye=eye,yaw=yaw,pitch=pitch,hits=vals,first_visor=bool(hits and hits[0][1]=='7')))
oldp=P[np.unique(T[old_mask])]
outside=float(np.max(npv@eq[:,:3].T+eq[:,3]))
# Signed local intersection against shell, edge/visor/trim overlap natural fitted joins
report=dict(source='original procedural shape, not CAD',references=['https://www.us.bellracing.com/p/hp7/','https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_B-1024x1024.jpg','https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_C-1024x1024.jpg','https://www.us.bellracing.com/wp-content/uploads/sites/13/2024/07/HP7-EVO-III_D-1024x1024.jpg','https://www.araihelmet.eu/storage/uploads/blocks/816/block_2/1/arai-2024-features-overview-car-eng.pdf#page=1'],actual_image_ratio_approx={'front_width_height':724/806,'front_bottom_width_max':610/724,'side_depth_height':825/650,'side_eyeport_visible_height_ratio':205/650},old_bounds=[oldp.min(0).tolist(),oldp.max(0).tolist()],new_bounds=[npv.min(0).tolist(),npv.max(0).tolist()],old_dims_cm=np.ptp(oldp,axis=0).tolist(),new_dims_cm=np.ptp(npv,axis=0).tolist(),outer_hull_max_outward_cm=outside,eye_port_height_cm=high(0)-low(0),source_body_crossing_pairs=body_hits,eye_rays=rays,visor_first_count=sum(r['first_visor']for r in rays),head_faces=len(nft),counts={str(k):int(sum(nmt==k))for k in [2,6,7]},unchanged_gear_faces=int(sum(keep)),shield_nominal_cm=.30,limitation='Visual envelope and design, not OEM CAD, optical certification or helmet protection rating.')
print(json.dumps({k:v for k,v in report.items()if k not in ['eye_rays','references']},indent=2))
print('Failed rays',[r for r in rays if not r['first_visor']])
(D/'helmet-studio-realstyle-v6-proof.json').write_text(json.dumps(report,indent=2))
if any(body_hits.values()) or not all(r['first_visor']for r in rays) or outside>1.e-5:
 raise SystemExit("REJECTED")
start=len(oldids);out=D/'helmet-studio-realstyle-v6-gear.npz'
ns=np.full(len(npv),-1);nj=np.zeros((len(npv),4),dtype=int);nj[:,0]=head;nw=np.zeros((len(npv),4));nw[:,0]=1
np.savez_compressed(out,vertices=np.r_[cp[oldids],npv],triangles=np.r_[imap[ct[keep]],nft+start],materials=np.r_[cm[keep],nmt],uv=np.r_[current['uv'][oldids],nuv],joints=np.r_[current['joints'][oldids],nj],weights=np.r_[current['weights'][oldids],nw],original_source_face_ids=np.r_[current['original_source_face_ids'][keep],np.full(len(nft),-1)],original_source_vertex_ids=np.r_[current['original_source_vertex_ids'][oldids],ns],original_canonical_vertex_ids=np.r_[current['original_canonical_vertex_ids'][oldids],ns],**{k:current[k]for k in ['names','parent_names','rest_positions','canonical_component_axes']})
# Original procedural graphite twill base colour, generated from mathematical pattern only.
N=1024
y,x=np.mgrid[:N,:N];U=x/N;Vv=y/N
a0=np.floor(U*104).astype(int);b0=np.floor(Vv*56).astype(int)
fr=(U*104)%1;fc=(Vv*56)%1
weave=((a0-b0)%4)<2
tow=np.where(weave,.5+.5*np.cos((fr-.5)*np.pi),.5+.5*np.cos((fc-.5)*np.pi))
seam=np.where(weave,np.sin(np.pi*fc),np.sin(np.pi*fr))
g=.115+.041*tow+.016*seam
rgb=np.stack([g*.96,g,g*1.035],axis=2)
Image.fromarray(np.uint8(np.clip(rgb*255,0,255))).save(D/'helmet-studio-graphite-twill-v6.png',optimize=True)
mat=dict(shell=dict(material_id=6,baseColorTexture='helmet-studio-graphite-twill-v6.png',baseColorFactor=[1,1,1,1],metallicFactor=0.,roughnessFactor=.24,clearcoatFactor=.4,clearcoatRoughnessFactor=.17),visor=dict(material_id=7,baseColorFactor=[.028,.036,.048,1],metallicFactor=0.,roughnessFactor=.085,clearcoatFactor=.7),trim=dict(material_id=2,baseColorFactor=[.018,.02,.024,1],metallicFactor=0.,roughnessFactor=.5),provenance="Self-authored mathematical graphite fabric pattern; no logos or copied textures; tinted shield visual material, no simulated optics.")
(D/'helmet-studio-realstyle-v6-materials.json').write_text(json.dumps(mat,indent=2))
print('PASS',hashlib.sha256(out.read_bytes()).hexdigest())
