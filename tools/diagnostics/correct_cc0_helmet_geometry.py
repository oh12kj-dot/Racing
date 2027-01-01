"""CC0 body v3 helmet source correction: exact planar shell clipping, no safety certification."""
from pathlib import Path
import numpy as np, json, hashlib, math
from road_v2_geometry import TriangleHash
D=Path("target/driver-redesign-20261229/official-base-human-cc0")
b=np.load(D/"official-male-178-calibrated-v3.npz")
a=np.load(D/"calibrated-retained-equipment-v3.npz")
P=a["vertices"]; T=a["triangles"]; M=a["materials"]; U=a["uv"]; J=a["joints"]; W=a["weights"]
ids=a["original_source_face_ids"]
head=list(a["names"]).index("head")
pure=np.all((J[T]==head)|(W[T]<1e-8),axis=(1,2))
shift=np.array([8.114664537,0,.4670070548])
ctr=np.array([-7.524441,0,74.74703253])
p=P.copy(); active=np.unique(T[pure]);p[active]+=shift
rows=np.array([[-13.9,7.3,8.9,1.2],[-12.5,10.1,12.4,2.4],[-10.1,11.6,14.5,2.6],[-6.9,12.2,14.7,1.6],[-2.7,12.4,14.3,.4],[1.8,12.3,14.3,-.2],[5.9,11.4,13.7,-.2],[9.6,9.3,11.5,-.8],[12.5,6.1,8.1,-1.8],[14.4,.9,1.3,-3]])
def angle(q):
    z=q[2]-ctr[2];r=rows[np.argmin(abs(rows[:,0]-z))]
    x=q[0]-ctr[0]-r[3]
    return np.arctan2(q[1]/r[1], x/(r[2]*(1.04 if x>0 else .93)))
def clip(poly,f,sgn):
    if not len(poly):return poly
    o=[];last=poly[-1];v0=sgn*f(last)
    for cur in poly:
        v=sgn*f(cur)
        if (v>=-1e-10)!=(v0>=-1e-10):o.append(last+(cur-last)*v0/(v0-v))
        if v>=-1e-10:o.append(cur)
        last,v0=cur,v
    if not o:return np.empty((0,5))
    return np.array(o)
def area3(q):
    return np.linalg.norm(np.cross(q[1]-q[0],q[2]-q[0]))*.5
pv=list(p);uv=list(U);jj=list(J);ww=list(W);sv=list(a["original_source_vertex_ids"]);cv=list(a["original_canonical_vertex_ids"])
ot=[];om=[];of=[];cut_segments=[];cutFaces=0;removedLower=0;removedTrim=0;splitCount=0
def new(q,u):
    i=len(pv);pv.append(q);uv.append(u);jj.append(np.array([head,0,0,0]));ww.append(np.array([1.,0,0,0]));sv.append(-1);cv.append(-1);return i
def emit(t,m,source):
    if area3(np.asarray([pv[i] for i in t]))<1e-9:return
    ot.append(t);om.append(m);of.append(source)
def emitpoly(poly,t,m,source):
    global splitCount
    if len(poly)<3:return
    ii=[]
    for a0 in poly:
        w=a0[2:]
        k=np.argmax(w)
        ii.append(int(t[k]) if w[k]>1-1e-10 else new(w@p[t],w@U[t]))
    for k in range(1,len(ii)-1):emit([ii[0],ii[k],ii[k+1]],m,source);splitCount+=1
for k,t in enumerate(T):
    m=M[k]
    if m==2 and not pure[k]:removedTrim+=1;continue
    if m!=6:emit(t,m,ids[k]);continue
    q=P[t]
    if q[:,2].max()<62.248:removedLower+=1;continue
    th=np.array([angle(x) for x in q])
    if th.min()<-2.8 and th.max()>2.8:th[th<0]+=2*np.pi
    z=q[:,2]-ctr[2]
    if th.max()<-1.22 or th.min()>1.22 or z.max()<-4 or z.min()>7:emit(t,m,ids[k]);continue
    # exact linear boundary in each original shell angular sector; preserve visible source facets.
    x0,x1=th.min(),th.max()
    if x1-x0<1e-7:emit(t,m,ids[k]);continue
    low=lambda x:-4.3+1.2*np.cos(x)+.30
    high=lambda x:4.8+2*np.cos(x)-.30
    lin=lambda fun,x:fun(x0)+(fun(x1)-fun(x0))*(x-x0)/(x1-x0)
    f=[lambda x:x[0]+1.22,lambda x:1.22-x[0],
       lambda x:x[1]-lin(low,x[0]),lambda x:lin(high,x[0])-x[1]]
    poly=np.c_[th,z,np.eye(3)]
    inside=poly
    for func in f:inside=clip(inside,func,1)
    if len(inside)<3 or area3(inside[:3,2:]@p[t])<1e-9:emit(t,m,ids[k]);continue
    cutFaces+=1
    for func in f:
        emitpoly(clip(poly,func,-1),t,m,ids[k])
        poly=clip(poly,func,1)
    for v0,v1 in zip(inside,np.roll(inside,-1,axis=0)):
        if any(abs(func(v0))<1e-7 and abs(func(v1))<1e-7 for func in f):
            q0,q1=v0[2:]@p[t],v1[2:]@p[t]
            if np.linalg.norm(q0-q1)>1e-7:cut_segments.append((q0,q1,v0[2:]@U[t],v1[2:]@U[t]))
