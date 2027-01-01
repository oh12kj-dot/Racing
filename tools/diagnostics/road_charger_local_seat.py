"""RFIT-exact Charger driver tower-bucket lumbar relief (visual v2 only).
Original 1970 Dodge sales brochure p3, tower-back buckets standard R/T/500;
https://autocatalogarchive.com/wp-content/uploads/2016/08/Dodge-Charger-1970-US.pdf
No new seat, external dimensions, body pose, or collision geometry. Preserve
full authored cushion/back topology and materials. Infer a smooth local
rearward relief from exact overlapping projected body/seat triangle planes.
"""
from road_roof_seat_pose import *
from road_molded_seat import load_skin,clip_polygon
import hashlib

def sha(path):return hashlib.sha256(Path(path).read_bytes()).hexdigest()

def support(t,a,name):
    v,ix=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3)
    h=TriangleHash(a,3.);sel=(abs(v[:,1]+37)<=15)&((v[:,2]<57.69)&(v[:,0]>-43)&(v[:,0]<-2) if name=='cushion' else ((v[:,0]<-33)&(v[:,2]>=57.69)&(v[:,2]<94)))
    near=np.zeros(len(v),dtype=bool);gaps=[]
    for k in np.where(sel)[0]:
        q=v[k];j=h.query(q-2.,q+2.)
        if len(j):
            gap=float(point_surface_dist(q[None,:],a[j])[0]);gaps.append(gap);near[k]=gap<=.3
    t2=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(t2[:,1]-t2[:,0],t2[:,2]-t2[:,0]),axis=1).sum()/2.) if len(t2) else 0.
    return dict(near_vertices=int(near.sum()),min_gap_cm=min(gaps,default=99),face_area_cm2=area)

def main():
    p=Path('target/driver-redesign-20261229');d=p/'runtime-road-seat-exact-skin';g=p/'runtime-road-seat-supercar-rfit-current'/'cockpit.txt.fit-export.16.bin';fam,parts=load_export(g);assert fam==16
    b=parts[6][len(parts[4]):].astype(float);c=parts[6][:len(parts[4])].astype(float);assert len(b)==1642 and len(c)==274
    hard=TriangleHash(merged(parts,(1,2,3)),5.);files=sorted(d.glob('cockpit.txt.skin-export-charger-*.bin'));assert len(files)==3;skins=[load_skin(f) for f in files];pairs=[TriangleHash(t,3.).intersection_pairs(b) for t in skins];assert [len(q) for q in pairs]==[0,60,59]
    v=np.concatenate([b[q[:,0]].reshape(-1,3) for q in pairs]);lo,hi=v.min(0),v.max(0)
    dist=np.maximum(np.maximum(lo-b,b-hi),0);i=np.clip(np.maximum(dist[:,:,1],dist[:,:,2])/3.,0,1);weight=1.-i*i*(3.-2.*i);dep=0.;worst=None
    for t in skins:
        h=TriangleHash(t[:,:,[1,2,0]],3.)
        for face in np.flatnonzero(np.any(weight>0,axis=1)):
            a=b[face];aa=a[:,1:];pa=np.column_stack([aa,np.ones(3)])
            if abs(np.linalg.det(pa))<1e-8:continue
            for j in h.query(np.r_[aa.min(0),-1e3],np.r_[aa.max(0),1e3]):
                z=t[j];bb=z[:,1:];pb=np.column_stack([bb,np.ones(3)])
                if abs(np.linalg.det(pb))<1e-8:continue
                poly=clip_polygon(aa,bb)
                if not len(poly):continue
                p0=np.column_stack([poly,np.ones(len(poly))]);delta=p0@(np.linalg.solve(pa,a[:,0])-np.linalg.solve(pb,z[:,0]));w=p0@np.linalg.solve(pa,weight[face]);limit=(delta+.055)/np.maximum(w,1e-10);k=int(np.argmax(limit))
                if limit[k]>dep:dep=float(limit[k]);worst=dict(seat_face=int(face),skin_face=int(j),yz=poly[k].tolist(),plane_delta_cm=float(delta[k]),blend_weight=float(w[k]))
    assert 0.<dep<.7
    # Round upward by <0.0002 cm for C++ constant reproducibility.
    depth=np.ceil(dep*1e4)/1e4
    blended=b.copy();blended[:,:,0]-=depth*weight
    v0=b.reshape(-1,3);affected=(weight>0);oldn=np.cross(b[:,1]-b[:,0],b[:,2]-b[:,0]);newn=np.cross(blended[:,1]-blended[:,0],blended[:,2]-blended[:,0]);winding=np.einsum('ij,ij->i',oldn,newn)>0.;assert np.all(winding)
    recs=[]
    for f,t,q in zip(files,skins,pairs):
        bh=TriangleHash(t,3.);recs.append(dict(file=f.name,sha256=sha(f),body_old=len(q),body_new=len(bh.intersection_pairs(blended)),body_cushion=len(bh.intersection_pairs(c)),support_before=support(t,b,'back'),support_after=support(t,blended,'back'),cushion_support=support(t,c,'cushion')))
    report=dict(family=fam,geometry_sha256=sha(g),source='./ue/Source/RaceSpectator/RoadAdd4.h ChargerSeat',depth_cm=float(depth),unrounded_plane_required_cm=dep,worst=worst,fade_cm=3.,local_bounds=[lo.tolist(),hi.tolist()],source_bounds=[v0.min(0).tolist(),v0.max(0).tolist()],moved_unique_positions=len(np.unique(v0[affected.ravel()],axis=0)),moved_faces=int(np.any(affected,axis=1).sum()),unchanged_faces=int(np.all(~affected,axis=1).sum()),new_hard=len(hard.intersection_pairs(blended)),old_hard=len(hard.intersection_pairs(b)),cushion_hard=len(hard.intersection_pairs(c)),winding_preserved=bool(winding.all()),frames=recs,held_body_naturally_leans_away=True,limitations='Offline exact current RFIT + three actual skin frames; no UE, no claim continuous all-track fit. Clutch boot intersection (12) remains separate. R/T tower-back seat preserved.')
    assert all(r['body_new']==0 and r['body_cushion']==0 for r in recs) and report['new_hard']==0 and report['cushion_hard']==0
    (p/'road-charger-lumbar-local-proof.json').write_text(json.dumps(report,indent=2),encoding='utf8');print(json.dumps(report,indent=2))
if __name__=='__main__':main()