# Thin inward edge thickness only, not an unverified padding/certification model.
seen=set(); lipCount=0
def lip(q0,q1,u0,u1):
    global lipCount
    key=tuple(sorted((tuple(np.round(q0,5)),tuple(np.round(q1,5)))))
    if key in seen:return
    seen.add(key)
    def inset(q):
        d=q-(ctr+shift);d[2]=0
        return q-.4*d/np.linalg.norm(d)
    i=[new(q0,u0),new(q1,u1),new(inset(q1),u1),new(inset(q0),u0)]
    emit([i[0],i[1],i[2]],2,-1);emit([i[0],i[2],i[3]],2,-1);lipCount+=2
for s in cut_segments:lip(*s)
ri=np.unique(T[M==6]);ri=ri[abs(P[ri,2]-62.24703253)<1e-4]
ri=ri[np.argsort([angle(P[i]) for i in ri])]
for i,j in zip(ri,np.roll(ri,-1)):lip(p[i],p[j],U[i],U[j])
pt=np.asarray(pv);tr=np.asarray(ot,dtype=int);mat=np.asarray(om);face=np.asarray(of);us=np.asarray(uv)
used=np.unique(tr); remap=np.full(len(pt),-1);remap[used]=np.arange(len(used));tr=remap[tr];pt=pt[used]
allbody=b["vertices"][b["triangles"][b["body_triangle_mask"]]]
hb=allbody[allbody[:,:,2].max(1)>56]
h=TriangleHash(hb,cell=2)
before={str(k):len(h.intersection_pairs(P[T[(M==k)&pure]]+shift)) for k in [2,6,7]}
after={str(k):len(h.intersection_pairs(pt[tr[mat==k]])) for k in [2,6,7]}
# Moller-Trumbore ray intersections, directed view cone from actual official eyes.
def ray(o,d,tt):
    e1=tt[:,1]-tt[:,0];e2=tt[:,2]-tt[:,0];h=np.cross(d,e2);det=np.einsum("ij,ij->i",e1,h)
    ok=abs(det)>1e-10;inv=np.divide(1,det,out=np.zeros_like(det),where=ok)
    s=o-tt[:,0];u=np.einsum("ij,ij->i",s,h)*inv
    q=np.cross(s,e1);v=q@d*inv;t=np.einsum("ij,ij->i",e2,q)*inv
    hit=t[ok&(u>=-1e-8)&(v>=-1e-8)&(u+v<=1+1e-8)&(t>1e-6)]
    return float(hit.min()) if len(hit) else None
rays=[]
for eye in [1,2]:
    o=b["vertices"][b["connected_component_ids"]==eye].mean(0)
    for yaw in [-30,-15,0,15,30]:
        for pitch in [-15,0,15]:
            y,z=np.radians([yaw,pitch]);d=np.array([np.cos(z)*np.cos(y),np.cos(z)*np.sin(y),np.sin(z)])
            old={str(k):ray(o,d,P[T[(M==k)&pure]]+shift) for k in [2,6,7]}
            now={str(k):ray(o,d,pt[tr[mat==k]]) for k in [2,6,7]}
            hits=sorted((v,k) for k,v in now.items() if v is not None)
            rays.append(dict(eye=eye,yaw=yaw,pitch=pitch,old=old,new=now,visor_first=bool(hits and hits[0][1]=="7")))
# preserve exact original physical equipment, every original retained glove/boot face point and UV.
for k in [3,4,5]:
    assert np.array_equal(pt[tr[mat==k]],P[T[M==k]])
    assert np.array_equal(us[used][tr[mat==k]],U[T[M==k]])
report=dict(source_shell_faces=int(sum(M==6)),removed_neck_faces=removedLower,removed_mixed_trim=removedTrim,source_aperture_faces_clipped=cutFaces,split_face_outputs=splitCount,lip_faces=lipCount,lip_thickness_cm=.4,rigid_shift_cm=shift.tolist(),head_neck_strict_intersection_pairs_before=before,after=after,eye_rays=rays,visor_first_count=sum(r["visor_first"] for r in rays),rays_total=len(rays),full_geometry_counts={str(k):int(sum(mat==k)) for k in np.unique(mat)},glove_boot_exact=True,reference="https://www.bellracing.com/how-to-fit-a-helmet/",limitation="Visual geometry design, not OEM CAD or protective helmet certification. Thin modeled edge thickness only.")
print(json.dumps({k:v for k,v in report.items() if k!="eye_rays"},indent=2))
print("failed rays", [r for r in rays if not r["visor_first"]])
(D/"helmet-corrected-gear-v3-proof.json").write_text(json.dumps(report,indent=2))
if not any(after.values()) and all(r["visor_first"] for r in rays):
    out=D/"helmet-corrected-gear-v3.npz"
    np.savez_compressed(out,vertices=pt,triangles=tr,materials=mat,original_source_face_ids=face,original_source_vertex_ids=np.asarray(sv)[used],original_canonical_vertex_ids=np.asarray(cv)[used],uv=us[used],joints=np.asarray(jj)[used],weights=np.asarray(ww)[used],**{k:a[k] for k in ["names","parent_names","rest_positions","canonical_component_axes"]})
    print("PASS SHA",hashlib.sha256(out.read_bytes()).hexdigest())
